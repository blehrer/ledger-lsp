# Tasks: Citable Contracts

**Input**: Design documents from `/specs/008-citable-contracts/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md

**Tests**: Included. The constitution asks for them through the binary, over stdio and in both editors (principles II and III).

**Order**: Two pull requests, as plan.md's Delivery section says: Phases 1 to 4, then Phase 5. If T004 shows that the budgets of SC-006 do not hold, stop and ask the maintainer.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task serves

## Phase 1: Setup

- [x] T001 Write `tests/corpus/contracts-gold.txt` with a separate script that is not kept: repository, file, line, path as written, contract it means, by research R2 to R4. Read at least 50 of its lines against the files (SC-001, SC-002). Commit it before the parser.
- [x] T002 [P] Create the fixture `tests/contracts/`: two features that name one contract in different ways, three that have a file of the same name, a `contracts/` folder at the top, code that names contracts in comments and strings, and the near misses of the spec's edge cases.

## Phase 2: Foundational (blocks every story)

- [x] T003 Add `contract-ref` and its parts to `specs/001-ledger-lsp/contracts/grammar/references.bnf` and, in the same commit, read them in `src/syntax.rs` into a list of their own (data-model.md, Contract path; FR-002, FR-004). In `src/code.rs`, let the quick test pass `contracts/`, and report whether a region is a comment or a string.
- [x] T004 In `src/workspace.rs` and `src/server.rs`, keep the contracts that the scan passes (data-model.md, Contract; FR-001). Measure the scan and the commands before and after on the largest corpus repository (SC-006).
- [x] T005 In `src/workspace.rs`, resolve a path by the places of research R4 (FR-003), a linked `specs/` included.

**Checkpoint**: every path of T001 resolves to its contract, and no diagnostic in the snapshots changes (SC-003).

## Phase 3: User Story 1 - See who relies on a contract (Priority: P1), the MVP

**Goal**: from a contract, every path that means it, however it is written.

**Independent Test**: two features and one code file name a contract by different paths; ask for its references and get all three.

- [x] T006 [P] [US1] In `tests/lsp.rs`, add `contract_` tests of references: story 1's scenarios 1 to 3, the edge cases, and an added, renamed or removed contract (FR-011).
- [x] T007 [P] [US1] In `tests/cli.rs`, add `contract_` tests of `refs`: by a path from the working directory and by `--in`, a contract that nothing names, `--json`, and each exit status (contracts/contract-paths.md, Commands).
- [x] T008 [US1] In `src/workspace.rs` and `src/server.rs`, answer references on a path (FR-005), and watch `**/contracts/**` (FR-011).
- [x] T009 [US1] In `src/query.rs`, accept a contract's path in `refs` (FR-006).
- [x] T010 [US1] In `benches/lsp.rs`, add a row for references on a contract (FR-012).

**Checkpoint**: the question the feature exists for has an answer, in an editor and a terminal.

## Phase 4: User Story 2 - Follow a path to its contract (Priority: P1)

**Goal**: definition opens the contract, and hover says what it is.

**Independent Test**: follow a path written in each of the ways of T001, from an editor and a terminal.

- [x] T011 [P] [US2] In `tests/lsp.rs` and `tests/cli.rs`, add tests of definition and hover: story 2's scenarios, an id inside a link's text, a file that is not text, and a linked `specs/`.
- [x] T012 [US2] In `src/workspace.rs` and `src/query.rs`, answer definition and hover on a path (FR-005, FR-006).
- [x] T013 [P] [US2] In `editors/vscode/src/extension.ts`, watch `**/contracts/**`. Test definition on a path in `editors/vscode/src/test/e2e.ts` and `editors/nvim/test/e2e.lua`.
- [x] T014 [US2] Update `docs/Reference-Syntax.md`, `docs/Agent-Setup.md` and `docs/Editor-Setup.md`, and record a demo in `docs/media/`.

**Checkpoint**: the first pull request.

## Phase 5: User Story 3 - Walk through a contract (Priority: P2)

**Goal**: a walk goes on through a contract.

**Independent Test**: from a requirement that only a contract cites, take two steps and reach a task that names the contract.

- [ ] T015 [P] [US3] In `tests/lsp.rs` and `tests/cli.rs`, add tests of the walk: the story's three scenarios, an entity that a contract defines, a whole feature, and the title line as a start.
- [ ] T016 [US3] In `src/walk.rs`, add the Contract item, in place of a contract's headings and code (data-model.md, Item: Contract; FR-007).
- [ ] T017 [US3] In `src/server.rs` and `src/query.rs`, give and accept the item (contracts/contract-paths.md, The walk).
- [ ] T018 [US3] In `tests/corpus.rs`, check that references and the first step hold the same citations for every contract (SC-005). Document the walk in `docs/`.

**Checkpoint**: the second pull request.

## Dependencies

- T001 comes before T003, so that the gold file owes nothing to the parser.
- T003 to T005 block every story, in that order.
- Story 2 needs only Phase 2. Story 3 needs story 1.

## Parallel examples

- T006 and T007 are in different files. T013 needs only T012.

## Implementation strategy

Stories 1 and 2 are one pull request, because the same path has to mean the same file in both directions.
