if vim.g.loaded_speckit_ls or vim.fn.has('nvim-0.11') == 0 then
  return
end
vim.g.loaded_speckit_ls = true
if vim.g.speckit_ls_autostart ~= false then
  vim.lsp.enable('speckit_ls')
end
