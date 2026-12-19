---
description: "Tasks for Ledger LSP"
---

# Tasks: Ledger LSP

**Input**: Design documents from `/specs/001-ledger-lsp/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [ ] T001 Create the cargo crate, `mise.toml` tools and tasks (FR-014)
- [ ] T002 [P] Add `scripts/corpus.sh` with pinned corpus revisions (NFR-002)
- [ ] T003 [P] Configure pstack and SpecKit for agents in `.claude/settings.json`

## Phase 2: Foundational

- [ ] T004 Implement `src/text.rs` line index and UTF-16 positions
- [ ] T005 Implement `src/syntax.rs` per contracts/grammar (FR-001, FR-002, FR-010)
- [ ] T006 Add the `grammar_rules` test linking grammar productions to `src/syntax.rs`
- [ ] T007 Implement `src/workspace.rs` roots, features and resolution (FR-003, FR-011)
- [ ] T008 Create `tests/fixtures/specs/` covering every Edge Case in spec.md

## Phase 3: User Story 1 - Jump from a reference to its definition (Priority: P1)

- [ ] T009 [US1] Implement `textDocument/definition` in `src/server.rs` (FR-004)
- [ ] T010 [P] [US1] Stdio e2e test for definition in `tests/lsp.rs`

## Phase 4: User Story 2 - See every use of an entity (Priority: P1)

- [ ] T011 [US2] Implement `textDocument/references` (FR-005)
- [ ] T012 [P] [US2] Stdio e2e test for references

## Phase 5: User Story 4 - Catch broken references as you type (Priority: P1)

- [ ] T013 [US4] Publish diagnostics on open, change and watched-file events (FR-007, FR-008, FR-009)
- [ ] T014 [P] [US4] Stdio e2e test for each diagnostic code

## Phase 6: User Story 3 - Read an entity without leaving the line (Priority: P2)

- [ ] T015 [US3] Implement `textDocument/hover` (FR-006)
- [ ] T016 [P] [US3] Stdio e2e test for hover

## Phase 7: User Story 5 - Use it in my editor today (Priority: P2)

- [ ] T017 [P] [US5] Neovim plugin in `editors/nvim/` and headless e2e test (FR-012)
- [ ] T018 [P] [US5] VS Code extension in `editors/vscode/` and e2e test (FR-012)

## Phase 8: Polish & Cross-Cutting Concerns

- [ ] T019 Corpus test `tests/corpus.rs` over the pinned repositories (SC-001)
- [ ] T020 Benchmarks `benches/lsp.rs` and `BENCHMARKS.md` (NFR-001, SC-002)
- [ ] T021 CI workflow running the `mise` tasks (SC-003)
- [ ] T022 release-please workflow and binary matrix (FR-013, SC-004)
- [ ] T023 README with install instructions for both editors
