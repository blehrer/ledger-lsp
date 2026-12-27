# Research: ledger-lsp for Agents

Decisions for [spec.md](./spec.md). Each has a decision, its reason, and the
alternatives set aside.

## R1. Queries are subcommands of the one binary

**Decision**: `ledger-lsp def`, `refs`, `hover`, `ids` and `complete`, next
to the existing `check`. Each run indexes the repository, answers once and
exits.

**Rationale**: An agent already runs commands; a subcommand needs nothing
installed beyond the binary the editors use, works the same on every
platform the releases cover, and is the smallest surface that meets FR-001.

**Alternatives considered**:
- Talking LSP to a running server: agents have no client, and a daemon
  needs starting, stopping and finding.
- An MCP server or MCP resources: a follow-up (spec assumptions); the CLI is
  what an MCP server would call anyway.
- The scratch script used while dogfooding (`lsq.py`): needs Python and
  is not shipped.

## R2. A query asks the server's own code, from an unsaved document

**Decision**: A query places the reference, as written, in an unsaved
document inside the feature it is resolved in (`specs/<feature>/.query.md`,
never written to disk), and calls the same `Workspace` methods the server
calls for that document and position: `definition`, `references`, `hover`,
`completion`. That document's own location is left out of every answer.

**Rationale**: FR-002 asks for the server's answer, and SC-001 checks it
with no differences. Going through the same calls makes parity hold by
construction: there is no second resolver to drift. It is how the
dogfooding script got answers that matched the editor.

**Alternatives considered**:
- Resolving a parsed key directly against the index: a second path through
  namespace, feature-relative and ambiguity rules, which is what drifts.
- Writing a real file: touches the repository and races other tools.

## R3. Index on every run; budget 300 ms

**Decision**: No cache. Each query indexes the whole repository, as `check`
does. SC-002's budget is 300 ms at the 95th percentile on the largest
corpus repository, process start and indexing included. `bench` times
queries as separate processes and reports their p50 and p95 next to the
LSP operations.

**Rationale**: Measured on 2026-12-20 (release build, 4 cores, 7 runs each)
with `ledger-lsp check`, which indexes the same way: openelis median
112 ms, speckit-companion 103 ms (worst run 182 ms), skills-viewer 57 ms,
traderX 30 ms, spring-react-demo 6 ms. A tool call by an agent takes
seconds, so a few hundred milliseconds is not what an agent notices; the
spec's first figure, 100 ms, could not be met with indexing included.

**Update, 2026-12-26 (spec 003)**: definitions are only in `specs/`, so
`def`, `hover`, `complete` and `ids` index that directory. `refs` also needs
the citations in code (FR-002, 003:FR-006). Indexing every code file took
550 ms on speckit-companion, so it reads them all and parses only those whose
raw text holds the asked id or a range over it, on a second thread beside the
index of `specs/`.

**Alternatives considered**:
- A cache on disk, or a background server the CLI talks to: faster, but
  invalidation and lifetime are a feature of their own. Revisit if a
  measured query misses the budget.

## R4. Finding the root and the feature

**Decision**: The root is the nearest ancestor of the working directory
that holds a `specs/` directory. The feature comes from `--in`, which takes
a namespace as a reference writes it (`004`, `004-agent-queries`) or a path
inside the feature; with no `--in`, from the working directory if it is
inside a feature. A qualified reference needs no feature.

**Rationale**: FR-003 and FR-006. A namespace is already how references
name features, so the agent learns one spelling. A path covers the
common case of an agent that has just edited a file.

**Alternatives considered**: A required `--root`: an extra argument on
every call, for the rare repository with nested `specs/` directories (still
possible: run from inside the right one).

## R5. Plain text, JSON and exit status

**Decision**: Text output is one line per location, `path:line:col: text`,
with paths relative to the root, as `check` prints. `--json` prints one
object with a `status` and the answer (contracts/cli.md). Exit status 0 is
found, 1 nothing found, 3 ambiguous, 2 a usage error or no repository.

**Rationale**: FR-004 and FR-005. The line form is what agents and editors
already parse from compilers and from `check`; JSON is for programs. A
separate status for ambiguity lets a caller tell "fix the citation" from
"the id does not exist" without reading the text.

**Alternatives considered**: Exit 1 for both nothing and ambiguous: loses
the distinction FR-005 asks for.

## R6. The edit check is a Claude Code PostToolUse hook

**Decision**: `.claude/settings.json` registers a `PostToolUse` hook with
matcher `Edit|Write`. It runs `ledger-lsp hook`, which reads the hook's JSON
from stdin, takes `tool_input.file_path`, and does nothing unless that file
is under a `specs/` directory (FR-008). Otherwise it runs the strict check on
the root and keeps the diagnostics of the edited feature's files, or of the
edited file alone when it sits directly under `specs/`, such as
`specs/README.md`: that file belongs to no feature, but `check` reports it.
When there are any, it prints
`{"hookSpecificOutput":{"hookEventName":"PostToolUse","additionalContext":...}}`,
one diagnostic per line in `check`'s form; when there are none, it prints
nothing. It always exits 0.

In this repository the hook runs the repository's release build
(`${CLAUDE_PROJECT_DIR}/target/release/ledger-lsp`), so we check with the
version we are building. Another repository runs the `ledger-lsp` on its
PATH (docs/Agent-Setup.md).

**Rationale**: The clarification chose the harness's own hook (spec,
Clarifications). Per Claude Code's hooks reference (read 2026-12-20):
`tool_input.file_path` is absolute for `Write` and `Edit`;
`additionalContext` is "added to Claude's context alongside the tool
result", which is the non-blocking channel; with exit 0 "Claude never sees
stderr", and plain stdout is not passed to Claude for `PostToolUse`. A
missing binary makes the hook command fail, which the harness reports to
the person and does not pass to Claude (spec, story 2, scenario 4; checked
during implementation). Doing the parsing in the binary needs no `jq` or
shell, so the same hook works on Windows.

**Alternatives considered**:
- Exit 2 with the diagnostics on stderr: shown to Claude, but documented as
  the blocking code.
- `decision: "block"` with a `reason`: adds the text, but reads as a
  refusal of an edit that has already happened.
- A shell script with `jq`: an extra dependency and no Windows.
- SpecKit's extension hooks: a follow-up (spec, Clarifications).
- `NotebookEdit` in the matcher: notebooks are not spec documents.

## R7. Hover text stays the server's

**Decision**: `hover` prints exactly the server's hover text, which today
is a definition's first line and its location.

**Rationale**: FR-002. Showing a definition's whole entry is a follow-up
that changes the server and the CLI together.

## R8. The benchmark (story 3)

**Decision**:
- An `eval:agents` task (a new target, `agents`, added to the task
  vocabulary). It is slow and graded by hand, so never part of `check`
  or `test` (constitution, Task Conventions).
- Tasks live in `bench/agents/`: one file per task with its prompt, the
  repository and revision it runs on, and its answer key. The set is frozen
  by a git tag (`agent-tasks-v1`) before spec 003's first implementation
  commit; a change makes `v2`.
- The repository is this one at a pinned revision, because the corpus has
  only `specs/` checked out and code-lookup tasks need code.
- The harness is Claude Code run headless with streamed JSON output, from
  which tokens and tool calls are counted. Every arm uses the same model,
  named in the results.
- The bare arm is Claude Code as shipped. The others add a `ledger-lsp`
  release and a rule to always use it, once through its commands and once
  through Claude Code's `LSP` tool (R9; maintainer's decision, 2026-12-22:
  don't change what Claude Code ships, and leave ast-grep out for now). Pins
  are in `bench/agents/config.json`, not `mise.toml`: agents run in Linux
  containers, and on a Mac mise would install macOS builds. The pre-003 arms run the 0.3.0
  binary on the v0.2.0 checkout, because 0.2.0 has no query commands.
- It runs on GitHub Actions, in a workflow started by hand, with
  `ANTHROPIC_API_KEY` as a repository secret (maintainer's decision,
  2026-12-22: no personal machine is needed).
- Each run is a new container on an isolated Docker network. A gateway on
  that network, stock Caddy with a short config, forwards only Messages API calls and adds the key, so "no
  network but the model API" is enforced rather than asked for, and an agent
  with a shell can't print the key into a transcript. `--internal` alone is
  not enough: it still lets a container reach the host.
- Whether an agent follows the rule is measured, not enforced: Claude Code's
  own `grep` and `rg` stay available, and the report counts the search
  commands per arm.
- "Tokens read" (FR-014) is uncached input + cache reads + cache writes over
  every model called. Input alone would mostly measure how warm the prompt
  cache was. The parts, and output tokens, are recorded separately.
- Grading is blind: the sheet shuffles the arms per task and names none.
- An agent may grade, and a person then checks its close calls and a sample of
  the rest (maintainer's decision, 2026-12-25). Most keys are lists of files
  and lines, so little is left to judgement; the check guards against a model
  favoring answers from its own family.
- Every comparison is within one run of all its arms, so model, harness and
  date never differ between arms, and no results are merged across runs.

**Rationale**: FR-011 to FR-015. Fixing the set and its answer keys before
any arm runs keeps the comparison honest; the tag records the revision
FR-012 asks for.

## R9. What Claude Code does with a language server

**Decision** (maintainer's, 2026-12-22): measure both ways, in separate arms:
the query commands, and Claude Code's `LSP` tool. No arm runs in `--bare`.

**What was found**, in Claude Code 2.1.355 with ledger-lsp 0.3.0, driven by a
scripted stand-in for the API, so it shows what the tools do, not what a model
chooses:

- A language server is connected by a
  [plugin](https://code.claude.com/docs/en/plugins/components#lsp-servers)
  whose `.lsp.json` maps file extensions to a command. Claude then gets an
  [`LSP` tool](https://code.claude.com/docs/en/tools-reference#lsp-tool-behavior),
  and new diagnostics after an edit.
- Nothing found in the docs, the tool's description or the system prompt
  tells Claude to prefer that tool to a text search. A preference is an
  instruction the user writes.
- ledger-lsp works there: `goToDefinition`, `findReferences` and `hover`
  answered correctly for 001:FR-009, and an edit citing an undefined id brought back its
  `undefined` diagnostic. The other operations tried failed with "Method not
  found".
- Those three need a file, line and column. A task that names `001:FR-009`
  has no position, so Claude must find one first, by text search.
  `workspaceSymbol` takes a name, but ledger-lsp 0.3.0 doesn't implement it
  (R10 adds it).
- `--bare` doesn't offer the `LSP` tool or send the diagnostics, even with the
  plugin loaded and the tool named in `--tools`.

**Rationale**: `ledger-lsp refs 001:FR-009` takes the id itself and prints
each citing line; the `LSP` tool is how Claude Code connects any other language
server, and adds diagnostics after edits. Which helps more is what the
benchmark is for. Leaving `--bare` changes the baseline: Claude Code sends a
longer system prompt and loads the checkout's own `CLAUDE.md`, in every arm.

**Alternatives considered**: the commands alone, in `--bare`: cheaper to run,
but it leaves the usual way to connect a language server unmeasured.

## R10. Finding an id by name (`workspace/symbol`)

**Decision**: the server answers `workspace/symbol` (FR-016) with definitions.
A query is an id or name, optionally after a namespace, or a namespace alone.
Ids match by value and by prefix, as in completion; entity names match on any
part; case is ignored. Exact matches come first, and an answer holds at most
200, like completion's. A symbol's name is the id qualified by the shortest
namespace that is unique (002's R5), and its container is the feature.

**Rationale**: an agent, or a person in an editor's "go to symbol in
workspace", often holds an id and no position. Every other LSP request
ledger-lsp answers needs one. An undefined id finds nothing.

**Known limit**: Claude Code 2.1.355 shows a symbol's line but not its column,
so an agent still has to work out the column before it asks for references.

**Alternatives considered**: a query command for it. `ledger-lsp def` and `ids`
already take names.
