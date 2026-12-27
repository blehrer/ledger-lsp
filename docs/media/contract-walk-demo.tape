# Records the citation walk through a contract (spec 008) in Neovim and as a
# command: a requirement, the contract that cites it, and what names that file.
# Needs ledger-lsp on PATH.
# Run from the repository root: vhs docs/media/contract-walk-demo.tape
Output docs/media/contract-walk-demo.gif

Require nvim
Require ledger-lsp
Set Shell "bash"
Set FontSize 20
Set Width 1280
Set Height 620
Set Padding 16
Set TypingSpeed 50ms
Set Theme "Catppuccin Mocha"

Env NVIM_APPNAME "nvim.ledger-lsp"

# In a copy, so that the workspace is that small project.
Hide
Type "repo=$PWD; app=$(mktemp -d); cp -r tests/contract-walk/. $app; cd $app; clear" Enter
Type "nvim -u $repo/editors/nvim/test/init.lua specs/001-orders/spec.md" Enter
Sleep 2.5s
Type "/FR-001\*" Enter
Sleep 500ms
Show
Sleep 1.5s

# What cites the requirement: only the contract, once for both places.
Type ":lua vim.lsp.buf.incoming_calls()" Enter
Sleep 3.5s
Enter
Sleep 2s

# From its title, what names the contract: a task, another feature and code.
Type "gg"
Sleep 1s
Type ":lua vim.lsp.buf.incoming_calls()" Enter
Sleep 4.5s
Hide
Type ":qa!" Enter
Type "clear" Enter
Sleep 500ms
Show

# Both steps at once, without an editor.
Type "ledger-lsp walk 001:FR-001 --steps 2" Enter
Sleep 5s
