---
description: "Tasks for Reference Completion"
---

# Tasks: Reference Completion

**Input**: Design documents from `/specs/002-reference-completion/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/completion.md, quickstart.md

**Tests**: The constitution requires tests driven over stdio (principle III) and on the corpus (principle II), and SC-004 asks for editor e2e tests, so every story has test tasks.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task serves

Fixture facts the tests rely on (`tests/fixtures/specs/`):
- 001-photo-albums and 002-sharing both define the third functional requirement, and 002-sharing defines it twice;
- 003-import-a and 003-import-b share a number;
- `specs/README.md` sits at the top of the root;
- 001-photo-albums has `tasks.md`, `data-model.md` and a checklist.

## Phase 1: Setup

No setup: the plan adds no crate, dependency, task or tool.

## Phase 2: Foundational (blocks every story)

- [x] T001 Parse the completion context in `src/workspace.rs`. Implement `reference-prefix` from contracts/completion.md, building data-model.md `Completion Context.token`, `Completion Context.replace`, `Completion Context.namespace`, `Completion Context.prefix` and `Completion Context.marker` from the document's current text and a UTF-16 position (reuse `src/text.rs`). `Completion Context.replace` extends to the end of a reference under the cursor (FR-009). Lines inside mermaid fences give no context (FR-001). Mark the code for each production with `// completion: <rule>`, and extend the `grammar_rules` test in `src/syntax.rs` to check those markers against the EBNF in contracts/completion.md, as it does for 001's grammar (constitution principle I).
- [x] T002 Implement id matching (research R4) and insert forms in `src/workspace.rs`. The insert form follows data-model.md `Completion Item.insert` and the Insert Form table; a key with no form yields no item (research R5).
- [x] T003 Build completion items in `src/workspace.rs` per the "Each item" table of contracts/completion.md:
  - one item per data-model.md `Completion Item.feature` and `Completion Item.key`;
  - `Completion Item.defs` with more than one entry appends `(defined N times)` to `detail`;
  - `Completion Item.rank` orders `sortText`;
  - documentation comes from the same `describe` text as hover (FR-004);
  - `filterText` is the token (research R3);
  - the feature name goes in `labelDetails` only when the client supports it, otherwise at the start of `detail`.
- [x] T004 Wire `textDocument/completion` in `src/server.rs`:
  - `completionProvider` with the trigger characters of contracts/completion.md;
  - record `labelDetailsSupport` from `initialize`;
  - answer a `CompletionList` with `isIncomplete: true`, or an empty list when T001 finds no context.
- [x] T005 [P] Add test helpers in `tests/lsp.rs`: request completion at a position, apply an item's `textEdit`, and resolve the inserted text with `textDocument/definition` (the FR-006 round trip).

**Checkpoint**: completion answers, with no context handled yet beyond parsing.

## Phase 3: User Story 1 - Pick where an id comes from (Priority: P1) 🎯 MVP

**Goal**: A typed id lists every feature that defines it, the current feature first, and inserts a form that resolves to the pick.

**Independent Test**: In 002-sharing's spec, request completion on the id both fixture features define. Two items come back, 002's first; each round-trips to its own definition.

- [x] T006 [US1] Answer bare id-prefix contexts in `src/workspace.rs`: one item per matching (feature, key) across the root, data-model entities excluded (FR-002, FR-005, FR-008).
- [x] T007 [P] [US1] Stdio tests in `tests/lsp.rs`, covering spec story 1's scenarios:
  - the shared id: order, bare versus `001:` insert, and the duplicate in 002-sharing shown once and marked;
  - a partial id with fewer leading zeros;
  - 003-import-a's id inserted with its full directory name;
  - every item qualified in `specs/README.md`;
  - the cursor inside an existing reference, replaced whole (FR-009);
  - every item round-tripping through T005's helper (FR-006).

**Checkpoint**: Bottom-up completion works and is tested on its own.

## Phase 4: User Story 2 - Browse a feature's entities (Priority: P1)

**Goal**: A namespace lists its feature's entities, narrowing as an id or name is typed.

**Independent Test**: Request completion after `001:` (all of 001-photo-albums' entities, data-model entities included), and again after `001:` then `FR-` (only its requirements). Each round-trips.

- [x] T008 [US2] Answer namespace-prefix contexts (features as `Module` items whose `detail` is the feature's title, per contracts/completion.md, inserting the shortest unique namespace and `:`) and qualified contexts (that feature's entities matching the id or name prefix) in `src/workspace.rs` (FR-003, FR-008).
- [x] T009 [P] [US2] Stdio tests in `tests/lsp.rs` covering spec story 2's scenarios:
  - namespace prefix `00`;
  - `001:` with nothing after it;
  - `001:` then an id prefix;
  - `001:` then a name prefix;
  - a namespace that matches several features and gets no items.

**Checkpoint**: Both directions work.

## Phase 5: User Story 3 - Complete in both editors, only where it helps (Priority: P2)

**Goal**: Story markers offer local stories only, prose gets nothing, and both editors show completion without setup.

**Independent Test**: Each editor's e2e test types an id prefix and a namespace, accepts an item and asserts the inserted text. A typed sentence opens no list.

- [x] T010 [US3] Answer story-marker contexts in `src/workspace.rs`: only the document's own feature's stories, inserting `US<n>` inside the brackets (FR-007).
- [x] T011 [P] [US3] Stdio tests in `tests/lsp.rs`: a marker in 001-photo-albums' `tasks.md` offers only its stories; each word of a prose sentence and positions inside a mermaid fence give empty lists (FR-001).
- [x] T012 [US3] Add an `on_attach` to `editors/nvim/lsp/ledger_lsp.lua` that calls `vim.lsp.completion.enable(true, client.id, bufnr, { autotrigger = true })` (research R7, FR-010).
- [x] T013 [US3] Extend `editors/nvim/test/e2e.lua`: type an id prefix, accept the first item, assert the inserted reference. Run on every version in `editors/nvim/test/versions.txt` (SC-004, research R3's risk).
- [x] T014 [P] [US3] Extend `editors/vscode/src/test/e2e.ts`: trigger completion on an id prefix, accept the first item, assert the inserted reference (SC-004).
- [x] T015 [P] [US3] Document completion in `docs/Editor-Setup.md`, `README.md` and `docs/LSP-Capabilities.md`:
  - `docs/Editor-Setup.md`: the Neovim config-only snippet gains the `on_attach` line, and a note says how to opt out for completion plugins;
  - `README.md` and `docs/README.md` list completion among the features;
  - `docs/LSP-Capabilities.md` marks `completionProvider` as declared.

**Checkpoint**: All three stories work in both editors.

## Phase 6: Polish & Cross-Cutting

- [x] T016 [P] Corpus round-trip test in `tests/corpus.rs` per quickstart.md §2: every entity, requested on its full id and its qualified form from one document per feature and from each top-level document, inserts a reference that resolves to it (SC-001).
- [x] T017 [P] Corpus prose test in `tests/corpus.rs`: at most 1% of word positions on reference-free lines get items (SC-003). If it fails, tune research R2's namespace floor.
- [x] T018 [P] Add the `completion` operation to `benches/lsp.rs`, timed at each sampled reference with its last character removed:
  - count an answer with no items as an error, as an empty hover is;
  - check p95 < 10 ms on the largest repository (FR-011, SC-002), and if not, move documentation to `completionItem/resolve` (research R8), then cap the answer (T022, FR-012);
  - explain the operation, its positions and its error rule in `docs/Benchmark-Method.md`, as principle IV requires before numbers are reported.
- [x] T019 Amend `.specify/memory/constitution.md` principle IV to list completion among the measured operations; version 1.5.0.
- [x] T020 [P] Update the `src/workspace.rs` layout line in `CLAUDE.md` to name completion.
- [x] T022 Cap answers at 200 items, ordered current feature, then id, then feature name, in `src/workspace.rs` (FR-012, research R10); test the cut and the order, and let the corpus round trip accept an entity missing only from a full answer.
- [x] T023 Match typed zeros as the feature's padding and insert ids in the feature's spelling, in `src/workspace.rs` (research R4, analysis finding I1); test through completion a one-digit, a five-digit and a story-dash feature, and match corpus round-trip items by their `data` id.
- [x] T021 Verify with the project `verify` skill: `mise run check` (001's tests unchanged, SC-005), `mise run test:corpus`, `mise run test:nvim --container`, `mise run test:vscode`. Then mark the finished tasks here and run `/speckit-analyze`. Done 2026-12-20: check, test:corpus and test:vscode passed; test:nvim passed headless on 0.11.7, 0.12.7 and 0.13.0, and its container run (which re-records the demo GIF) was left to CI, as this session had no Docker daemon.

## Dependencies

- Phase 2 runs in order: T001, T002, T003, T004. T005 needs only T004's capability to exist.
- Stories need Phase 2. Story 1 (T006, T007) and story 2 (T008, T009) are independent of each other.
- Story 3's server task T010 is independent too. Its editor tasks (T012 to T015) need at least one of stories 1 and 2 to produce items.
- Polish: T016 and T017 need stories 1 and 2, T018 needs T004, T019 goes with T018, T022 needs T006 and T008 and follows T018's measurement, T023 follows T022, and T021 is last.

## Parallel Examples

- After Phase 2: T006 and T008 touch the same file, so run them in sequence. Their tests, T007 and T009, can be written in parallel.
- Story 3: T013 (Neovim), T014 (VS Code) and T015 (docs) run in parallel once T012 is in.
- Polish: T016, T017, T018 and T020 run in parallel.

## Implementation Strategy

1. **MVP**: Phase 2 and story 1, bottom-up completion, which is the case only the server can answer. Ship behind nothing: an editor that gets items for bare ids is already useful.
2. Add story 2 (top down), then story 3 (markers, prose silence, editors).
3. Polish proves SC-001 to SC-003 on the corpus and publishes the latency.

Commits follow CLAUDE.md: the server feature is `feat:`. Editor and docs changes can be separate commits in the same PR.
