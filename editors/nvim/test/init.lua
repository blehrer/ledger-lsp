-- Minimal config: only this plugin, binary from SPECKIT_LS or target/release.
local repo = vim.fn.fnamemodify(debug.getinfo(1, 'S').source:sub(2), ':p:h:h:h:h')
-- Installed as a user would (Editor-Setup, option 2): on runtimepath only.
-- Neovim's own startup then sources plugin/ and finds lsp/; nothing here
-- loads them by hand, so the test fails if that path breaks.
vim.opt.runtimepath:prepend(repo .. '/editors/nvim')
vim.opt.swapfile = false
vim.g.speckit_ls_cmd = os.getenv('SPECKIT_LS') or (repo .. '/target/release/speckit-ls')
vim.cmd('filetype plugin on')
vim.diagnostic.config({ virtual_text = true, severity_sort = true })
vim.opt.number = true
vim.opt.signcolumn = 'yes'
vim.opt.laststatus = 2
vim.o.winborder = 'rounded'
