-- Minimal config: only this plugin, binary from LEDGER_LSP or target/release.
local repo = vim.fn.fnamemodify(debug.getinfo(1, 'S').source:sub(2), ':p:h:h:h:h')
vim.opt.runtimepath:prepend(repo .. '/editors/nvim')
vim.opt.swapfile = false
vim.g.ledger_lsp_cmd = os.getenv('LEDGER_LSP') or (repo .. '/target/release/ledger-lsp')
vim.cmd('filetype plugin on')
vim.cmd.runtime('plugin/ledger_lsp.lua')
vim.diagnostic.config({ virtual_text = true, severity_sort = true })
vim.opt.number = true
vim.opt.signcolumn = 'yes'
vim.opt.laststatus = 2
vim.o.winborder = 'rounded'
