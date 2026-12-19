---
description: "Tasks for Ledger LSP"
---

# Tasks: Ledger LSP

**Input**: Design documents from `/specs/001-ledger-lsp/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [x] T001 Create the cargo crate, `mise.toml` tools and tasks (FR-014)
- [x] T002 [P] Add `scripts/corpus.sh` with pinned corpus revisions (NFR-002)
- [x] T003 [P] Configure pstack and SpecKit for agents in `.claude/settings.json`

## Phase 2: Foundational

- [x] T004 Implement `src/text.rs` line index and UTF-16 positions
- [x] T005 Implement `src/syntax.rs` per contracts/grammar (FR-001, FR-002, FR-010)
- [x] T006 Add the `grammar_rules` test linking grammar productions to `src/syntax.rs`
- [x] T007 Implement `src/workspace.rs` roots, features and resolution (FR-003, FR-011)
- [x] T008 Create `tests/fixtures/specs/` covering every Edge Case in spec.md

## Phase 3: User Story 1 - Jump from a reference to its definition (Priority: P1)

- [x] T009 [US1] Implement `textDocument/definition` in `src/server.rs` (FR-004)
- [x] T010 [P] [US1] Stdio e2e test for definition in `tests/lsp.rs`

## Phase 4: User Story 2 - See every use of an entity (Priority: P1)

- [x] T011 [US2] Implement `textDocument/references` (FR-005)
- [x] T012 [P] [US2] Stdio e2e test for references

## Phase 5: User Story 4 - Catch broken references as you type (Priority: P1)

- [x] T013 [US4] Publish diagnostics on open, change and watched-file events (FR-007, FR-008, FR-009)
- [x] T014 [P] [US4] Stdio e2e test for each diagnostic code

## Phase 6: User Story 3 - Read an entity without leaving the line (Priority: P2)

- [x] T015 [US3] Implement `textDocument/hover` (FR-006)
- [x] T016 [P] [US3] Stdio e2e test for hover

## Phase 7: User Story 5 - Use it in my editor today (Priority: P2)

- [x] T017 [P] [US5] Neovim plugin in `editors/nvim/` and headless e2e test (FR-012)
- [x] T018 [P] [US5] VS Code extension in `editors/vscode/` and e2e test (FR-012)

## Phase 8: Polish & Cross-Cutting Concerns

- [x] T019 Corpus test `tests/corpus.rs` over the pinned repositories (SC-001)
- [x] T020 Benchmarks `benches/lsp.rs` and `scripts/bench-report.sh` (NFR-001, SC-002)
- [x] T021 CI workflow running the `mise` tasks (SC-003)
- [x] T022 release-please workflow and binary matrix (FR-013, SC-004)
- [x] T023 README with install instructions for both editors
- [x] T024 [P] Neovim e2e in the VHS container with `editors/nvim/test/demo.tape` (FR-012)
- [x] T025 Docs in `docs/`; `scripts/bench-report.sh` for CI job summaries and release notes (FR-015)
- [x] T026 Mutation testing task and tests for every surviving mutant that was not dead code (FR-016)
- [x] T027 Neovim e2e on every version in `editors/nvim/test/versions.txt` in CI (FR-012)
- [x] T028 `ledger-lsp check --strict`, used by `lint:specs` (FR-017)
