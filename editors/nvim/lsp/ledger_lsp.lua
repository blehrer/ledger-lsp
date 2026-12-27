-- Neovim 0.11+ LSP config for ledger-lsp. Override with vim.lsp.config('ledger_lsp', {...}).
return {
  cmd = { vim.g.ledger_lsp_cmd or 'ledger-lsp' },
  filetypes = { 'markdown' },
  -- The workspace root holds specs/; .specify marks a SpecKit project. specs
  -- itself is a marker so a checkout without .git or .specify still finds
  -- its features (without a root the server only sees the open file).
  root_markers = { '.specify', 'specs', '.git' },
  workspace_required = false,
  -- Specs can live in a repository of their own, behind a link named specs.
  -- Neovim names such a spec by its real path, which leads away from the
  -- code. So when the working directory, or one above it, has the link that
  -- leads to the file, that directory is the root.
  root_dir = function(bufnr, on_dir)
    local file, dir = vim.api.nvim_buf_get_name(bufnr), vim.fn.getcwd()
    while true do
      local link = vim.fs.joinpath(dir, 'specs')
      if vim.uv.fs_readlink(link) then
        local real = vim.uv.fs_realpath(link)
        if real and vim.startswith(file, real .. '/') then return on_dir(dir) end
      end
      local parent = vim.fs.dirname(dir)
      if parent == dir then break end
      dir = parent
    end
    on_dir(vim.fs.root(bufnr, vim.lsp.config.ledger_lsp.root_markers))
  end,
  -- Reference completion with Neovim's built-in client. The list opens on
  -- the server's trigger characters (":", "-" and digits). If you use a
  -- completion plugin instead, override on_attach.
  on_attach = function(client, bufnr)
    vim.lsp.completion.enable(true, client.id, bufnr, { autotrigger = true })
  end,
}
