# ledger-lsp

A language server for [Spec Kit](https://github.com/github/spec-kit) entity
references. It reads `specs/<feature>/` the way `/speckit.*` commands write it,
and gives every editor definitions, references, hover, diagnostics and completion for ids
like `FR-001`, `SC-002`, `US1`, `T012`, `CHK003` and key entities, locally or
namespaced under a feature: `002:FR-003`.

![ledger-lsp in Neovim](media/nvim-demo.gif)

The recording is made inside the same container that runs the Neovim
integration test ([Editor Setup](Editor-Setup.md)): every CI run uploads a fresh
one as the `nvim-demo` artifact, and `mise run test:nvim --container` (on an x86_64 Linux host) refreshes
this copy.

![ledger-lsp on the command line](media/cli-demo.gif)

CI doesn't re-record the command line demo: do it after a change to what the
commands print ([Recording Demos](Recording-Demos.md)).

| Page | What it covers |
| --- | --- |
| [Reference Syntax](Reference-Syntax.md) | What counts as a definition and a reference |
| [Diagnostics](Diagnostics.md) | `undefined`, `undefined-parent`, `ambiguous` |
| [Editor Setup](Editor-Setup.md) | Neovim and VS Code |
| [Agent Setup](Agent-Setup.md) | Query commands for coding agents, and the Claude Code edit hook |
| [LSP Capabilities](LSP-Capabilities.md) | What the protocol offers, what ledger-lsp declares, candidates for later specs |
| [Benchmark Method](Benchmark-Method.md) | How the p50/p95 numbers are measured, and where CI publishes them |
| [Corpus Eval](Corpus-Eval.md) | The real Spec Kit repositories every change is checked against |
| [Test Strategy](Test-Strategy.md) | Test layers, mutation testing, and how evals are judged |
| [Recording Demos](Recording-Demos.md) | How the GIFs are recorded, also in a cloud session, and shown in a pull request |

The grammar is the contract: [`specs/001-ledger-lsp/contracts/grammar`](../specs/001-ledger-lsp/contracts/grammar/README.md).
