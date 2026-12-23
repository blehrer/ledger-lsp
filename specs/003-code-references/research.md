# Research: Entity References in Code and Config Files

Decisions for [spec.md](./spec.md), taken from
[planning-notes.md](./planning-notes.md) and measurements made on
2026-12-22. Each decision has its reason and the alternatives set aside.
Timings come from a 4-core cloud container, not the CI runner, so they show
proportions, not budgets.

## R1. The server moves to tower-lsp-server 0.23

**Decision**: Replace `tower-lsp` 0.20 with `tower-lsp-server` 0.23, as the
first commit of this feature and before any recognition change. The
maintainer chose this on 2026-12-22.

The migration is mechanical:
- Imports move from `tower_lsp::lsp_types` to `tower_lsp_server::ls_types`
  in every module, `tests/common/client.rs` and `tests/corpus.rs` included.
- `#[tower_lsp::async_trait]` goes away, because the trait uses native
  `async fn`.
- `Url` becomes `ls_types::Uri`. `Uri::to_file_path` returns
  `Option<Cow<Path>>` and `Uri::from_file_path` returns `Option<Uri>`, so
  `path_of` and `location` keep their shapes.
- `symbol` (workspace symbols, added on main in 0.4.0) returns
  `Option<WorkspaceSymbolResponse>` instead of `Option<Vec<SymbolInformation>>`:
  the same list, wrapped in `WorkspaceSymbolResponse::Flat`.
- The release profile keeps unwinding on panic (no `panic = "abort"`),
  because R3 depends on it.

The constitution's Delivery Constraints name `tower-lsp`. The same commit
amends that line to `tower-lsp-server` and bumps the constitution from 1.8.0
to 1.9.0. This is a changed constraint, not a violation.

**Rationale**: `tower-lsp` has had no release since 2023-08-11 and pins
`lsp-types` 0.94. `tower-lsp-server` is its maintained community fork, with
the same `LanguageServer` trait and the same message loop, so the e2e tests
(`tests/lsp.rs`) carry over unchanged and prove the migration. Its 0.23.0
came out on 2025-12-07. (The table in the planning notes gives
2026-09-11, which is the date of 0.24.0-rc.1.)

**Alternatives considered**:
- `tower-lsp-server` 0.24.0-rc.1: a release candidate, and it swaps the types
  crate again (`gen-lsp-types`). Move to it once 0.24.0 is released.
- `lsp-server` (rust-analyzer's loop): it gives full control over threads,
  priority and cancellation, but means rewriting `src/server.rs` and its
  dispatch. R2 and R3 meet FR-015 and FR-016 without it. Reconsider if the
  SC-003 measurement of hover during indexing misses its budget.
- Staying on 0.20: the fixes in R2 and R3 work there too, but 003 adds a
  large new surface on top of an unmaintained crate.

Neither tower crate isolates handlers. Both run every handler inside one
`buffer_unordered` stream on one task, and neither catches panics. R2 and R3
are needed with either one.

## R2. The first scan runs on a blocking thread

**Decision**:
- `Backend.state` becomes `Arc<RwLock<State>>`.
- `initialized` registers the file watchers, then spawns a task that runs
  the existing `scan` over every root in `tokio::task::spawn_blocking`, and
  returns at once.
- When the scan finishes, the task takes the write lock once, calls the
  existing `State::adopt`, logs `ledger-lsp indexed N files`, and publishes
  diagnostics for the paths `adopt` returns.
- `main` shuts the runtime down without waiting for a scan that is still
  running, so an editor that quits early isn't held up.

While the scan runs:
- `did_open` and `did_change` index into the current `Workspace`, which holds
  only open documents. Requests read it, and that is what FR-015 calls "what
  is indexed so far".
- `did_close` and watched-file events go through `State::touch`. `adopt`
  replays them after the swap, as it does today.
- Diagnostics are not published until `scanned` is set, because a partial
  index reports definitions as missing that are only unread. FR-015 asks for
  complete diagnostics once the scan finishes, and `adopt` returns every path.

One invariant is kept and written next to the handlers: each notification
handler changes `State` before its first `.await`, so notifications take
effect in the order they arrive, even though the loop runs handlers
concurrently.

**Rationale**: This is the smallest change that meets FR-015 and FR-016.
`adopt` and `dirty` already exist for an off-lock scan, so the only thing
missing was running the scan off the message loop. Reads from disk happen on
the blocking pool, so they never hold up the loop (FR-016, third bullet). The
write lock is taken only for the swap.

**Alternatives considered**:
- `arc-swap` for the index (planning idea 3): `adopt` must merge open
  documents and dirty paths, so it needs the lock anyway, and a swap under a
  lock held for about a millisecond is not worth another crate.
- Scanning in batches with partial publishes: requests would see a
  half-built feature (definitions split across files), and diagnostics would
  flicker.
- `DashMap` for state: no measurement shows lock waits (see
  `docs/LSP-Capabilities.md`).

## R3. A panic fails one request, not the server

**Decision**:
- **Handler guard**: one helper runs a handler's synchronous body under
  `std::panic::catch_unwind`. A request that panics answers with JSON-RPC
  `InternalError` (-32603), and the panic message goes to the client as a
  `window/logMessage` of type Error. A notification that panics is logged
  the same way. Every handler body is already synchronous, so the guard sits
  around the work and the `.await`s stay outside it.
- **Locks**: lock access goes through `read()`/`write()` helpers that recover
  from poisoning (`unwrap_or_else(PoisonError::into_inner)`) instead of
  `.unwrap()`.
- **No half-changed state**: `Workspace::update` parses (Markdown or code)
  before it detaches the old file, so a parser panic leaves the old entry
  whole. Panics in resolution and diagnostics do not change state.
- **Scan**: the scan parses each file inside the guard. A file that panics is
  logged and skipped, so one file never stops indexing (spec edge case
  "Parse failures").

**Rationale**: Spec 003 brings 21 third-party C parsers and new tree-walking
code. Today any panic kills the process, because the handler future unwinds
through `block_on` in `main`, and even if it didn't, the poisoned lock would
fail every later request.

**Testing**: The LSP surface can't trigger a panic without a real bug, so
constitution III allows a unit test of the helpers here: a panicking closure
gives `InternalError`, and a lock poisoned by it still serves reads. A
fixture of malformed files for each language goes through the normal e2e
path and must index without stopping.

**Alternatives considered**:
- `lsp-server` with a guard per worker thread: see R1.
- `panic = "abort"` with an editor restart: the editor loses all state, and
  most clients stop restarting after a few crashes.

## R4. Grammars: one crate per language, all on `tree-sitter-language`

**Decision**: `tree-sitter` 0.27 plus the crates below. Every one depends
only on `tree-sitter-language` ^0.1, so they all link against one core, and
all of them (with the vendored Go-template grammar, R5) built together from a clean cache in 19 s on 4 cores
(2026-12-22).

| Type | Crate | Version | Notes |
| --- | --- | --- | --- |
| TypeScript, TSX | `tree-sitter-typescript` | 0.23.2 | `LANGUAGE_TYPESCRIPT`, `LANGUAGE_TSX` |
| JavaScript, JSX | `tree-sitter-javascript` | 0.25.0 | |
| Kotlin, Gradle Kotlin DSL | `tree-sitter-kotlin-ng` | 1.1.0 | tree-sitter-grammars org; `tree-sitter-kotlin` 0.3 needs core < 0.23 |
| Java | `tree-sitter-java` | 0.23.5 | |
| Python | `tree-sitter-python` | 0.25.0 | |
| Lua | `tree-sitter-lua` | 0.5.0 | |
| SQL | `tree-sitter-sequel` | 0.3.13 | DerekStride's grammar; `tree-sitter-sql` is from 2021 |
| C | `tree-sitter-c` | 0.24.2 | |
| C++ | `tree-sitter-cpp` | 0.23.4 | |
| C# | `tree-sitter-c-sharp` | 0.25.0 | |
| Bash, POSIX sh | `tree-sitter-bash` | 0.25.1 | |
| Dockerfile | `tree-sitter-containerfile` | 0.9.2 | `tree-sitter-dockerfile` 0.2 needs core 0.20 |
| YAML | `tree-sitter-yaml` | 0.7.2 | also the YAML inside Helm templates (R5) |
| Helm (Go templates) | vendored `ngalaiko/tree-sitter-go-template` | `06b2fd2` | no crate exists (R5) |
| JSON | `tree-sitter-json` | 0.24.8 | |
| TOML | `tree-sitter-toml-ng` | 0.7.0 | `tree-sitter-toml` 0.20 needs core 0.20 |
| Gradle Groovy | `dekobon-tree-sitter-groovy` | 0.9.0 | separates `${…}` interpolation (FR-003); `tree-sitter-groovy` 0.1.2 leaves it inside the string |
| XML | `tree-sitter-xml` | 0.7.0 | `LANGUAGE_XML` |
| Terraform | `tree-sitter-hcl` | 1.1.0 | |
| Go | `tree-sitter-go` | 0.25.0 | |
| Rust | `tree-sitter-rust` | 0.24.2 | |

Building from source now needs a C compiler. The crate gains a `build.rs`, a `cc` build dependency and `vendor/tree-sitter-gotmpl/` (R5). The release matrix builds every
target natively (Linux x64 and arm64, both macOS, Windows MSVC), so the
runners already have one. `README.md`'s build-from-source line says so.

**Rationale**: FR-011 asks for recognition inside one binary. Crates on the
shared `tree-sitter-language` interface avoid core version conflicts, and
`Cargo.lock` pins each grammar.

**Alternatives considered**:
- `tree-sitter-language-pack`: its default features download parsers at run
  time (against FR-011), and it brings 400 languages to get 21.
- The two crates both named for Groovy can't both be linked, because each
  exports the C symbol `tree_sitter_groovy`. Only `dekobon-tree-sitter-groovy`
  is used.

## R5. Helm templates: a vendored Go-template grammar with YAML injected

**Decision** (the maintainer chose this on 2026-12-22, over a hand lexer): A
Helm template is a `.yaml`, `.yml` or `.tpl` file under a `templates/`
directory whose parent holds `Chart.yaml`. It is parsed in two passes, the
way tree-sitter injections work:
1. The Go-template grammar parses the whole file. Its `comment` nodes
   (`{{/* … */}}`, trim markers included) are comment regions. Its `text`
   nodes are the YAML around the actions.
2. The YAML grammar parses the same bytes with `Parser::set_included_ranges`
   set to the `text` nodes, so it never sees template actions. YAML regions
   apply as for YAML, cut to the `text` ranges: an action inside a quoted
   string, such as `"{{ .Values.id }} …"`, is masked (FR-003).

The grammar is vendored, because no crate exists:
- `vendor/tree-sitter-gotmpl/` holds `src/parser.c`, `src/tree_sitter/parser.h`
  and `LICENSE` (MIT) from `ngalaiko/tree-sitter-go-template` at commit
  `06b2fd2ac32a7be71cdcf925eeeb868a68e2acde`, plus a `README.md` that names
  the commit and how to update it.
- The grammar has no external scanner, and its `parser.c` is generated at ABI
  15, which `tree-sitter` 0.27 supports (13 to 15).
- A crate `build.rs` compiles it with `cc`. Every grammar crate already
  builds C with `cc`, so the build gains no new tool. Rust reaches it through
  `tree_sitter_language::LanguageFn::from_raw`.

**Checked** on 2026-12-22, by building the vendored parser against
`tree-sitter` 0.27 and parsing a Deployment template:
- The template comment was found.
- YAML on the injected ranges found the line comment, the plain scalar, and
  the quoted string with the action inside it.
- A `"}}"` inside an action's string did not end the action.

**Rationale**: Every listed type goes through a bundled tree-sitter grammar,
as the spec assumes. There's no Go lexing to maintain by hand.

**Alternatives considered**:
- Masking actions with a small hand lexer, then parsing as YAML: less code,
  but a hand-written lexical layer. Not chosen.
- A git dependency on the upstream repository: its Rust bindings pin core
  0.19.
- Parsing Helm files as plain YAML: template actions often break YAML, and
  their contents would be scanned.

## R6. Recognition: mask everything outside regions, reuse 001's scanner

**Decision**: For a code file:
1. Parse with the language's grammar.
2. Collect the region nodes (comment and string kinds), and inside them cut
   out interpolation nodes. The kinds for each language are in
   [contracts/code-regions.md](./contracts/code-regions.md).
3. Build a masked copy of the text: every byte outside a region becomes a
   space, and newlines stay. The copy has the same byte length and is
   ASCII outside regions, so it is valid UTF-8.
4. Run feature 001's reference scanner (`syntax::scan_refs`, the `reference`
   production and its context rules) over each masked line, and compute
   positions from the original line, so UTF-16 columns stay right.

Code files produce no definitions (FR-009). Bare entity names are matched
only in code files inside a feature directory, against that feature's
entities, as in its Markdown.

Completion (FR-013) runs 002's `completion_context` on the masked line at
the cursor's byte offset. Outside a region the token is blank, so there is no
context and the list is empty.

**Rationale**: FR-001 asks for "the forms feature 001's grammar defines".
Running the same scanner on masked text gives exactly those forms with no
second implementation to drift. Masking only removes text, so anything found
is inside a region (FR-001, FR-003), and the per-line scanner and its
`ns-context` and `id-context` rules apply unchanged.

**Alternatives considered**:
- tree-sitter queries (`.scm`) for each language: the node-kind lists do the
  same job, and kind names are easier to check against a fixture.
- Running the scanner on each region's text alone: references at region
  edges would need offset bookkeeping for every region, and multi-line block
  comments would need their own line splitting.

## R7. Which files, and their `specs/` root (FR-002, FR-004, FR-010)

**Decision**:
- A file's type comes from its name: the extension and file-name table in
  [contracts/code-regions.md](./contracts/code-regions.md). There is no
  content sniffing, except that a file with no extension and a `sh` or
  `bash` shebang counts as shell.
- **Root**: if an ancestor directory is named `specs`, the file belongs to
  that root, and to a feature if it is below one, as Markdown does today.
  Otherwise the root is `specs/` in the nearest ancestor directory that
  contains one. For code, a `specs` directory counts only if one of its
  directories holds a Markdown file. speckit-companion has source directories
  named `specs` (`apps/vscode/src/features/specs/`), and the files in them
  cite the project's specs (found while implementing, 2026-12-23).
- If the workspace is a part of a project (`packages/web`), the scan also
  indexes the `specs/` root above it that its code cites. Otherwise every
  citation would be reported as `undefined-parent`.
- The scan memoizes the root of each directory, so 10k files
  cost one `stat` per directory, not per file.
- Markdown rules don't change: a `.md` file outside `specs/` is still not
  indexed (SC-005).
- The walk stays `ignore::WalkBuilder` with its `.gitignore` handling and the
  `.git`, `node_modules` and `target` exclusions (FR-010).

**Rationale**: This follows the spec's edge cases one for one. Memoizing
matters because the largest corpus repository has 9,821 listed files.

**Alternatives considered**: Taking the root from the editor's workspace
folder: wrong in monorepos with several `specs/` roots, and FR-004 says
"nearest".

## R8. Indexing time: parse only files that can hold a reference

**Decision**: Before parsing, the scan checks a code file's bytes against
one ASCII regex that every reference must match: an id start (`FR-`, `NFR-`,
`SC-` and a digit, `US` and a digit, `User Story`, `T` and three digits,
`CHK` and three digits) or a namespace followed by a capitalized name. Files
with no match are neither parsed nor stored. Code files inside a feature
directory always go through the parser, because bare entity names can't be
prefiltered. Open documents always go through the parser.

**Measured** on the corpus at its pinned revisions (whole checkouts, listed
types only, one thread):

| Repository | Listed files | MB | Full parse | Prefiltered (files that match) |
| --- | --- | --- | --- | --- |
| openelis | 9,821 | 112.1 | 11.2 s | 1.19 s (489) |
| speckit-companion | 1,400 | 13.0 | 1.66 s | 0.50 s (299) |
| traderx | 764 | 5.4 | 0.54 s | 0.09 s (3) |
| skills-viewer | 203 | 1.6 | 0.15 s | 0.07 s (37) |

The regex must be byte-level and ASCII (`(?-u)`): with Unicode word
boundaries the openelis run took 3.0 s.

If the CI runner misses SC-003's 2 s, the walk moves to
`WalkBuilder::build_parallel` with one parser per thread. It is left out
until a measurement asks for it (constitution V).

**Rationale**: Parsing every file misses SC-003 by 5x on openelis. The
filter loses nothing: masking only removes text (R6), so a file whose raw
bytes hold no reference start can't produce a reference.

**Alternatives considered**: A size cap on files (minified bundles): the
prefilter already skips them unless they cite ids, and ignore files
usually exclude build output.

## R9. Diagnostics: recompute only what an edit can change

**Decision**: `Workspace::update` reports whether the file's definitions
changed (its keys, positions and texts). After an edit:
- if they changed, recompute the whole root, as today;
- if they didn't, recompute only the edited file.

Code files define nothing, so typing in a code file always recomputes one
file. The computation runs under the read lock. What was last published has
a mutex of its own, held until the diagnostics are sent, so an older set
never arrives after a newer one now that the scan task publishes too.

**Rationale**: A whole-root refresh costs about 4 ms today on Markdown alone.
With up to 10x the referencing files, it would run on every keystroke in any
code file for no change. This is the targeted variant of planning idea 2,
reduced to its simplest exact rule: only a change of definitions can change
another file's diagnostics. 001:SC-002 (diagnostics refresh under 50 ms) is
measured again with code included.

**Alternatives considered**:
- A 150 ms debounce: it delays correct results and still recomputes
  everything.
- Reverse-index targeting (planning idea 1): see R10.

**Severity of ambiguous bare ids in code**: a hint, not 001's warning (the
maintainer chose this on 2026-12-23). In the corpus's TypeScript, 1,148 of
1,240 references are bare ids that several features define, so as warnings
they would bury the rest. `ledger-lsp check` prints hints, and they never
fail it, `--strict` included. Grouping them into one message per file was
considered, on the condition that every reference still gets its own
diagnostic when a user makes hints visible. The server can't tell: editors
apply their severity settings on their side and don't send them, so a group
would either replace the individual hints or repeat them.

## R10. Set aside until a benchmark asks

- **Reverse index from entity to references** (planning idea 1):
  find-references scans every reference in the root, with a p95 of at most
  0.6 ms today. The prefilter keeps code references in the thousands, not
  millions. No code-lens request is in scope. Add the index if
  references p95 from code passes 5 ms (half of 001:SC-002's 10 ms).
- **Keeping only references for code files** (planning idea 4): only
  prefiltered files are stored, 7.8 MB of text on openelis. Revisit if
  resident memory on the largest repository passes 200 MB.
- **Incremental tree-sitter parsing**: sync stays full-text. At the measured
  rate of about 10 MB/s, a full reparse of a 20 KB source file takes about
  2 ms. Revisit if the diagnostics-after-edit time measured from code files
  passes half of its 50 ms budget.

## R11. Editors attach by file pattern, and only in SpecKit projects

**Decision**:
- **Neovim**: `filetypes` lists the Neovim filetype of every listed type
  (contract table). For any filetype other than `markdown`, `root_dir`
  starts the client only if a directory named `specs` is found among the
  buffer's ancestors or their children, so editing Python in a project
  without SpecKit starts nothing. Markdown keeps today's markers.
- **VS Code**: `documentSelector` gets one `{ scheme: 'file', pattern }`
  entry for each listed type, by file name, not language id. Kotlin,
  Terraform, TOML, Lua and Helm have no built-in language, so without their
  extensions those files open as plain text, and a language selector would
  miss them. The file watcher and the server's dynamic registration cover
  the same patterns. Activation stays `workspaceContains:**/specs/*/spec.md`.
- Completion keeps 002's trigger characters. In code, the server answers
  outside regions with an empty list (R6).

**Rationale**: FR-012 and story 4 ask for attachment without setup, and story
4 scenario 2 asks for no attachment elsewhere.

## R12. Corpus, gold set and benchmark

**Decision**:
- `scripts/corpus.sh` checks out each pinned repository whole, not only
  `specs/`, still at depth 1 with a blob filter. openelis is the largest at
  292 MB, and CI caches `.corpus/`.
- The Markdown snapshot is computed from Markdown files only, so it doesn't
  change (SC-005). Code references get their own snapshot,
  `tests/corpus/snapshots/<repo>.code.txt`, reviewed like the Markdown one.
- **SC-002 gold set**: `tests/corpus/code-gold.txt`, about 100 hand-checked
  citations from openelis, speckit-companion and skills-viewer (as path,
  line, column and id), and a list of id-shaped text outside comments and
  strings that must not be found. The corpus test asserts recall of at least
  99% and none of the negatives.
- **Benchmark** (FR-014, SC-003): the initial index time now includes code.
  Definition, references and hover are sampled from code citations as well
  as Markdown and reported in their own rows. A new row, "hover while
  indexing", opens a document and hovers in it right after `initialized`,
  before the `indexed` log arrives.

**Rationale**: The corpus clones held only `specs/`, so they had no code to
test. Real repositories cite ids in code: 491 non-Markdown files in openelis,
423 in speckit-companion and 39 in skills-viewer at the pinned revisions.
openelis's Playwright tests are an example:
`"US1 · FR-001/FR-002 — Label Presets"`.

## R13. Out of scope for this plan

- **Spec 004's benchmark arm with spec 003** (004's FR-013) joins
  `bench/agents/config.json` once a release has spec 003. That work belongs
  to 004 story 3, and it needs two things this feature makes possible: arm
  files without the `-pre-003` suffix, and a `.lsp.json` for the
  language-server arm that maps the code extensions in
  [contracts/code-regions.md](./contracts/code-regions.md), not only `.md`.
- Workspace symbols (`find_symbols`, added in 0.4.0) list definitions, so
  code files add nothing to them.
- Spec 004's edit hook and queries stay on spec files. Code citations reach
  agents through `ledger-lsp check` (FR-008). Running the hook on code edits
  is a follow-up, once 004's benchmark baseline exists.
- JSX text between tags is not a string literal and is not scanned. Only
  JSX attribute strings and JavaScript strings are.
- Spec 003 implementation starts only after spec 004's agent task set is
  tagged `agent-tasks-v1`.
