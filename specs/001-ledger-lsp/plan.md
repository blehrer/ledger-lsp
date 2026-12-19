# Implementation Plan: Ledger LSP

**Branch**: `001-ledger-lsp` | **Date**: 2026-12-19 | **Spec**: [spec.md](./spec.md)

## Summary

A Rust language server, `ledger-lsp`, that indexes every `specs/` root in a
workspace, parses SpecKit documents with the island grammars in
[contracts/grammar](./contracts/grammar/README.md), and answers definition,
references and hover (FR-004, FR-005, FR-006) and publishes diagnostics
(FR-007, FR-008, FR-009). Thin Neovim and VS Code clients launch the binary
(FR-012). See [research.md](./research.md) for the decisions behind it.

## Technical Context

**Language/Version**: Rust stable (edition 2024), TypeScript for the VS Code client, Lua for Neovim

**Primary Dependencies**: tower-lsp 0.20, tokio, regex, aho-corasick, ignore

**Storage**: N/A (in-memory index)

**Testing**: cargo test (unit, grammar coverage, stdio end-to-end), corpus tests, headless Neovim, @vscode/test-electron

**Target Platform**: Linux, macOS, Windows

**Project Type**: CLI language server with two editor clients

**Performance Goals**: SC-002

**Constraints**: UTF-16 LSP positions; full text sync

**Scale/Scope**: Largest corpus repository has about 760 markdown files under `specs/`

## Constitution Check

| Principle | How this plan meets it |
| --- | --- |
| I. Grammar is the contract | Grammars in `contracts/grammar`; `grammar_rules` test links them to `src/syntax.rs` |
| II. Prove it on real specs | `mise run test:corpus` over five pinned repositories (NFR-002) |
| III. Test behavior | `tests/lsp.rs` drives the binary over stdio; editor e2e tests (SC-003) |
| IV. Measured latency | `benches/lsp.rs`; results in the `main` job summary and each release (NFR-001, FR-015) |
| V. Simplicity | One crate, no config file, full text sync, linear reference scans until a benchmark says otherwise |
| Task Conventions | Tasks in `mise-tasks/<verb>/<target>`; `lint:tasks` checks the names (FR-014) |
| Secrets and CI Permissions | `lint:secrets` (gitleaks) and `lint:ci` (actionlint, zizmor) in `check`; read-only workflows, SHA-pinned actions, a separate `publish` job writes releases |

## Project Structure

### Documentation (this feature)

```text
specs/001-ledger-lsp/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/grammar/   # BNF for every recognized template line
└── tasks.md
```

### Source Code (repository root)

```text
src/
├── main.rs          # stdio entry point
├── lib.rs
├── syntax.rs        # grammar → Parsed { defs, refs }
├── text.rs          # line index, UTF-16 positions
├── workspace.rs     # roots, features, resolution, diagnostics
└── server.rs        # tower-lsp Backend
tests/
├── fixtures/        # small specs workspace used by every e2e test
├── lsp.rs           # JSON-RPC over stdio
└── corpus.rs        # pinned real repositories (ignored unless fetched)
benches/lsp.rs       # p50/p95 per operation
editors/nvim/        # Neovim plugin + headless test
editors/vscode/      # VS Code extension + e2e test
scripts/corpus.sh    # fetch pinned corpus
mise.toml            # tools and env
mise-tasks/          # tasks: <verb>/<target> is verb:target
.github/workflows/   # ci.yml, release.yml (release-please)
```

**Structure Decision**: One crate with a library and a binary, so tests and
benchmarks share the parser while the editors talk to the binary only.
