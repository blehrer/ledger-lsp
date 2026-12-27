# Quickstart: Validate Related Places

Shapes and names are in [contracts/related.md](./contracts/related.md).

## Prerequisites

`mise install`, then `mise run fetch:corpus` for the corpus checks.

## 1. The list (story 1)

```bash
cargo test --test cli related
speckit-ls related 001:FR-009
speckit-ls related 001 --limit 5
```

Expected, on `tests/related`: one test for each of the story's six scenarios
and for the edge cases of a file that many tasks name, an item of common words
only, and an ambiguous id. The first line of every answer says these are suggestions.

## 2. The prompt (story 2)

```bash
cargo test --test cli prompt
cargo test --test lsp prompt
mise run test:nvim
mise run test:vscode
```

Expected: the command and the action give the same text. The action appears on
each kind of definition and on a spec's title, and not for a client that did
not opt in. In both editors, picking it fills the clipboard. Text that holds a
fence or an instruction stays inside the quoted block. Hover, definition and
references answer as before.

By hand, once: give the prompt to an agent in the same repository, and see
that it answers each question without first searching for the item.

## 3. Expired items (story 3)

```bash
cargo test --test cli expired
speckit-ls related --expired
```

Expected: the story's three scenarios. On the corpus, a person marks each
listed item as out of date or not; at least half must be (SC-005).

## 4. Real specs

```bash
mise run test:corpus
mise run bench
```

Expected: at least 19 of the first set's lines in the first 20 places and 29
in the first 50 (SC-001), at least half of the second set's in the first 20
(SC-002), no listed place that cites its item (SC-003), and p95 under 300 ms
for an entity and for a feature (SC-004).

## 5. Nothing leaves the machine

`Cargo.toml` gains no dependency, and the command runs with the network off:

```bash
unshare -rn speckit-ls related 001:FR-009 --prompt
```
