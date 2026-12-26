# Implementation Plan: Citation Walk

**Branch**: `claude/blast-radius-specs-179827126430244` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

From any entity or a whole feature, a person walks what cites it, or what it
cites, through the editor's call hierarchy. Agents get the same walk from
`ledger-lsp walk`. The server groups find-references' own answer by the item
that contains each citation, so the two cannot disagree (research R4). The
outline that says which item that is gets computed when asked, because a step
is fast enough without storing anything (R3). See
[research.md](./research.md) for the decisions and
[contracts/walk.md](./contracts/walk.md) for the interface.

## Technical Context

**Language/Version**: Rust stable (edition 2024)

**Primary Dependencies**: the existing crate; `ls-types` already has the call hierarchy types. Nothing new.

**Storage**: N/A: nothing is stored, in memory or on disk (R3)

**Testing**:
- `tests/lsp.rs`: every kind of start, both directions, over stdio.
- `tests/cli.rs`: the command against the server's answers.
- `tests/corpus.rs`: equality with find-references, symmetry, and the gold sample.
- `editors/nvim/test`, `editors/vscode`: two steps from a requirement, one from a feature.
- `benches/lsp.rs`: p50 and p95 of a step and of the command.

**Target Platform**: Linux, macOS, Windows, as in 001

**Project Type**: CLI language server; this adds three LSP requests and one subcommand

**Performance Goals**: SC-003: p95 of one step under 10 ms on the largest corpus repository. The prototype took 1.1 ms for an entity (R3); a feature's step is measured first thing, since the prototype's plain version was too slow (R6).

**Constraints**:
- One resolver and one set of citations: find-references' (FR-002).
- LSP ranges belong to the caller's file and are never empty (R2, R6).
- No grammar change.

**Scale/Scope**: the largest corpus repository has 887 indexed files and 4,668 definitions; one entity has at most 132 citing items in the corpus

## Constitution Check

| Principle | How this plan meets it |
| --- | --- |
| I. Grammar is the contract | No recognition change: no production, marker or snapshot moves. How far a definition's text reaches is not recognition, and is fixed in research R3 and the contract. |
| II. Prove it on real specs | The corpus test checks every entity in five repositories against find-references, both directions against each other, and a gold sample read by a person. |
| III. Test behavior | Tests go over stdio, through the binary and through both editors. The outline has no unit test of its own unless a case cannot be reached from there. |
| IV. Measured latency | The benchmark gains the walk's operations. The principle lists each LSP operation by name, so the first implementation pull request adds the call hierarchy there. |
| V. Simplicity | No index change, no cache, no new crate, no setting. Two flags beside `--cites`, both asked for by the spec (FR-009, FR-010). |
| Languages | Rust, Lua and TypeScript where each is already used for this. No new language. |
| Task Conventions | No new task. |
| Secrets and CI | Nothing changes. |

**Gate**: passes.

**Re-check after Phase 1**: the contract adds one capability and one command,
and each requirement has a check in [quickstart.md](./quickstart.md). The gate
still passes.

## Project Structure

### Documentation (this feature)

```text
specs/005-citation-walk/
├── spec.md
├── plan.md                 # this file
├── research.md             # R1–R9
├── data-model.md           # Outline, Item, Citation, Walk
├── quickstart.md           # validation scenarios
├── contracts/
│   └── walk.md             # call hierarchy answers, names, the command
├── checklists/
│   └── requirements.md
└── tasks.md                # /speckit-tasks
```

### Source Code (repository root)

```text
src/
├── syntax.rs               # outline(): headings and definition extents
├── walk.rs                 # new: items, one step in each direction, the walk
├── workspace.rs            # find-references by entity, not only by position
├── server.rs               # the capability and three handlers; scan for several keys
├── query.rs                # the walk subcommand's answer
└── main.rs                 # dispatch
tests/
├── lsp.rs, cli.rs          # behavior
├── corpus.rs               # equality, symmetry, gold sample
└── corpus/walk-gold.txt    # new
benches/lsp.rs              # walk rows
editors/nvim/test, editors/vscode/src   # e2e
docs/LSP-Capabilities.md, docs/Editor-Setup.md, docs/Agent-Setup.md
```

**Structure Decision**: one new module, `src/walk.rs`, because
`workspace.rs` is already 1,800 lines and features 006 and 007 will call the
walk.

## Delivery

Two pull requests, each useful alone:

1. Stories 1 and 2, in the editor. This is the MVP.
2. Stories 3 and 4: the whole feature and the command.

## Complexity Tracking

No violations.
