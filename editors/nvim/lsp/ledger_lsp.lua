-- Neovim 0.11+ LSP config for ledger-lsp. Override with vim.lsp.config('ledger_lsp', {...}).
return {
  cmd = { vim.g.ledger_lsp_cmd or 'ledger-lsp' },
  filetypes = { 'markdown' },
  -- The workspace root holds specs/; .specify marks a SpecKit project. specs
  -- itself is a marker so a checkout without .git or .specify still finds
  -- its features (without a root the server only sees the open file).
  root_markers = { '.specify', 'specs', '.git' },
  workspace_required = false,
  -- Reference completion with Neovim's built-in client. The list opens on
  -- the server's trigger characters (":", "-" and digits). If you use a
  -- completion plugin instead, override on_attach.
  on_attach = function(client, bufnr)
    vim.lsp.completion.enable(true, client.id, bufnr, { autotrigger = true })
  end,
}
