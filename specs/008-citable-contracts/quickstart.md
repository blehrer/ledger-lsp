# Quickstart: Validate Citable Contracts

Forms, places and answers are in [the contract](./contracts/contract-paths.md).

## Prerequisites

`mise install`, then `mise run fetch:corpus` for the corpus checks.

## 1. Who relies on a contract, and following a path (stories 1 and 2)

```bash
cargo test --test lsp contract
cargo test --test cli contract
mise run test:nvim
mise run test:vscode
```

Expected: one test for each scenario of both stories, and for the edge cases
of a folder, a wildcard, a web address, a bare file name, a package's own
`contracts/` folder, a string outside every feature, and a linked `specs/`.
Definition, references and hover on ids answer as before.

By hand, in this repository, where features cite each other's contracts:

```bash
ledger-lsp refs specs/004-agent-queries/contracts/cli.md
ledger-lsp def contracts/walk.md --in 005
```

## 2. The walk (story 3)

```bash
cargo test --test lsp walk
cargo test --test cli walk
```

Expected: from a requirement that only a contract cites, the second step
reaches the task that names the contract. The contract is listed once, however
often it cites the requirement.

## 3. A contract that is gone (story 4)

Rename a contract while a plan that names it is open. Expected: a note on that
path and nowhere else, gone again when the name is put back.
`ledger-lsp check --strict` still passes, and the edit hook stays silent.

## 4. Real specs

```bash
mise run test:corpus
mise run bench
```

Expected:

- Every line of `tests/corpus/contracts-gold.txt` resolves to the contract it
  names (SC-001). A person has read at least 50 of them (SC-002).
- The snapshots change only by `missing-contract` lines (SC-003).
- For each contract, references and the first step of the walk hold the same
  citations (SC-005).
- The rows for references on a contract are within 001's budget, and the
  commands within 004's (SC-006).
