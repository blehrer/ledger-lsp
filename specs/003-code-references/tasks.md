---
description: "Tasks for Entity References in Code and Config Files"
---

# Tasks: Entity References in Code and Config Files

**Input**: Design documents from `/specs/003-code-references/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/code-regions.md, contracts/server.md, quickstart.md

**Tests**: Constitution principles II and III ask for behavior and corpus tests, and SC-001 to SC-005 are measured by tests, so every story has test tasks. Tests drive the binary over stdio (`tests/common/client.rs`) or run it as a process. The only unit tests are for the panic guard (research R3).

**Order**: The phases follow plan.md's commit order:
1. Migration.
2. Background scan and panic guard.
3. `code.bnf` and TypeScript end to end.
4. The other languages.
5. Editors, corpus, benchmark and docs.

A recognition change updates the grammar, the parser markers, a test and the corpus snapshot in one commit (CLAUDE.md).

**Prerequisite met**: `agent-tasks-v1` is tagged (on `0e468aa`), so the first implementation commit may land.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task serves

Fixture facts the tests rely on (`tests/fixtures/specs/`):
- Only 001-photo-albums defines FR-002, and only its `tasks.md` defines T002.
- 001-photo-albums, 002-sharing, 003-import-a and 003-import-b all define FR-001.
- `003` names two features.

The code fixtures go in `tests/fixtures/code/`, whose nearest `specs/` root is `tests/fixtures/specs`. They cite only task T002 of 001, qualified or bare, so they publish no diagnostics. No existing test asks for T002's references, as several do for FR-002's, so every existing test stays unchanged (SC-005). Cases that produce diagnostics build temporary workspaces, as `tests/check.rs` does. `tests/cli.rs`'s `hook_ignores_paths_outside_specs_and_bad_input` must keep passing as is: the hook stays on spec files (research R13).

## Phase 1: Setup

- [x] T001 Replace `tower-lsp` 0.20 with `tower-lsp-server` 0.23 in `Cargo.toml`, and add `pub use tower_lsp_server::ls_types as lsp;` in `src/lib.rs`. Move every `tower_lsp::lsp_types` import in `src/workspace.rs`, `src/syntax.rs`, `src/text.rs`, `src/query.rs` and `src/check.rs` to `crate::lsp` (research R1).
- [x] T002 Migrate `src/server.rs` (research R1):
  - drop `#[tower_lsp::async_trait]`;
  - `Url` becomes `lsp::Uri`, in `path_of` (`Uri::to_file_path`) and `location` (`Uri::from_file_path`);
  - `symbol` returns `WorkspaceSymbolResponse::Flat`.
- [x] T003 [P] Move the imports in `tests/common/client.rs`, `tests/corpus.rs` and `benches/lsp.rs` to `tower_lsp_server::ls_types`. `mise run check` passes, and every test of 001, 002 and 004 passes unchanged (quickstart section 0, SC-005).
- [x] T004 In the same commit as T001 to T003, amend `.specify/memory/constitution.md`: in Delivery Constraints, "`tower-lsp`" becomes "`tower-lsp-server`", and the version goes from 1.8.0 to 1.9.0, with the reason in the commit message. Update `CLAUDE.md` ("A Rust (tower-lsp) language server"), and the mentions of tower-lsp in `docs/LSP-Capabilities.md` and `README.md`.
- [x] T005 Add the grammars to `Cargo.toml` at the versions in research R4:
  - `tree-sitter` 0.27 and `tree-sitter-language` 0.1;
  - one crate per row of R4's table, using `dekobon-tree-sitter-groovy` and not `tree-sitter-groovy`.
- [x] T006 Vendor the Go-template grammar (research R5):
  - copy `src/parser.c`, `src/tree_sitter/parser.h` and `LICENSE` from `ngalaiko/tree-sitter-go-template` at `06b2fd2ac32a7be71cdcf925eeeb868a68e2acde` into `vendor/tree-sitter-gotmpl/`, with a `README.md` naming the commit and how to update it;
  - add a `build.rs` that compiles it with `cc` (a build dependency in `Cargo.toml`);
  - `cargo build --release --locked` passes.
  - Add "needs a C compiler" to the build-from-source line in `README.md`.

**Checkpoint**: ledger-lsp 0.4.0's behavior on tower-lsp-server, with the grammars linked but unused.

## Phase 2: Foundational (blocks every story)

### Server: background scan and panic guard (FR-015, FR-016, research R2, R3)

- [x] T007 In `src/server.rs`, make `Backend.state` an `Arc<RwLock<State>>` (data-model.md Server State `Backend.state`). Route every lock through `read()` and `write()` helpers that recover from poisoning with `unwrap_or_else(PoisonError::into_inner)`, and remove every `.unwrap()` on the lock.
- [x] T008 In `src/server.rs`, add the handler guard: run each handler's synchronous body under `catch_unwind`.
  - A request that panics returns JSON-RPC `-32603` with the message `ledger-lsp internal error in <method>`, and sends a `window/logMessage` (Error) with the panic message.
  - A notification that panics is logged the same way.
  - Wrap every handler. Keep each `.await` outside the guard (contracts/server.md, Failure).
- [x] T009 [P] Unit tests in `src/server.rs` (research R3, Testing):
  - a panicking closure gives `-32603`;
  - a lock poisoned by a panicking writer still serves reads and writes.
- [x] T010 Background scan in `src/server.rs` (research R2, contracts/server.md Startup):
  - `initialized` registers the watchers, then spawns a task that runs `scan` over every root in `tokio::task::spawn_blocking`, and returns at once.
  - When the scan finishes, the task calls `State::adopt` under one write lock, logs `ledger-lsp indexed N files`, and publishes the paths `adopt` returns.
  - `publish` sends nothing while `State.scanned` is false (data-model.md Server State `State.scanned`).
  - Write next to the handlers the invariant that each notification handler changes `State` before its first `.await`.
- [x] T011 Test in `tests/lsp.rs`, on a temporary root with enough generated feature files that the scan takes well over the time of one request (contracts/server.md, While the initial index runs). Right after `initialized`, `didOpen` a document and hover in it:
  - the hover answers from the open document before the `indexed` log;
  - no `publishDiagnostics` arrives before that log;
  - complete diagnostics arrive after it (FR-015).
- [x] T012 Test in `tests/lsp.rs` for FR-016 during the scan:
  - change an open document's file on disk and send the watched-file event: hover keeps the editor text;
  - after `didClose`, hover reflects the disk;
  - after the swap, a file closed during the scan holds its disk text.
- [x] T013 Change `Workspace::update` in `src/workspace.rs` to parse before it detaches the old entry (research R3) and to return whether the file's definitions changed (research R9). Update the callers in `src/server.rs`, `src/check.rs`, `src/query.rs`, `tests/corpus.rs` and `benches/lsp.rs`.
- [x] T014 Targeted diagnostics in `src/server.rs` (research R9, contracts/server.md Diagnostics after an edit):
  - an edit whose definitions changed re-checks the whole root, and any other edit re-checks only its file;
  - diagnostics are computed under the read lock, and what was published is kept under a mutex of its own (data-model.md Server State `Backend.published`);
  - `tests/lsp.rs` `edits_update_diagnostics_across_files` still passes, and a new test shows that a prose-only edit to a spec republishes nothing elsewhere.

### Recognition core (FR-001, FR-009, FR-011, research R6, R7, R8)

- [x] T015 Grammar contract:
  - add `specs/001-ledger-lsp/contracts/grammar/code.bnf` with the EBNF from contracts/code-regions.md (Grammar), without the Helm productions, which T051 adds with their code, and a row for it in that directory's `README.md`;
  - extend the `grammar_rules` test in `src/syntax.rs` to collect markers from `src/code.rs` as well as `src/syntax.rs`.
  - This lands in the same commit as T016 to T021, with their markers.
- [x] T016 Create `src/code.rs` (`pub mod code` in `src/lib.rs`) with the `Language` enum and the file-type lookup of contracts/code-regions.md (File types), first row that fits:
  - The lookups that go beyond an extension come with the language that needs them: the Helm rule in T051, Dockerfile names in T042, and the shebang sniff, which reads only the first line, in T041.
  - Each `Language` carries the fields listed in data-model.md: `Language.grammar`, `Language.comments`, `Language.strings`, `Language.interpolations` and `Language.injection`. This task adds TypeScript and TSX only. Phase 6 adds the other rows.
- [x] T017 Region walk and masking in `src/code.rs` (research R6, data-model.md Code File `masked` and Citation Region), with the markers `// grammar: code-file`, `citation-region`, `comment-region`, `string-region` and `interpolation`:
  - parse with the language's grammar;
  - collect comment and string nodes, cutting out interpolation nodes;
  - return a masked copy with the same byte length and the same newlines, every byte outside a region replaced by a space.
  - A file that fails to parse yields the regions its grammar recovers (spec edge case "Parse failures").
- [x] T018 Split `syntax::scan_refs` in `src/syntax.rs` into a match line and a position line (data-model.md, last paragraph). Markdown passes the same line twice. Add `syntax::parse_code(masked, text) -> Parsed`, which runs the scanner on every masked line, computes positions from the original line, and never produces definitions (FR-009).
- [x] T019 `classify` in `src/workspace.rs` (research R7, data-model.md Code File `loc.root` and `loc.feature`):
  - add `FileRole::Code(Language)`;
  - an ancestor named `specs` gives the root and feature, as for Markdown;
  - otherwise the root is `specs/` in the nearest ancestor that has one, and the feature is none;
  - a `specs` directory counts only if it holds a feature (research R7);
  - no root means not indexed.
  - Memoize the directory-to-root lookup for the scan. Markdown classification is unchanged.
- [x] T020 Code files in `Workspace::update` in `src/workspace.rs` (data-model.md Code File `refs`, `entity_refs` and `masked`):
  - store `masked` with `text`;
  - refs come from `parse_code`;
  - bare entity names are matched on `masked` only when `loc.feature` is set.
  - `hit`, `definition`, `references`, `hover` and `diagnostics` need no change beyond reading the code file's refs.
- [x] T021 `scan` in `src/server.rs` (research R8, data-model.md Code File Rules):
  - walk code files of listed types as well as Markdown, keeping today's ignore rules (FR-010);
  - skip a code file outside a feature directory unless its bytes match the ASCII prefilter regex (`(?-u)`);
  - parse each file inside the guard from T008, logging and skipping one that panics.

**Checkpoint**: TypeScript comments and strings are indexed. Markdown behavior and the Markdown corpus snapshot are unchanged.

## Phase 3: User Story 1 - Trace a requirement into the code (Priority: P1) 🎯 MVP

**Goal**: Find-references on a spec entity lists citations in code comments and strings, and nothing else in code.

**Independent Test**: References on the definition of T002 in `tests/fixtures/specs/001-photo-albums/tasks.md` include the comment and string citations in `tests/fixtures/code/sample.ts`, and not its code occurrence.

- [x] T022 [US1] Add `tests/fixtures/code/sample.ts`, with `001:T002` in a line comment, in a block comment and in a string, and the same text in code outside both. Add a references test in `tests/lsp.rs` for story 1 scenarios 1 to 3 (FR-006, SC-001 for TypeScript).
- [x] T023 [US1] Template strings in `tests/fixtures/code/sample.ts`: `` `001:T002 ${T002.x + "001:T002"}` `` lists only the literal citation (FR-003). The test is in `tests/lsp.rs`.
- [x] T024 [US1] Corpus in whole checkouts (research R12):
  - `scripts/corpus.sh` drops the sparse checkout of `/specs/`, keeping depth 1 and the blob filter;
  - the corpus job in `.github/workflows/ci.yml` caches `.corpus/` by the revisions in `tests/corpus/repos.txt` and by `scripts/corpus.sh`, so an old checkout of `specs/` alone is not reused;
  - the Markdown snapshot in `tests/corpus.rs` is computed from `.md` files only, and stays byte for byte unchanged (SC-005).
- [x] T025 [US1] Code snapshot in `tests/corpus.rs`: every code reference per repository, written to `tests/corpus/snapshots/<repo>.code.txt`, reviewed line by line before `mise run accept:corpus` (constitution II).
- [x] T026 [US1] Gold set (SC-002, research R12):
  - `tests/corpus/code-gold.txt` holds about 100 hand-checked citations from openelis, speckit-companion and skills-viewer (path, line, column, id), and a list of id-shaped text outside comments and strings;
  - a test in `tests/corpus.rs` asserts recall of at least 99% and none of the negatives.
  - It starts with TypeScript and JavaScript files and grows with each language in Phase 6.

**Checkpoint**: story 1 works for TypeScript, and quickstart story 1 passes for `.ts`.

## Phase 4: User Story 2 - Navigate from code to the spec (Priority: P1)

**Goal**: Hover and go-to-definition from a citation in code give the same results as from Markdown.

**Independent Test**: Hover on `001:T002` in `tests/fixtures/code/sample.ts` equals the hover on the same reference in a Markdown fixture, and definition lands on its line.

- [x] T027 [US2] Hover and definition tests in `tests/lsp.rs` (FR-005), for story 2's scenarios:
  - a qualified reference in a comment, whose hover equals Markdown's;
  - bare `T002` outside `specs/`, which goes to 001's definition;
  - bare `FR-001` outside `specs/`, which offers every definition (scenario 3).
- [x] T028 [US2] A code file in a feature directory (FR-004, spec edge case "Non-Markdown files inside a feature directory"):
  - add `tests/fixtures/specs/001-photo-albums/contracts/albums.ts` citing bare `T002` (T044 adds a JSON file next to it);
  - definition from it lands in 001, and its file publishes no diagnostics;
  - in a temporary workspace, a bare entity name in a feature's code file resolves against that feature's entities (research R6).
- [x] T029 [US2] Completion in code (FR-013, research R6): in `src/workspace.rs`, `completion` reads the context from the masked line at the cursor's byte offset for code files. A test in `tests/lsp.rs` gets items after a comment that ends in `001:` followed by `FR-` and a zero, and an empty list at the same text in code.

**Checkpoint**: stories 1 and 2 work for TypeScript. This is the MVP.

## Phase 5: User Story 3 - Catch stale citations (Priority: P2)

**Goal**: Stale citations in code show 001's diagnostics in the editor and in `ledger-lsp check`.

**Independent Test**: A temporary workspace whose `.ts` file cites an undefined id reports `undefined` from `ledger-lsp check`, with file, line and code.

- [ ] T030 [US3] Diagnostics test in `tests/lsp.rs` on a temporary workspace (FR-007, story 3 scenarios 1 and 2):
  - an open `.ts` file citing an id its feature doesn't define gets `undefined`;
  - one citing a missing feature gets `undefined-parent`;
  - a bare id that two features define gets `ambiguous` as a hint (FR-007). The other codes, and `ambiguous` on a qualified id, have 001's severities.
- [ ] T031 [US3] `check` test in `tests/check.rs` (FR-008, story 3 scenario 3): the same citations are reported with path, line, column and code, and the exit status follows `--strict` as for Markdown. `ledger-lsp check --strict specs` on this repository stays clean.

**Checkpoint**: stories 1 to 3 work for TypeScript.

## Phase 6: User Story 4 - Works in both editors for every listed language (Priority: P2)

**Goal**: Every type in FR-002 is recognized, and Neovim and VS Code attach to them in SpecKit projects only.

**Independent Test**: Each editor's e2e test hovers over a citation in a non-Markdown fixture and asserts the text, and the SC-001 test passes for every fixture.

### Languages (FR-002, SC-001)

Each task below fills the `Language` rows of contracts/code-regions.md in `src/code.rs` and adds `tests/fixtures/code/` fixtures: `001:T002` in each comment kind and each string kind, inside and around an interpolation where the language has one, and the same text in code. It adds the files to the table-driven SC-001 test in `tests/lsp.rs`, and adds sample citations to `tests/corpus/code-gold.txt` where the corpus has that type. Each task also updates the code snapshot. They all edit `src/code.rs`, so they run one after another.

- [ ] T032 [US4] Add the SC-001 test to `tests/lsp.rs`, driven by a table of fixture paths and expected reference positions. Start it with T022's TypeScript fixture.
- [ ] T033 [US4] JavaScript and JSX (`sample.js`, `sample.jsx`) and TSX (`sample.tsx`). JSX text between tags is not a region (research R13).
- [ ] T034 [US4] Kotlin (`sample.kt`) and Gradle Kotlin DSL (`build.gradle.kts`), with `${…}` interpolation.
- [ ] T035 [US4] Java (`Sample.java`), including a text block.
- [ ] T036 [US4] Python (`sample.py`): comments, a docstring, a bytes string and an f-string interpolation.
- [ ] T037 [US4] Lua (`sample.lua`): line and block comments, and long strings.
- [ ] T038 [US4] SQL (`sample.sql`): `--` and `/* */` comments and a string literal. A double-quoted identifier is not a region.
- [ ] T039 [US4] C (`sample.c`, `sample.h`) and C++ (`sample.cpp`, including a raw string).
- [ ] T040 [US4] C# (`Sample.cs`): doc comment, verbatim, raw and interpolated strings.
- [ ] T041 [US4] Shell (`sample.sh`, and an extensionless `bin/sample` with a `#!/bin/sh` shebang): quoted strings, ANSI-C strings and heredocs. Expansions and unquoted words are not regions.
- [ ] T042 [US4] Dockerfile (`Dockerfile`, `build.Dockerfile`): comments and quoted and JSON-array strings. A `RUN` line is not a region.
- [ ] T043 [US4] YAML (`sample.yaml`): comments, plain, quoted and block scalars, and keys. Booleans and numbers are not regions.
- [ ] T044 [US4] JSON (`sample.json`): keys and values. Add `tests/fixtures/specs/001-photo-albums/contracts/albums.json` citing bare `T002`, as T028 does in TypeScript.
- [ ] T045 [US4] TOML (`sample.toml`): comments and basic, literal and multi-line strings. Bare keys are not regions.
- [ ] T046 [US4] Gradle Groovy (`build.gradle`): comments, single- and double-quoted strings, and `${…}` and `$name` interpolation.
- [ ] T047 [US4] XML (`pom.xml`): comments, attribute values, text content and CDATA.
- [ ] T048 [US4] Terraform (`main.tf`, `vars.tfvars`): `#`, `//` and `/* */` comments, quoted and heredoc templates. `${…}` and `%{…}` are not regions.
- [ ] T049 [US4] Go (`sample.go`): interpreted and raw strings.
- [ ] T050 [US4] Rust (`sample.rs`): line, doc and block comments, and normal and raw strings.
- [ ] T051 [US4] Helm (`chart/Chart.yaml`, `chart/templates/deployment.yaml`, `chart/templates/_helpers.tpl`), with the injection of research R5 and data-model.md `Language.injection` in `src/code.rs`:
  - parse with the vendored Go-template grammar, and take its `comment` nodes as regions;
  - parse YAML with `Parser::set_included_ranges` set to its `text` nodes, and cut YAML regions to those ranges;
  - add the Helm productions to `code.bnf`, with the `// grammar: helm-template`, `helm-text`, `helm-comment` and `helm-action` markers.
  - Fixture cases: an action inside a quoted string, a `"}}"` inside an action's string, and trim markers.
  - A `deployment.yaml` outside a chart is plain YAML.
- [ ] T052 [US4] Malformed files: `tests/fixtures/code/malformed/` holds one truncated or invalid file per language, each with a recoverable comment citation. A test in `tests/lsp.rs` shows that the index completes and the recoverable citations are found (contracts/server.md, Failure).

### Editors (FR-012, SC-004, research R11)

- [ ] T053 [US4] Server watchers in `src/server.rs`: the dynamic `workspace/didChangeWatchedFiles` registration covers `**/*.md` and every pattern in contracts/code-regions.md (File types). Watched-file events for code files re-index them (contracts/server.md, Startup).
- [ ] T054 [P] [US4] Neovim config in `editors/nvim/lsp/ledger_lsp.lua`:
  - `filetypes` lists every Neovim filetype in contracts/code-regions.md;
  - a `root_dir` function starts the client for a non-Markdown buffer only when a `specs` directory is found among its ancestors or their children;
  - Markdown keeps today's `root_markers`.
- [ ] T055 [P] [US4] Neovim e2e in `editors/nvim/test/e2e.lua`, run with `NVIM_APPNAME=nvim.ledger-lsp`:
  - attach to `tests/fixtures/code/sample.py`, hover on its comment citation and assert the text;
  - assert no client attaches to a `.py` file in a temporary directory with no `specs/` (story 4 scenario 2).
- [ ] T056 [P] [US4] VS Code client in `editors/vscode/src/extension.ts`:
  - `documentSelector` has one `{ scheme: 'file', pattern }` entry per row of contracts/code-regions.md, plus `{ scheme: 'file', language: 'shellscript' }`;
  - the file watcher covers the same patterns.
- [ ] T057 [P] [US4] VS Code e2e in `editors/vscode/src/test/e2e.ts`: hover in `tests/fixtures/code/sample.ts` asserts the text, and `tests/fixtures/code/sample.kt` attaches with no Kotlin extension installed.

**Checkpoint**: every listed type works in both editors, and quickstart stories 1 to 4 pass.

## Phase 7: Polish & Cross-Cutting Concerns

- [ ] T058 Benchmark in `benches/lsp.rs` (FR-014, SC-003, research R12):
  - the initial index time includes code;
  - definition, references and hover are sampled from code citations, in rows of their own;
  - a new "hover while indexing" row opens a code file and hovers in it before the `indexed` log;
  - update `docs/Benchmark-Method.md`.
- [ ] T059 Measure SC-003 on the CI runner. If openelis's initial index passes 2 s, move `scan` in `src/server.rs` to `WalkBuilder::build_parallel` with one parser per thread (research R8), and measure again. Measure the R10 conditions too:
  - references p95 from code against 5 ms;
  - diagnostics after an edit in a code file against 25 ms;
  - resident memory on openelis against 200 MB.
  - Record the numbers in `research.md` R8 and R10.
- [ ] T060 [P] Docs:
  - `docs/Reference-Syntax.md`: where references count in code, linking contracts/code-regions.md;
  - `docs/Editor-Setup.md`: the file types and the SpecKit-only attach;
  - `docs/LSP-Capabilities.md`: the panic guard moves from "Implementation ideas for later" to what the server does, and the rope row's condition is updated;
  - `README.md`: the supported file types.
- [ ] T061 [P] Corpus docs in `docs/Corpus-Eval.md`: whole checkouts, the code snapshot and the gold set.
- [ ] T062 Run the project `verify` skill (`.claude/skills/verify/`): `mise run check`, `mise run test:corpus`, `mise run test:nvim` and `mise run test:vscode`. Walk `quickstart.md` end to end, mark the finished tasks `[x]` here, and run `/speckit-analyze` (`.agents/playbooks/speckit-feature.md`).

## Dependencies & Execution Order

- **Setup (T001 to T006)**: T001 to T004 are one commit, with no behavior change. T005 and T006 follow.
- **Foundational (T007 to T021)**: the server tasks T007 to T014 depend only on Setup. The recognition core T015 to T021 depends on T005, T006 and T013, and on T008 for the scan guard. T015 to T021 land together (principle I).
- **US1 (T022 to T026)** and **US2 (T027 to T029)**: both depend on Foundational. US2 doesn't depend on US1, but they share `sample.ts`, so T022 comes first.
- **US3 (T030, T031)**: depends on Foundational only.
- **US4 (T032 to T057)**: the languages (T032 to T052) depend on T022. The editor tasks depend on T053 and on the fixtures they name: T055 needs T036 and T057 needs T034.
- **Polish (T058 to T062)**: after the stories it measures and documents. T059 after T058.

## Parallel Opportunities

- Run T003 alongside T002, and T009 alongside T010 to T014.
- After T053, tasks T054 to T057 touch different editor files.
- Tasks T060 and T061 are docs only.
- Server work (T007 to T014) and the recognition core (T015 to T021) touch different files, apart from T013's callers and T021's `scan`. They can proceed in parallel if T013 lands first.

## Implementation Strategy

- **MVP**: Setup, Foundational, US1 and US2 for TypeScript. Find-references reaches TypeScript tests and source, and hover works from them. This ships FR-015, FR-016 and the panic guard for Markdown too.
- **Then** US3 (diagnostics and `check`), then US4 language by language, with each language its own commit (grammar row, fixture, snapshot), then editors.
- **Last**, the benchmark, the SC-003 measurement and the docs. A release with spec 003 lets 004's benchmark add its spec 003 arm (research R13).
