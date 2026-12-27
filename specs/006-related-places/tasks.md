---
description: "Tasks for Related Places"
---

# Tasks: Related Places

**Input**: Design documents from `/specs/006-related-places/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/related.md, quickstart.md

**Tests**: Constitution principles II and III ask for behavior and corpus tests, and SC-001 to SC-005 are measured by tests, so every story has test tasks. Write them first and see them fail. They run the binary as a process or drive it over stdio.

**Order**: Three pull requests, as plan.md's Delivery section says: Phases 1 to 3, Phase 4, Phase 5. Phase 1 comes before any scoring code. If SC-002 fails at T010, stop and ask the maintainer.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task serves

## Phase 1: Setup

- [x] T001 Write the second set of known lines in `tests/corpus/related-gold.txt`, by research R8's rules: three items from openelis and two from skills-viewer, of at least three kinds, found by reading and not by searching for the item's words. Commit it alone, before any code of this feature, so the history shows the order.
- [x] T002 Add the first set of R8 to the same file, marked as the first. Copy the two features of this repository that it needs, as they were at `a2e894d`, to `tests/related-first/specs/`, leaving out files that hold no known line.
- [x] T003 [P] Create the fixture `tests/related/specs/`: small features that hold story 1's six scenarios and the edge cases of a file that many tasks name, an item of common words only and an ambiguous id.

## Phase 2: Foundational (blocks every story)

- [x] T004 In `src/walk.rs`, let other modules ask which item holds a line, with its extent and name (005:FR-004), reading each file once per request. The walk's own answers do not change.

**Checkpoint**: any line can be placed under its item. Nothing is visible yet.

## Phase 3: User Story 1 - List places that may be related (Priority: P1), the MVP

**Goal**: a ranked list of items that may depend on the start without citing it, each with its reason.

**Independent Test**: on the second set of known lines, count how many are in the first 20 places.

### Tests for User Story 1

- [x] T005 [P] [US1] In `tests/cli.rs`, add `related_` tests on `tests/related`: story 1's six scenarios, the edge cases, `--limit`, `--in`, `--json`, the first line that says these are suggestions, and each exit status (contracts/related.md).
- [x] T006 [P] [US1] In `tests/corpus.rs`, check both sets of known lines (SC-001, SC-002), and that no listed place cites its start, for every entity of the corpus (SC-003).

### Implementation for User Story 1

- [x] T007 [US1] Create `src/related.rs` with the score of research R2 and the grouping of R3 for one entity (data-model.md, Place and Reason; FR-003 to FR-005). Declare it in `src/lib.rs`.
- [x] T008 [US1] In `src/related.rs`, add a whole feature as the start (research R4), and measure it on the largest corpus repository before going on (SC-004).
- [x] T009 [US1] In `src/query.rs` and `src/main.rs`, add `ledger-lsp related` with text and JSON output (FR-006).
- [x] T010 [US1] Run T006. If fewer than half of the second set's lines are in the first 20 places, stop: record the result in research R8 and ask the maintainer. Do not tune the weights on this set.
- [x] T011 [US1] In `benches/lsp.rs`, add rows for `related` on an entity and on a feature (FR-013).
- [x] T012 [US1] Document the command in `docs/Agent-Setup.md`, and record a demo of it in `docs/media/`.

**Checkpoint**: the first pull request. The list is useful to an agent or a person at a terminal.

## Phase 4: User Story 2 - Hand the question to my agent (Priority: P2)

**Goal**: one pick in the editor, and the prompt is on the clipboard.

**Independent Test**: give the prompt to an agent in the same repository, and see it answer each question without first searching for the item.

### Tests for User Story 2

- [ ] T013 [P] [US2] In `tests/cli.rs`, add tests of `--prompt`: its sections in order, what is cut first, the counts, and quoted text that holds a fence or an instruction (research R9).
- [ ] T014 [P] [US2] In `tests/lsp.rs`, add tests of the action: on each kind of definition and a spec's title, `null` elsewhere and for a client that did not opt in, the same bytes as the command, and hover, definition and references unchanged (FR-002, FR-007).

### Implementation for User Story 2

- [ ] T015 [US2] In `src/related.rs`, build the prompt (FR-008, FR-009), and print it from the command.
- [ ] T016 [US2] In `src/server.rs`, add the code action and the `ledger-lsp.prompt` command for clients that opt in. Add the code action to principle IV's list in `.specify/memory/constitution.md`.
- [ ] T017 [P] [US2] In `editors/nvim/lsp/ledger_lsp.lua`, opt in and copy the prompt. Test it in `editors/nvim/test/e2e.lua`.
- [ ] T018 [P] [US2] In `editors/vscode/src/extension.ts`, do the same. Test it in `editors/vscode/src/test/e2e.ts`.
- [ ] T019 [US2] In `benches/lsp.rs`, add a row for offering the action. Update `docs/Editor-Setup.md`, `docs/Agent-Setup.md` and `docs/LSP-Capabilities.md`, and record a demo.

**Checkpoint**: the second pull request.

## Phase 5: User Story 3 - Notice statements that have expired (Priority: P3)

**Goal**: requirements, criteria, stories and data-model entities that name something a later feature calls gone.

**Independent Test**: in a repository where one feature requires a field by name and a later one calls it legacy, get the first with the second as evidence.

- [ ] T020 [US3] Before any code, the maintainer reads the five items of research R7 and says which are out of date (SC-005). If fewer than half are, leave this phase out.
- [ ] T021 [P] [US3] In `tests/cli.rs`, add tests of `--expired`: the story's three scenarios, a denial ("never removed"), and a file name that is not a name.
- [ ] T022 [US3] In `src/related.rs` and `src/query.rs`, add `--expired` by research R7's rule (FR-011, FR-012).
- [ ] T023 [US3] In `tests/corpus.rs`, add a snapshot of what it lists. Document it in `docs/Agent-Setup.md`.

**Checkpoint**: the third pull request.

## Dependencies

- Phase 1 comes first: T001 before everything, then T002 and T003 in either order.
- T004 blocks every story. Story 2 needs story 1's list. Story 3 needs only T004.
- Within a story, tests come before the code they test.

## Parallel examples

- Story 1: T005 and T006 are in different files.
- Story 2: T013 with T014, then T017 with T018.

## Implementation strategy

Story 1 alone is the MVP. Its corpus test decides whether the rest is worth building.
