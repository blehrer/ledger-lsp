# Quickstart: Ledger LSP

```sh
mise install              # rust, node, neovim
mise run build            # target/release/ledger-lsp
mise run test             # unit + stdio e2e
mise run corpus:fetch     # pinned SpecKit repositories into .corpus/
mise run test:corpus
mise run bench            # p50/p95 per operation
mise run test:nvim        # headless Neovim e2e
mise run vscode:test      # VS Code e2e (needs a display or xvfb)
```

Open `tests/fixtures/specs/001-photo-albums/tasks.md` in either editor and jump
from `FR-001` to its definition.
