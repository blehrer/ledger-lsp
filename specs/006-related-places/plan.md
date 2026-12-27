# Implementation Plan: Related Places

**Branch**: `claude/plan-006-179831608524224` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

`ledger-lsp related` lists items that may depend on an entity or a feature
without citing it, best first, each with its reason. The score is plain word
matching plus shared file names, tuned on the first trial's 34 known lines
(research R2 to R4). The same command writes the prompt for the person's own
agent, and an editor action copies it. Nothing is stored, and nothing calls an
LLM. See [research.md](./research.md) for the decisions and
[contracts/related.md](./contracts/related.md) for the interface.

## Technical Context

**Language/Version**: Rust stable (edition 2024)

**Primary Dependencies**: the existing crate. Nothing new.

**Storage**: N/A: each request reads the documents again and keeps nothing (R5)

**Testing**:
- `tests/cli.rs`: the list, the prompt and expired items, on fixtures.
- `tests/lsp.rs`: the action, and that hover, definition and references are unchanged.
- `tests/corpus.rs`: known lines found (SC-001, SC-002), and no listed place cites the entity (SC-003).
- `editors/nvim/test`, `editors/vscode`: pick the action and read the clipboard.
- `benches/lsp.rs`: p50 and p95 of the command and of offering the action.

**Target Platform**: Linux, macOS, Windows, as in 001

**Project Type**: CLI language server; this adds one subcommand, one LSP request and one LSP command

**Performance Goals**: SC-004: p95 under 300 ms for the command on the largest corpus repository. The prototype adds about 25 ms to indexing, which takes 130 to 185 ms (R5). A whole feature as the start is only estimated, so it is measured first thing.

**Constraints**:
- Citations come from feature 005's walk, so the list and the walk cannot disagree (FR-005).
- No text leaves the process except to the caller (FR-010).
- One `specs/` root at a time. References do not cross repositories (001:FR-003), and this adds nothing that does. The other repositories named in the research are test data, each searched alone.
- No grammar change.

**Scale/Scope**: the largest corpus repository has about 24,000 lines long enough to compare

## Constitution Check

| Principle | How this plan meets it |
| --- | --- |
| I. Grammar is the contract | No recognition change: no production, marker or snapshot moves. |
| II. Prove it on real specs | Known lines from four repositories are kept as a gold file. The second set is written before the feature is tried on it (R8). |
| III. Test behavior | Tests go through the binary, over stdio and through both editors. The score has no unit test of its own: the gold file is its test. |
| IV. Measured latency | The benchmark gains the command and the action. The first implementation pull request adds the code action to the principle's list of operations. |
| V. Simplicity | One module, no index change, no cache, no new crate, no setting for a weight. |
| Languages | Rust, Lua and TypeScript where each is already used for this. No new language. |
| Task Conventions | No new task. |
| Secrets and CI | Nothing changes. |

**Gate**: passes.

**Re-check after Phase 1**: the contract adds one command and one action, and
each requirement has a check in [quickstart.md](./quickstart.md). The gate
still passes.

## Project Structure

### Documentation (this feature)

```text
specs/006-related-places/
├── spec.md
├── plan.md                 # this file
├── research.md             # R1–R9
├── data-model.md           # Place, Reason, Prompt, Expired item
├── quickstart.md           # validation scenarios
├── contracts/
│   └── related.md          # the command, the prompt, the action
├── checklists/
│   └── requirements.md
└── tasks.md                # /speckit-tasks, after review
```

### Source Code (repository root)

```text
src/
├── related.rs              # new: the score, expired items
├── prompt.rs               # new: the prompt
├── query.rs                # the related subcommand's answer
├── server.rs               # code action, and the command behind it
└── main.rs                 # dispatch
tests/
├── cli.rs, lsp.rs          # behavior
├── corpus.rs               # known lines, no citing place
├── corpus/related-gold.txt # new: known lines of both sets
└── related/                # new: a small specs/ root made for this
benches/lsp.rs              # related rows
editors/nvim/lsp/ledger_lsp.lua, editors/vscode/src/extension.ts   # copy the prompt
docs/Agent-Setup.md, docs/Editor-Setup.md, docs/LSP-Capabilities.md
```

**Structure Decision**: one new module. It reads the walk of `src/walk.rs`
and is read by feature 007.

## Delivery

Three pull requests, each useful alone:

1. Story 1: the list from the command. This is the MVP, and its first step is
   the second set of known lines. If SC-002 fails, work stops there and the
   person decides what to do.
2. Story 2: the prompt, from the command and in both editors.
3. Story 3: expired items, only if SC-005 holds.

## Complexity Tracking

No violations.
