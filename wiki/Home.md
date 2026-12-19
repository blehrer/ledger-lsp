# ledger-lsp

A language server for [Spec Kit](https://github.com/github/spec-kit) entity
references. It reads `specs/<feature>/` the way `/speckit.*` commands write it,
and gives every editor definitions, references, hover and diagnostics for ids
like `FR-001`, `SC-002`, `US1`, `T012`, `CHK003` and key entities, locally or
namespaced under a feature: `002:FR-003`.

![ledger-lsp in Neovim](media/nvim-demo.gif)

The recording is made by CI on every change to `main`, inside the same container
that runs the Neovim integration test ([[Editor Setup|Editor-Setup]]).

| Page | What it covers |
| --- | --- |
| [[Reference Syntax|Reference-Syntax]] | What counts as a definition and a reference |
| [[Diagnostics]] | `undefined`, `undefined-parent`, `ambiguous` |
| [[Editor Setup|Editor-Setup]] | Neovim and VS Code |
| [[Benchmarks]] | Latest p50/p95 per LSP operation, published by CI |
| [[Benchmarks History|Benchmarks-History]] | One section per release |
| [[Benchmark Method|Benchmark-Method]] | How the numbers are measured and what limits them |
| [[Corpus Eval|Corpus-Eval]] | The real Spec Kit repositories every change is checked against |
| [[Test Strategy|Test-Strategy]] | Test layers, mutation testing, and how evals are judged |

The grammar is the contract: [`specs/001-ledger-lsp/contracts/grammar`](../blob/main/specs/001-ledger-lsp/contracts/grammar/README.md).
