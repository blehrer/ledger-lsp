if vim.g.loaded_ledger_lsp or vim.fn.has('nvim-0.11') == 0 then
  return
end
vim.g.loaded_ledger_lsp = true
if vim.g.ledger_lsp_autostart ~= false then
  vim.lsp.enable('ledger_lsp')
end
