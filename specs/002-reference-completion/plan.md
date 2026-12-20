# Implementation Plan: Reference Completion

**Branch**: `claude/spec-002-completion-179772836317723` | **Date**: 2026-12-20 | **Spec**: [spec.md](./spec.md)

## Summary

The server answers `textDocument/completion` for entity references, in two
directions:
- **Bottom up**: a typed id lists every feature that defines it, with the
  current feature first.
- **Top down**: a namespace lists its feature's entities.

Items come from feature 001's existing index. Each inserts a reference form
001's grammar already recognizes, and that reference resolves to the chosen
entity. The parser does not change (research R1). The work is one handler in
`src/workspace.rs`, the capability in `src/server.rs`, one line in the Neovim
config, and new tests and a benchmark row. See [research.md](./research.md)
for the decisions and
[contracts/completion.md](./contracts/completion.md) for the request contract.

## Technical Context

**Language/Version**: Rust stable (edition 2024); Lua for the Neovim config

**Primary Dependencies**: tower-lsp 0.20 (`CompletionItem`, `CompletionList`, `TextEdit`); nothing new

**Storage**: N/A: reads 001's in-memory index

**Testing**:
- cargo test: `tests/lsp.rs` over stdio.
- Corpus round-trip and prose tests in `tests/corpus.rs`.
- Neovim headless e2e on 0.11.7, 0.12.7 and 0.13.0.
- VS Code e2e.

**Target Platform**: Linux, macOS, Windows, as in 001

**Project Type**: CLI language server with two editor clients

**Performance Goals**: SC-002: completion p95 < 10 ms on the largest corpus repository

**Constraints**:
- No grammar change (FR-006, SC-005).
- UTF-16 positions.
- One request per keystroke (`isIncomplete`, research R3).

**Scale/Scope**: Largest corpus repository has about 760 markdown files; a feature defines up to a few hundred entities

## Constitution Check

| Principle | How this plan meets it |
| --- | --- |
| I. Grammar is the contract | Recognition doesn't change, so `contracts/grammar` and the parser markers stay as they are. The completion prefixes are written as EBNF in [contracts/completion.md](./contracts/completion.md), with `// completion: <rule>` markers that the `grammar_rules` test checks, and every inserted form is a production of 001's `reference` (FR-006). |
| II. Prove it on real specs | Corpus round-trip test (SC-001) and prose test (SC-003) over the five pinned repositories. 001's corpus snapshot is unchanged. |
| III. Test behavior | Completion is tested over stdio in `tests/lsp.rs` and in both editors' e2e tests (SC-004). There are no unit tests of internal helpers. |
| IV. Measured latency | `completion` joins `benches/lsp.rs` and is published with the other operations (FR-011). The principle's list of operations gains "completion" in an amendment (see below). |
| V. Simplicity | No new crate, module or setting. Documentation comes through `completionItem/resolve`: the benchmark found it was 40% of a 900 KB answer on the largest repository (research R8). |
| Task Conventions | No new task. Existing `test:*`, `bench` and `check` cover it. |
| Secrets and CI Permissions | No workflow or secret change |

**Gate**: passes. One follow-up: principle IV names the measured operations,
so adding completion is an amendment (1.4.0 → 1.5.0, MINOR: a section
expanded). It lands in the same PR as the benchmark row.

**Re-check after Phase 1**: The contract, data model and quickstart add no
syntax, setting or dependency. Every requirement has a test in
[quickstart.md](./quickstart.md). The gate still passes.

## Project Structure

### Documentation (this feature)

```text
specs/002-reference-completion/
├── spec.md
├── plan.md                 # this file
├── research.md             # R1–R9
├── data-model.md           # Completion Context, Completion Item, Insert Form
├── quickstart.md           # validation scenarios
├── contracts/
│   └── completion.md       # textDocument/completion contract and prefix EBNF
├── checklists/requirements.md
└── tasks.md                # /speckit-tasks
```

### Source Code (repository root)

```text
src/
├── workspace.rs        # + completion(path, pos): context, matching, insert forms
├── server.rs           # + completionProvider capability and handler
└── text.rs             # (existing UTF-16 helpers reused)
tests/
├── fixtures/specs/     # + shared ids across features where the scenarios need them
├── lsp.rs              # + completion scenarios (quickstart §1)
└── corpus.rs           # + round trip (SC-001) and prose (SC-003)
benches/lsp.rs          # + completion operation
editors/nvim/lsp/ledger_lsp.lua   # + on_attach enabling vim.lsp.completion
editors/nvim/test/e2e.lua         # + accept a completion item
editors/vscode/src/test/e2e.ts    # + accept a completion item
docs/Editor-Setup.md, README.md   # completion; Neovim snippet's on_attach
.specify/memory/constitution.md   # IV lists completion (1.5.0)
CLAUDE.md                         # layout line for workspace.rs
```

**Structure Decision**: The handler lives in `src/workspace.rs` beside
definition, references and hover. It uses the same index, resolution and
`describe` text, so items and hover cannot drift (FR-004). That's the layout
CLAUDE.md describes, and a separate module would have one caller.

## Complexity Tracking

No violations.
