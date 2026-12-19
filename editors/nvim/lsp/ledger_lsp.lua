-- Neovim 0.11+ LSP config for ledger-lsp. Override with vim.lsp.config('ledger_lsp', {...}).
return {
  cmd = { vim.g.ledger_lsp_cmd or 'ledger-lsp' },
  filetypes = { 'markdown' },
  -- The workspace root holds specs/; .specify marks a SpecKit project.
  root_markers = { '.specify', '.git' },
  workspace_required = false,
}
