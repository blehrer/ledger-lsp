# Quickstart: Validate the Citation Walk

Shapes and names are in [contracts/walk.md](./contracts/walk.md).

## Prerequisites

`mise install`, then `mise run fetch:corpus` for the corpus checks.

## 1. The server (stories 1, 2 and 3)

```bash
cargo test --test lsp walk
```

Expected, over stdio on `tests/fixtures`:

- One test per row of the spec's table of starts (SC-006).
- Two steps from a requirement reach a task in another feature, with no id typed.
- A citation under a plain heading and one in a code file are listed and end the walk.
- The cursor on plain text of a task starts at the task.
- From a feature's title and from a namespace, only other features' items are listed.

## 2. The command (story 4)

```bash
cargo test --test cli walk
ledger-lsp walk 001:FR-005 --steps 2
ledger-lsp walk 001 --json
```

Expected: the same items as the server's, step by step; a circle in the
fixtures ends; `--limit 1` says how many were left out.

## 3. Real specs

```bash
mise run test:corpus
```

Expected: for every entity, one step's citations equal find-references
without self-citations (SC-001), and both directions agree for every pair
(SC-002). The diagnostics snapshots do not change.

`tests/corpus/walk-gold.txt` holds at least 50 citations with the item a
person says contains each (SC-004). The test fails under 98%.

## 4. Editors

```bash
mise run test:nvim
mise run test:vscode
```

Expected: each walks two steps from a requirement and one from a feature. In
Neovim: `:lua vim.lsp.buf.incoming_calls()`, open an entry, `^`, and again.

## 5. Claude Code

In a session with the ledger-lsp plugin, ask for `incomingCalls` on a
requirement. Expected: names that identify each item alone, and a second call
on a listed line that goes one step further. Note which items it uses when a
start has several (research R2).

## 6. Latency

```bash
mise run bench
```

Expected: p95 of each `walk` row under 10 ms on the largest repository
(SC-003), and the `errors` column 0.
