---
description: "Tasks for the Citation Walk"
---

# Tasks: Citation Walk

**Input**: Design documents from `/specs/005-citation-walk/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/walk.md, quickstart.md

**Tests**: Constitution principles II and III ask for behavior and corpus tests, and SC-001 to SC-006 are measured by tests, so every story has test tasks. Write them first and see them fail. They drive the binary over stdio (`tests/common/client.rs`) or run it as a process.

**Order**: Two pull requests, as plan.md's Delivery section says. The first is Phases 1 to 4, the second Phases 5 to 7. Either half can be reordered or dropped without changing the other's design; only Phase 2 comes before everything.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task serves

## Phase 1: Setup

- [x] T001 Create a workspace of its own for the walk in `tests/walk/specs/`, so no test that counts what `tests/fixtures` holds changes. Three small features hold:
  - a requirement cited by a second feature's requirement, which a task of that feature cites (story 1's independent test);
  - a task with a story marker that cites two requirements, and a later task that names it;
  - a requirement that goes on over several lines, with a citation on the last one;
  - an entity in both `spec.md` and `data-model.md`, named in a requirement, and a checklist item that something names;
  - a citation under a plain heading of `plan.md`, one after a `#` line inside a fenced block, and one inside an id range;
  - two requirements that cite each other, one that cites itself, and one that nothing cites;
  - a third feature that both others cite, with citations of its own inside it;
  - `tests/walk/src/sample.ts`, with one qualified citation and one bare id that two features define.

## Phase 2: Foundational (blocks every story)

- [x] T002 In `src/syntax.rs`, add `outline(text, defs)`: headings and definition extents by the rules of research R3 (data-model.md, Outline). Share the parser's heading and fence expressions. Nothing is added to `Def` or `Parsed`.
- [x] T003 In `src/workspace.rs`, split `references` so the citations of a set of entities can be asked for without a position. Each answer says whether it is ambiguous (data-model.md, Citation). `references` keeps its behavior on top of it, and every existing test passes unchanged.
- [x] T004 Create `src/walk.rs` with the items of data-model.md, Item, and their names (FR-006; contracts/walk.md, Names): `containing(path, range)` gives the innermost entity, else the section, else the file, and a code file for code. Declare it in `src/lib.rs`.

**Checkpoint**: any citation can be placed under its item. Nothing is visible yet.

## Phase 3: User Story 1 - Follow what cites a thing (Priority: P1), the MVP

**Goal**: from any entity, see what cites it, and go on from there.

**Independent Test**: on `tests/walk`, start at the first feature's requirement and reach the task in two steps, without typing an id.

### Tests for User Story 1

- [x] T005 [P] [US1] In `tests/lsp.rs`, add `walk_` tests for story 1's eight scenarios and one per kind of start (SC-006): requirement, success criterion, story, task, checklist item and data-model entity. Check names, ranges and that no `fromRanges` is empty (contracts/walk.md).
- [x] T006 [P] [US1] In `tests/lsp.rs`, add the edge cases of the start: plain text inside an entity, an entity with two definitions, an undefined reference and text in no entity (both `null`), and a request while the first index runs.
- [x] T007 [P] [US1] In `tests/corpus.rs`, check for every entity of the corpus that one step's citations equal find-references without self-citations (SC-001). That also shows that nothing which only looks related gets in (FR-008).
- [x] T008 [P] [US1] Write `tests/corpus/walk-gold.txt`: at least 50 corpus citations from all five repositories, each with the item a reader says contains it. Pick them by a fixed stride over all citations and read them before looking at the tool's answer. Add the test to `tests/corpus.rs`; it fails under 98% (SC-004).

### Implementation for User Story 1

- [x] T009 [US1] In `src/walk.rs`, add `start(path, position)` by the table in contracts/walk.md for entities (FR-001) and `citing(entity)`: citations grouped by item, self-citations dropped, certain items first (FR-002, FR-004, FR-005, FR-007).
- [x] T010 [US1] In `src/server.rs`, announce `callHierarchyProvider`, and handle `prepareCallHierarchy` and `incomingCalls` through `answer`, so they hold up under a panic like every other request. `data` names the feature and the entity, so an edit between two steps does not lose the item.

### Editors for User Story 1

- [x] T011 [P] [US1] In `editors/nvim/test/e2e.lua`, walk two steps from a requirement with `vim.lsp.buf.incoming_calls()`, using `^` between them (FR-011, research R2).
- [x] T012 [P] [US1] In `editors/vscode/src/test/`, walk the same two steps with `vscode.prepareCallHierarchy` and `vscode.provideIncomingCalls` (FR-011).

**Checkpoint**: story 1 works in both editors.

## Phase 4: User Story 2 - Follow what a thing cites (Priority: P2)

**Goal**: the same walk in the other direction.

**Independent Test**: from the task that cites two requirements, get exactly those and its story; open one and get what its text cites.

- [x] T013 [P] [US2] In `tests/lsp.rs`, add `walk_` tests for story 2's scenarios, and for an id range, a section as the start (`[]`) and an entity with two texts (research R7).
- [x] T014 [P] [US2] In `tests/corpus.rs`, check that for every pair of entities the two directions agree (SC-002).
- [x] T015 [US2] In `src/walk.rs`, add `cited(entity, definition)`: every reference and every defined id inside a range in that definition's extent, resolved as `references` resolves it (FR-003, research R4). Handle `outgoingCalls` in `src/server.rs`.

### Finish the first pull request

- [x] T016 In `benches/lsp.rs`, add `walk incoming` and `walk outgoing` from an entity (FR-012). p95 is under 10 ms on the largest repository (SC-003).
- [x] T017 [P] Document the walk in `docs/LSP-Capabilities.md` and how to start it in each editor in `docs/Editor-Setup.md` (FR-011). Say that an empty walk does not mean nothing depends on the start.
- [x] T018 [P] Amend principle IV of `.specify/memory/constitution.md` to name the call hierarchy among the measured operations, with a minor version bump and the reason in the commit message.
- [ ] T019 In a Claude Code session with the plugin, run quickstart section 5. Record in research R2 which items it follows when a start has several.
- [ ] T020 Run the `verify` skill, then record a demo GIF of a two-step walk with VHS and embed it in the pull request's description.

**Checkpoint**: first pull request. Useful alone, and no later task changes it.

## Phase 5: User Story 3 - Walk from a whole feature (Priority: P2)

**Goal**: what in the other features leans on this one, and what it leans on.

**Independent Test**: start at the third feature of `tests/walk` and get both citing items, each with what it cites, and nothing from the feature itself.

- [ ] T021 [P] [US3] In `tests/lsp.rs`, add `walk_` tests for story 3's scenarios, from a title and from a namespace, and for a namespace two features share, a bare id in code left out, and a citation outside `spec.md` given at the title (research R6).
- [ ] T022 [US3] In `src/walk.rs`, add the feature as a start, in both directions, in one pass that skips every reference that cannot cross features before resolving it (FR-013, research R5 and R6). Put the inner entities in the names (contracts/walk.md, Names).
- [ ] T023 [US3] In `src/server.rs`, give the feature from `prepareCallHierarchy` on a namespace and on a `spec.md` title line, and accept it in both directions.
- [ ] T024 [US3] In `benches/lsp.rs`, add `walk feature incoming` and `walk feature outgoing` (FR-012). Do this right after T022: the prototype's plain version was too slow, so p95 under 10 ms is not yet shown.
- [ ] T025 [P] [US3] In `editors/nvim/test/e2e.lua` and `editors/vscode/src/test/`, walk one step from a feature (FR-011).

**Checkpoint**: story 3 works in both editors.

## Phase 6: User Story 4 - Walk from the command line (Priority: P2)

**Goal**: an agent gets a walk of several steps in one answer.

**Independent Test**: run the command on the two-step chain and compare its items with the server's, step by step.

- [ ] T026 [P] [US4] In `tests/cli.rs`, add `walk_` tests for:
  - story 4's scenarios, against the server's answers;
  - a circle, `--limit`, `--cites`, a feature by number and by name;
  - text and JSON output, and every exit status of contracts/walk.md.
- [ ] T027 [US4] In `src/walk.rs`, add the walk of several steps (data-model.md, Walk): breadth first, each item once at its fewest steps, the start left out (FR-010).
- [ ] T028 [US4] In `src/server.rs`, let `scan_for` take several keys, for one scan of the code files after the Markdown walk is known (research R8). `refs` uses it with one.
- [ ] T029 [US4] In `src/query.rs` and `src/main.rs`, add `ledger-lsp walk` by contracts/walk.md: the flags, a feature as the argument, text and JSON output, notes and exit statuses (FR-009).
- [ ] T030 [US4] In `benches/lsp.rs`, add `query walk` beside the other commands (research R9).

**Checkpoint**: an agent reaches an item two citations away with one id (SC-005).

## Phase 7: Polish

- [ ] T031 [P] Document the command in `docs/Agent-Setup.md` and the feature start in `docs/Editor-Setup.md`. Say that the feature start is mostly empty where features do not cite each other with a namespace (research R5).
- [ ] T032 [P] Name `walk` in the command list of `README.md`, and in the help text in `src/main.rs`.
- [ ] T033 Run every section of quickstart.md and the `verify` skill, then record a demo GIF of the command and embed it in the second pull request's description.

## Dependencies

- The fixtures of T001 come first. T002 and T003 can go in parallel; T004 needs T002.
- Story 1 needs Phase 2. Story 2 needs T009 and T010.
- Story 3 needs Phase 2 and T010; its outgoing half needs T015.
- Story 4 needs T009 and T015. It needs story 3 only for a feature as the argument.
- FR-014 has no task of its own: T007 and T014 run over every kind the grammar has, so a new kind is covered when it is added.

## Parallel examples

- Story 1: T005 with T007 and T008, then T011 with T012. T005 and T006 share a file.
- Story 2: T013 with T014. T017 with T018.
- Story 3: T021 can be written while T022 is built.
- Story 4: T026 can be written while T027 and T028 are built.

## Implementation strategy

1. **MVP**: Phases 1 to 3. It answers the question asked before a change.
2. Add Phase 4 and open the first pull request.
3. Phases 5 to 7 are the second pull request. If agents matter sooner than whole features, do Phase 6 before Phase 5 and leave a feature as the argument for later.
