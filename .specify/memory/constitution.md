# Ledger LSP Constitution

## Core Principles

### I. The Grammar Is the Contract
Every entity the server recognizes is defined by a production in
`specs/001-ledger-lsp/contracts/grammar/`. The parser names the production it
implements next to the code, and a test fails when a production has no
implementation or an implementation names no production. A behavior change to
recognition starts as a grammar change.

### II. Prove It on Real Specs
Unit fixtures are necessary but not sufficient. Every change to parsing or
resolution runs against pinned clones of real SpecKit repositories
(`mise run corpus:fetch`, `mise run test:corpus`). A regression on the corpus
blocks the change the same way a failing unit test does.

### III. Test Behavior, Not Implementation
Tests drive the server the way an editor does: JSON-RPC over stdio, real
documents, real positions. Neovim and VS Code each have an end-to-end test.
Internal helpers are tested only where the LSP surface cannot reach them.

### IV. Measured Latency
Each LSP operation (definition, references, hover, diagnostics) has a p50 and
p95 measured end to end over stdio on the corpus. Numbers come from
`mise run bench`, are recorded in `BENCHMARKS.md` with the machine and corpus
revision, and are explained before they are reported.

### V. Simplicity
Smallest change that meets the spec. No speculative configuration, no
abstraction with one caller. Fenced mermaid blocks are ignored rather than
parsed until a spec asks for them.

## Delivery Constraints

- Rust stable, `tower-lsp`, single static binary `ledger-lsp`.
- Tasks and tool versions live in `mise.toml`; CI runs the same `mise` tasks a
  developer runs.
- Versions follow SemVer and are cut by release-please from Conventional
  Commits. A breaking change to the reference syntax is a major bump.

## Development Workflow

- SpecKit drives features: `/speckit-specify` → `/speckit-plan` →
  `/speckit-tasks` → `/speckit-implement`. Specs live in `specs/`.
- Agents work through pstack (`poteto-mode`); its verification and
  review gates apply on top of this constitution.
- `mise run check` (fmt, clippy, tests, grammar coverage) passes before every
  commit.

## Governance

This constitution supersedes other practice docs. Amendments update the
version below and note the reason in the commit message. Reviews check
compliance with the principles above.

**Version**: 1.0.0 | **Ratified**: 2026-12-19 | **Last Amended**: 2026-12-19
