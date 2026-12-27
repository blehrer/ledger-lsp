# Records the citation walk (spec 005) in Neovim: what cites a requirement,
# and what cites that, in two steps and without typing an id.
# Run from the repository root: vhs docs/media/walk-demo.tape
Output docs/media/walk-demo.gif

Require nvim
Set Shell "bash"
Set FontSize 20
Set Width 1280
Set Height 720
Set Padding 16
Set TypingSpeed 50ms
Set Theme "Catppuccin Mocha"

Env NVIM_APPNAME "nvim.ledger-lsp"

# In a copy, so that the workspace is that small project.
Hide
Type "repo=$PWD; app=$(mktemp -d); cp -r tests/walk/. $app; cd $app; clear" Enter
Type "nvim -u $repo/editors/nvim/test/init.lua specs/001-billing/spec.md" Enter
Sleep 2.5s
Type "/FR-001\*" Enter
Sleep 500ms
Show
Sleep 2s

# What cites FR-001: tasks, a story, a heading, a checklist, another
# feature's requirement and a code file, each by name.
Type ":lua vim.lsp.buf.incoming_calls()" Enter
Sleep 4.5s

# Open the invoice requirement. The cursor is on its citation; ^ moves off
# it, to the requirement that holds it.
Type "/002:FR" Enter
Sleep 1s
Enter
Sleep 2s
Type "^"
Sleep 1s

# What cites that one, in turn.
Type ":lua vim.lsp.buf.incoming_calls()" Enter
Sleep 3s
Enter
Sleep 3s
Hide
Type ":qa!" Enter
