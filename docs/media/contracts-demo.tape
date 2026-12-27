# Records paths to a contract (spec 008) in Neovim and as a command: hover,
# everything that names the file however it is written, and the file itself.
# Needs ledger-lsp on PATH.
# Run from the repository root: vhs docs/media/contracts-demo.tape
Output docs/media/contracts-demo.gif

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
Type "repo=$PWD; app=$(mktemp -d); cp -r tests/contracts/. $app; cd $app; clear" Enter
Type "nvim -u $repo/editors/nvim/test/init.lua specs/002-search/plan.md" Enter
Sleep 2.5s
Show
Sleep 1.5s

# What a path means: another feature's file, or the one at the top.
Type "/orders.yaml §" Enter
Sleep 1s
Type "K"
Sleep 4s

Type "/Other: specs" Enter
Type "f/"
Sleep 1s

# Everything that means the same file: paths, links, a comment, an import.
Type "grr"
Sleep 4.5s
Type "/client.ts" Enter
Enter
Sleep 3s
Hide
Type ":qa!" Enter
Type "clear" Enter
Sleep 500ms
Show

# The same without an editor.
Type "ledger-lsp refs specs/001-storage/contracts/api.json" Enter
Sleep 5s
