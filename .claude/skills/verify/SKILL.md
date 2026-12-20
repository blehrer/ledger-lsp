---
name: verify
description: Drive ledger-lsp the way an editor does and prove a change works. Use after any change to src/, the grammar, editors/ or CI, before declaring it done.
---

# Verify ledger-lsp

ledger-lsp is a language server; its users touch it through an editor. Prove
behavior through the same surfaces, cheapest first. Each step prints its
evidence; quote the failing line, not the command, when one fails.

1. **Library and stdio.** `mise run check` runs rustfmt, clippy, unit tests,
   the `grammar_rules` coverage test, the stdio end-to-end tests in
   `tests/lsp.rs` (a real `ledger-lsp` process, JSON-RPC over stdio, on
   `tests/fixtures`), and `ledger-lsp check specs` on this repo's own specs.
2. **Real specs.** `mise run test:corpus` fetches the pinned corpus
   (`tests/corpus/repos.txt`) and compares every diagnostic to
   `tests/corpus/snapshots/`. A diff is a change in behavior: read it, decide
   whether each line is a fix or a regression, then `mise run accept:corpus`
   and commit the snapshot with the code.
3. **Neovim.** `mise run test:nvim` (headless, needs `nvim` 0.11+; it runs Neovim as
   `NVIM_APPNAME=nvim.ledger-lsp`, so your own config stays out), or
   `mise run test:nvim --container` (x86_64 Linux hosts) to run it in the VHS image and re-record
   `docs/media/nvim-demo.gif`. Open a few frames of the GIF to confirm what it
   shows: `ffmpeg -i docs/media/nvim-demo.gif -vf "select='not(mod(n\,60))'" -vsync vfr /tmp/f%02d.png`.
4. **VS Code.** `mise run test:vscode` launches VS Code with a fresh profile on
   `tests/fixtures`. Where VS Code cannot be downloaded, install it from
   packages.microsoft.com and set `VSCODE_EXECUTABLE=/usr/share/code/code`.
5. **Latency**, when the change touches indexing or resolution:
   `mise run bench`, then apply pstack's benchmark-checklist before reporting
   a number. The table's `errors` column must be 0.

To ask the server something by hand, `ledger-lsp check <dir>` prints every
diagnostic; for definition, hover and references, use the client in
`tests/common/client.rs` from a test.

Prove the instrument: when you add a check, break the behavior once (for
example `LEDGER_LSP=/bin/cat mise run test:nvim`) and see it fail for the
reason you expect.
