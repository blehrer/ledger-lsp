# Implementation Plan: ledger-lsp for Agents

**Branch**: `claude/spec-004-agent-queries-179775429413649` | **Date**: 2026-12-20 | **Spec**: [spec.md](./spec.md)

## Summary

Agents get the server's lookups as subcommands of the one binary:
`def`, `refs`, `hover`, `complete` and `ids`. Each indexes the repository
like `check` does, puts the reference in an unsaved document of the right
feature, and asks the same `Workspace` methods the server asks, so answers
match the editor's by construction (research R2). An edit check runs as a
Claude Code `PostToolUse` hook: `ledger-lsp hook` reads the edited path and
hands the strict check's diagnostics for that feature back to the agent as
added context (R6). Story 3, the benchmark, is planned in outline (R8) and
tasked after the thin slice. See [research.md](./research.md) for the
decisions and [contracts/cli.md](./contracts/cli.md) for the commands.

## Technical Context

**Language/Version**: Rust stable (edition 2024)

**Primary Dependencies**: the existing crate (`Workspace`, `server::scan`, `check::report`) and `serde_json`; nothing new

**Storage**: N/A: the index is built in memory on each run (R3)

**Testing**:
- `tests/cli.rs`: runs the binary on `tests/fixtures` and compares each query with the server's answer over stdio (`tests/common/client.rs`), and drives `hook` with hook events on stdin.
- `tests/corpus.rs`: query parity on sampled corpus references (SC-001).
- `benches/lsp.rs`: query p50 and p95 as separate processes (SC-002).

**Target Platform**: Linux, macOS, Windows, as in 001

**Project Type**: CLI language server; this adds one-shot query subcommands and a harness hook

**Performance Goals**: SC-002: p95 under 300 ms per query on the largest corpus repository, process start and indexing included

**Constraints**:
- Answers equal the server's (FR-002); no second resolver.
- The hook never blocks an edit and is silent on a clean feature (FR-009).
- No grammar change: queries take 001's `reference` and 002's `reference-prefix` as they are.

**Scale/Scope**: Largest corpus repository about 760 Markdown files; indexing it takes about 110 ms (R3)

## Constitution Check

| Principle | How this plan meets it |
| --- | --- |
| I. Grammar is the contract | No recognition change. A query's argument must be a whole 001 `reference` or a 002 `reference-prefix`, parsed by the existing code, so `contracts/grammar` and its markers stay as they are. |
| II. Prove it on real specs | The corpus parity test checks every query against the server on sampled references in all five repositories (SC-001). 001's snapshot is unchanged. |
| III. Test behavior | Tests run the binary as an agent does, and compare with the server over stdio. No unit tests of internal helpers. |
| IV. Measured latency | Queries are not LSP operations, so the principle's list does not change; `bench` still reports their p50 and p95 per repository, with the machine and corpus revision, beside the LSP operations. |
| V. Simplicity | Subcommands of the existing binary, no cache, no daemon, no new crate. The hook is a subcommand, not a script with a `jq` dependency. |
| Task Conventions | Stories 1 and 2 add no task. Story 3 adds `eval:agents`, `test:agents` and the target word `agents` to `mise-tasks/lint/tasks`, with the reason in that commit. |
| Secrets and CI Permissions | Stories 1 and 2 change no workflow or secret. Story 3 adds the secret `ANTHROPIC_API_KEY` and a workflow started only by hand (R8); constitution 1.7.0 allows it. |

**Gate**: passes.

**Re-check after Phase 1**: The contract adds commands and a hook but no
syntax, setting or dependency, and every scenario has a test in
[quickstart.md](./quickstart.md). The gate still passes.

## Project Structure

### Documentation (this feature)

```text
specs/004-agent-queries/
├── spec.md
├── plan.md                 # this file
├── research.md             # R1–R8
├── data-model.md           # Query, Answer, hook shapes
├── quickstart.md           # validation scenarios
├── contracts/
│   └── cli.md              # subcommands, output, exit status, the hook
├── checklists/
│   └── requirements.md
└── tasks.md                # /speckit-tasks
```

### Source Code (repository root)

```text
src/
├── main.rs                 # dispatch: def, refs, hover, complete, ids, hook
├── query.rs                # new: root and feature lookup, the unsaved document, answers, output
├── check.rs                # report() reused by the hook
└── workspace.rs            # ids listing for a feature, if not already reachable
tests/
├── cli.rs                  # new: queries against the server, the hook
└── corpus.rs               # query parity (SC-001)
benches/lsp.rs              # query p50/p95 (SC-002)
.claude/settings.json       # the PostToolUse hook (R6)
docs/Agent-Setup.md         # new: queries and the hook for other repositories (FR-010)
```

**Structure Decision**: One new module, `src/query.rs`, holds the
subcommands; `main.rs` only dispatches. Story 3's files (`bench/agents/`,
`mise-tasks/eval/agents`, ripgrep in `mise.toml`) come with its tasks.

## Complexity Tracking

No violations.
