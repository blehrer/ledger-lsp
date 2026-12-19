# Editor Setup

Download `ledger-lsp` for your platform from the
[latest release](https://github.com/blehrer/ledger-lsp/releases/latest), or `cargo install --git https://github.com/blehrer/ledger-lsp`.

## Neovim (0.11+)

With lazy.nvim:

```lua
{ 'blehrer/ledger-lsp', config = function(plugin)
    vim.opt.rtp:append(plugin.dir .. '/editors/nvim')
  end }
```

Or add `editors/nvim` to `runtimepath` any other way. The plugin calls
`vim.lsp.enable('ledger_lsp')` for markdown buffers. Set
`vim.g.ledger_lsp_cmd` if the binary is not on `PATH`, and
`vim.g.ledger_lsp_autostart = false` to enable it yourself.

Default keys work: `K` hovers, `Ctrl-]` jumps to a definition, `grr` lists
references, `]d` moves between diagnostics.

**Test:** `mise run test:nvim` (headless), or `mise run test:nvim --container`,
which runs the same test inside the VHS image and records the GIF in [the docs index](README.md). The container needs an x86_64 Linux host, since it runs the host's server build; elsewhere, use the headless test.

## VS Code

Install the `.vsix` for your platform from the release. It bundles the
server. To use another binary, set `ledger.serverPath`.

**Test:** `mise run test:vscode` launches VS Code on `tests/fixtures` with a
fresh profile and checks diagnostics, definition, hover and references.
