# Implementation Plan: Citable Contracts

**Branch**: `claude/plan-008-1798380257` | **Date**: 2026-12-27 | **Spec**: [spec.md](./spec.md)

## Summary

Paths such as `contracts/openapi.yaml` become references to the file they
name. The parser keeps them in a list of their own, so nothing about ids
changes (research R1). The first scan also notes which files are contracts,
without reading more of them (R3). Definition, references, hover, the
commands and the citation walk then answer for them. See
[research.md](./research.md) for the decisions and
[the contract](./contracts/contract-paths.md) for forms and answers.

## Technical Context

**Language/Version**: Rust stable (edition 2024)

**Primary Dependencies**: the existing crate. Nothing new.

**Storage**: in memory, as today: the paths of contracts, and the contract paths of each indexed file

**Testing**:
- `tests/lsp.rs`, `tests/cli.rs`: each scenario, on a new small fixture, `tests/contracts/`.
- `tests/corpus.rs`: a gold file of paths and their contracts, and references equal to the walk.
- `editors/nvim/test`, `editors/vscode`: definition on a path.
- `benches/lsp.rs`: references on a contract.

**Target Platform**: Linux, macOS, Windows, as in 001

**Project Type**: CLI language server

**Performance Goals**: SC-006: editor requests under 10 ms at p95 and commands under 300 ms on the largest corpus repository. Three-step walks there are already close to 300 ms, so the first pull request measures what the scan gains in time.

**Constraints**:
- Ids, ranges, completion and symbol search do not change.
- No other repository is read, except the one a linked `specs/` leads to, as today.
- Text of YAML and JSON is not indexed until feature 003 adds those types.

**Scale/Scope**: 149 contracts and 225 paths to them in the Markdown of five repositories

## Constitution Check

| Principle | How this plan meets it |
| --- | --- |
| I. Grammar is the contract | `contract-ref` and its parts enter `references.bnf` in the same commit as the parser, each with its marker. |
| II. Prove it on real specs | A gold file from a separate script, read by a person, and snapshots. Folders at the top of a repository are in no corpus repository, so only fixtures prove them; the research says so. |
| III. Test behavior | Tests go through the binary, over stdio, and through both editors. |
| IV. Measured latency | A benchmark row for references on a contract, and the index time before and after. |
| V. Simplicity | One list, one set, no new index, setting or crate. |
| Languages | Rust, Lua and TypeScript where each is already used for this. The separate script is thrown away; only its output is kept. |
| Task Conventions | No new task. |
| Secrets and CI | Nothing changes. |

**Gate**: passes.

**Re-check after Phase 1**: the design adds one kind of reference and one kind
of item, and each requirement has a check in [quickstart.md](./quickstart.md).
The gate still passes.

## Project Structure

### Documentation (this feature)

```text
specs/008-citable-contracts/
├── spec.md
├── plan.md                 # this file
├── research.md             # R1–R10
├── data-model.md           # Contract, Contract path, the walk's new item
├── quickstart.md           # validation scenarios
├── contracts/
│   └── contract-paths.md   # grammar, places, answers, commands
├── checklists/
│   └── requirements.md
└── tasks.md                # /speckit-tasks, after review
```

### Source Code (repository root)

```text
src/
├── syntax.rs               # contract-ref
├── code.rs                 # comment or string
├── workspace.rs            # contracts, resolving a path, answers
├── server.rs               # scan and watchers
├── walk.rs                 # the Contract item
└── query.rs                # a path as the argument
tests/
├── contracts/              # new fixture
├── corpus/contracts-gold.txt   # new
├── lsp.rs, cli.rs, corpus.rs
benches/lsp.rs
editors/vscode/src/extension.ts # watcher
docs/Reference-Syntax.md, docs/Agent-Setup.md, docs/Editor-Setup.md
```

**Structure Decision**: no new module. Resolving a path belongs with
resolving an id, in `src/workspace.rs`.

## Delivery

Three pull requests, each useful alone:

1. Stories 1 and 2, in editors and commands. Its first step measures the scan.
2. Story 3: contracts in the walk.
3. Story 4: the note on a missing contract. It is the weakest part: six of the
   nine notes it would give on real specs are right, which only just meets
   SC-004 (R8). The maintainer decides after reading those nine.

## Complexity Tracking

No violations.
