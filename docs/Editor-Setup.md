# Editor Setup

Download `ledger-lsp` for your platform from the
[latest release](https://github.com/blehrer/ledger-lsp/releases/latest), or `cargo install --git https://github.com/blehrer/ledger-lsp`.

## Neovim (0.11+)

ledger-lsp uses Neovim's built-in LSP client (`vim.lsp.config` and
`vim.lsp.enable`); no plugin manager or nvim-lspconfig is needed. Pick one:

**1. Config only, no clone.** In `init.lua`:

```lua
vim.lsp.config('ledger_lsp', {
  cmd = { 'ledger-lsp' },
  filetypes = { 'markdown' },
  root_markers = { '.specify', 'specs', '.git' },
  -- Completion as you type; leave this out if a completion plugin does it.
  on_attach = function(client, bufnr)
    vim.lsp.completion.enable(true, client.id, bufnr, { autotrigger = true })
  end,
})
vim.lsp.enable('ledger_lsp')
```

Or copy [`editors/nvim/lsp/ledger_lsp.lua`](../editors/nvim/lsp/ledger_lsp.lua)
into `~/.config/${NVIM_APPNAME:-nvim}/lsp/` and keep only the `vim.lsp.enable('ledger_lsp')`
line: Neovim reads configs from `lsp/` on `runtimepath`.

If a completion plugin (nvim-cmp, blink.cmp) already asks language servers
for items, leave out `on_attach` so the menu does not open twice. With
options 2 and 3, which use the bundled config, override it:
`vim.lsp.config('ledger_lsp', { on_attach = function() end })`.

**2. Clone the repo onto `runtimepath`.** In `init.lua`:

```lua
vim.opt.rtp:append('/path/to/ledger-lsp/editors/nvim')
```

At startup Neovim sources `plugin/ledger_lsp.lua`, which calls
`vim.lsp.enable('ledger_lsp')`, and finds the config in `lsp/`. This is the
setup the e2e test uses. Set `vim.g.ledger_lsp_cmd` if the binary is not on
`PATH`, and `vim.g.ledger_lsp_autostart = false` to call `vim.lsp.enable`
yourself.

**3. A plugin manager.** The runtime files are in `editors/nvim`, not at the
repo root, so add that folder to `runtimepath` and call `vim.lsp.enable`
yourself: a manager may source `plugin/` before your config adds the folder.
With lazy.nvim:

```lua
{ 'blehrer/ledger-lsp', config = function(plugin)
    vim.opt.rtp:append(plugin.dir .. '/editors/nvim')
    vim.lsp.enable('ledger_lsp')
  end }
```

Default keys work: `K` hovers, `Ctrl-]` jumps to a definition, `grr` lists
references, `]d` moves between diagnostics. Completion opens as you type an
id after `:`, `-` or a digit; `Ctrl-x Ctrl-o` asks for it anywhere.
`:lua vim.lsp.buf.workspace_symbol('FR-003')` lists that id's definitions in
every feature.

**Test:** `mise run test:nvim` (headless), or `mise run test:nvim --container`,
which runs the same test inside the VHS image and records the GIF in [the docs index](README.md). The container needs an x86_64 Linux host, since it runs the host's server build; elsewhere, use the headless test.

## VS Code

Install the `.vsix` for your platform from the release. It bundles the
server. To use another binary, set `ledger.serverPath`. "Go to Symbol in
Workspace" (`Ctrl+T`, `Cmd+T` on a Mac) finds a definition by its id.

**Test:** `mise run test:vscode` launches VS Code on `tests/fixtures` with a
fresh profile and checks diagnostics, definition, hover, references,
accepting a completion and finding a symbol.
