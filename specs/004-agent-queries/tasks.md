---
description: "Tasks for ledger-lsp for Agents"
---

# Tasks: ledger-lsp for Agents

**Input**: Design documents from `/specs/004-agent-queries/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/cli.md, quickstart.md

**Tests**: The constitution asks for behavior tests (principle III) and corpus checks (principle II), and SC-001 to SC-004 are measured by tests, so stories 1 and 2 have test tasks. Tests run the binary as an agent does and compare with the server over stdio.

**Scope**: Stories 1 and 2 are the thin slice and are tasked in full. Story 3 was detailed after they shipped (research R8).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task serves

Fixture facts the tests rely on (`tests/fixtures/specs/`, as in 002's tasks):
- 001-photo-albums and 002-sharing both define the third functional requirement, and 002-sharing defines it twice;
- 003-import-a and 003-import-b share a number;
- `specs/README.md` sits at the top of the root.

## Phase 1: Setup

No setup: the plan adds no crate, dependency, task or tool.

## Phase 2: Foundational (blocks every story)

- [x] T001 Add `src/query.rs` (`pub mod query` in `src/lib.rs`) with the repository root and feature lookup of research R4: the root is the nearest ancestor of the working directory holding `specs/`; the feature comes from `--in` (a namespace through `Workspace::features_named`, or a path inside a feature through `workspace::classify`), else from the working directory. Index the root with `server::scan`, as `check::report` does. Arguments follow data-model.md `Query.command`, `Query.feature` and `Query.format`; no `specs/` above, an unknown flag or a missing argument is exit 2 (contracts/cli.md, Exit status).
- [x] T002 Build the unsaved query document in `src/query.rs` (research R2): `specs/<feature>/.query.md`, or `specs/.query.md` with no feature, holding the argument as its only line, indexed with `Workspace::update` and never written to disk. The argument must parse as one whole 001 `reference` (data-model.md `Query.reference`), else exit 2. The cursor sits on the reference's id, not its namespace. Every answer drops the query document's own locations (data-model.md `Answer item.path`).
- [x] T003 Print answers in `src/query.rs` per contracts/cli.md: text lines `path:line:col: text` relative to the root, as `check` prints; `--json` one object with data-model.md `Answer.status`, `Answer.items`, `Answer.hover` and `Answer.note`, each item holding only the `Answer item` fields that apply; and the exit status of data-model.md `Answer.status` (0 found, 1 nothing, 3 ambiguous).
- [x] T004 Dispatch `def`, `refs`, `hover`, `complete`, `ids` and `hook` from `src/main.rs` to `src/query.rs`, and list them in `--help`.
- [x] T005 [P] Add `tests/cli.rs` with helpers: run the binary in a directory with arguments and stdin, returning exit code, stdout and parsed JSON; and ask the server the same question by opening the unsaved document over stdio (`tests/common/client.rs`) and converting its answer to the CLI's relative `path:line:col` form.

**Checkpoint**: the subcommands parse and find the root and feature; no query answers yet.

## Phase 3: User Story 1 - Ask what a reference means from the command line (Priority: P1) 🎯 MVP

**Goal**: An agent runs one command and gets the server's definition, references, hover, completions or a feature's ids.

**Independent Test**: On `tests/fixtures`, each query's answer equals the server's answer for the same reference in the same feature.

- [x] T006 [US1] `def` in `src/query.rs`: `Workspace::definition` on the query document, each location with its definition's first line (contracts/cli.md, Answers). More than one definition is `ambiguous` (exit 3), none is `nothing` (exit 1), with the server's hover text for the failure as the note (spec story 1 scenario 7).
- [x] T007 [US1] `refs` in `src/query.rs`: `Workspace::references` with the declaration included, each location with its line's text.
- [x] T008 [US1] `hover` in `src/query.rs`: `Workspace::hover` text printed as is (research R7); `--json` puts it in `hover`. Status follows the resolution, as in T006.
- [x] T009 [US1] `complete` in `src/query.rs`: the argument must be a 002 `reference-prefix` (data-model.md `Query.prefix` narrows `Query.reference` for this command); cursor at its end; `Workspace::completion` items in `sortText` order, printed `LABEL\tFEATURE\tFIRST LINE` with data-model.md `Answer item.label` and `Answer item.feature`.
- [x] T010 [US1] `ids` in `src/query.rs`, with a `Workspace` accessor in `src/workspace.rs` for a feature's definitions: each id in id order (the completion sort key), with data-model.md `Answer item.id` and `Answer item.kind`, its first line and location, printed `ID\tKIND\tpath:line:col: FIRST LINE`.
- [x] T011 [US1] The bare id with no feature (spec, Edge Cases) in `src/query.rs`: answers `nothing` with a note listing the features that define the id, so the caller retries with `--in`.
- [x] T012 [US1] Parity tests in `tests/cli.rs` for spec story 1's scenarios 1 to 7 and its edge cases: qualified and bare definitions, `--in` by number, by name and by path, and from a working directory inside a feature; references; ids in id order; completion order; JSON for each command; exit 1 for an undefined id, 3 for the twice-defined requirement in 002-sharing, 2 outside a repository and for an argument that is not a whole reference; the ambiguous `003:` namespace; the bare-id note.
- [x] T013 [P] [US1] Query parity on the corpus in `tests/corpus.rs` (SC-001): for sampled references in each corpus repository, `def`, `refs` and `hover` through the query code equal the server's `Workspace` answers at the reference's own position.
- [x] T014 [P] [US1] Query latency in `benches/lsp.rs` (SC-002): time `def` and `refs` as separate processes on each corpus repository and report their p50 and p95 beside the LSP operations; update `docs/Benchmark-Method.md`.

**Checkpoint**: story 1 works on its own; quickstart story 1 passes.

## Phase 4: User Story 2 - See broken references right after editing a spec (Priority: P2)

**Goal**: After an agent edits a file under `specs/`, the strict check's diagnostics for that feature come back as added context.

**Independent Test**: Pipe hook events into `ledger-lsp hook` for a clean feature, a broken one and a path outside `specs/`.

- [x] T015 [US2] `hook` in `src/query.rs` (research R6, contracts/cli.md, The edit hook): read data-model.md `Check hook event.file_path` from stdin; a path not under a `specs/` directory prints nothing; otherwise run `check::report` on the parent of that `specs/` directory and keep the warnings and errors (the strict check) in the edited feature's files, or in the edited file when it sits directly under `specs/`. None prints nothing; some print the `hookSpecificOutput` JSON whose `additionalContext` is one line naming the feature and then those lines (data-model.md `Hook result`). Exit 0 always, unreadable input included.
- [x] T016 [US2] Hook tests in `tests/cli.rs` (SC-003, SC-004): a temporary repository like `tests/check.rs` builds; a clean feature gives no output; an undefined citation gives that line's diagnostic in `additionalContext`; a broken citation in another feature is not reported; a file directly under `specs/` gives its own diagnostics; a path outside `specs/` and invalid JSON give no output and exit 0.
- [x] T017 [US2] Register the hook in `.claude/settings.json`: `PostToolUse`, matcher `Edit|Write`, command `"${CLAUDE_PROJECT_DIR}"/target/release/ledger-lsp hook`, timeout 10 (research R6).
- [x] T018 [P] [US2] Write `docs/Agent-Setup.md` (FR-010): the query commands, exit statuses and JSON, and how another SpecKit repository installs the hook with the `ledger-lsp` on its PATH; link it from `docs/README.md` and `README.md`.
- [x] T025 [P] [US2] Hook latency in `benches/lsp.rs` (SC-008): time `ledger-lsp hook` as a separate process on each corpus repository, for edits to sampled spec files, and report its p50 and p95 beside the queries; update `docs/Benchmark-Method.md`.

**Checkpoint**: stories 1 and 2 both work; quickstart story 2 steps 1 to 3 pass.

## Phase 5: User Story 3 - Measure whether the server helps agents (Priority: P3)

**Goal**: The benchmark of research R8: each task under each arm, measured and graded blind.

**Independent Test**: `mise run test:agents` runs every arm against a fake model API and checks what each run records and can reach.

- [x] T019 [US3] Add the target word `agents` to `mise-tasks/lint/tasks`, with the reason in the commit (constitution, Task Conventions).
- [x] T020 [US3] Write the task set in `bench/agents/`: at least 12 tasks framed as real work, a third or more needing lookups in code, each with its prompt, repository revision and answer key (FR-011, SC-005). v1 (15 tasks), frozen as is (T021).
- [x] T021 [US3] Freeze the set with the git tag `agent-tasks-v1` before spec 003's first implementation commit (FR-012). Tagged at 0e468aa.
- [x] T022 [US3] Add `mise-tasks/eval/agents` and `bench/agents/run.py` (`setup`, `run`): run Claude Code headless per task and arm under the fresh-session rules of `bench/agents/README.md`, record data-model.md `Run result`, and name the tool versions, model, harness and revision (FR-013 to FR-015). The arms are `bare`, `commands-pre-003` and `lsp-tool-pre-003` in `bench/agents/config.json` and `bench/agents/arms/`.
- [x] T026 [US3] Isolate each run in `bench/agents/run.py` and `bench/agents/Caddyfile` (research R8): a container that sees only the exported revision and its arm's tools, on a network whose only way out is the gateway, which holds the API key.
- [x] T027 [US3] Write the blind grading sheet and add `report` in `bench/agents/run.py`: refuse a missing grade (SC-006) and print each arm's medians and share of correct answers (SC-007).
- [x] T028 [US3] Test the runner end to end in `tests/agents/` with a fake model API, as `mise-tasks/test/agents` and a job in `.github/workflows/ci.yml`.
- [x] T029 [US3] Add `.github/workflows/agents.yml`, started by hand, and allow its secret in `.specify/memory/constitution.md` (Secrets and CI Permissions).
- [ ] T030 [US3] Run every arm on every task, grade the answers and report them (SC-006, SC-007). Bills the maintainer's key.
- [ ] T031 [US3] After spec 003 ships, add its arm to `bench/agents/config.json` and `bench/agents/arms/`, and run all arms (FR-013).
- [x] T032 [US3] Add the arm that uses Claude Code's `LSP` tool: `bench/agents/plugins/ledger-lsp/` and `bench/agents/arms/lsp-tool-pre-003.md`, with every arm out of `--bare` (research R9), checked by `tests/agents/`.
- [x] T033 Answer `workspace/symbol` in `src/workspace.rs` and `src/server.rs` (FR-016, research R10); test it over stdio in `tests/lsp.rs` and on every definition in `tests/corpus.rs`, and time it in `benches/lsp.rs`.
- [ ] T034 [US3] Once a release has T033, pin it for the pre-003 arms in `bench/agents/config.json` and tell the agent about `workspaceSymbol` in `bench/agents/arms/lsp-tool-pre-003.md`.

## Phase 6: Polish

- [x] T023 Run the quickstart's story 1 and story 2 scenarios, including step 4 of story 2 in Claude Code (missing binary: the edit stands and the harness reports the failure), and the project `verify` skill.
- [ ] T024 Mark finished tasks `[x]` here and run `/speckit-analyze`.

## Dependencies & Execution Order

- Phase 2 (T001 to T005) blocks both stories. T005 is independent of T001 to T004.
- Story 1 (T006 to T014) needs Phase 2. T006 to T011 touch `src/query.rs` in order; T012 follows them; T013 and T014 can run beside T012.
- Story 2 (T015 to T018) needs only T001 and T004 from Phase 2, not story 1. T018 can run any time after T015's behavior is fixed. T025 needs T015 and T014's timing harness.
- Story 3 needs stories 1 and 2 released (spec, Assumptions); T021 must land before spec 003's implementation begins. T019 comes before T022, and T022 before T026 to T029. T030 needs T029 on `main`; T031 needs spec 003.
- Polish follows the stories it checks.

## Parallel Example

```text
After T004: T005 (tests/cli.rs helpers) beside T006 (src/query.rs def)
After T012: T013 (tests/corpus.rs) beside T014 (benches/lsp.rs)
After T015: T016 (tests/cli.rs) beside T018 (docs/Agent-Setup.md)
```

## Implementation Strategy

1. Phase 2, then story 1: the MVP. Validate with quickstart story 1.
2. Story 2: the hook. Validate with quickstart story 2.
3. Release stories 1 and 2 together, so the pre-003 arm has a version to install (spec, Assumptions).
4. Write and freeze story 3's task set, then build spec 003. Its runner and the first two arms (T022 to T030) don't wait for spec 003.
