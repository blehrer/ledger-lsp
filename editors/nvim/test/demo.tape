# Records ledger-lsp in Neovim: diagnostics, hover, definition, references
# (from specs and TypeScript), and lookup of an id by name.
# Run from the repository root: vhs editors/nvim/test/demo.tape
Output docs/media/nvim-demo.gif

Require nvim
Set Shell "bash"
Set FontSize 20
Set Width 1280
Set Height 760
Set Padding 16
Set TypingSpeed 60ms
Set Theme "Catppuccin Mocha"

Env NVIM_APPNAME "nvim.ledger-lsp"

# In a copy of the fixture specs, so the workspace is that small project: inside
# this repository, Neovim takes the repository itself as the root.
Hide
Type "repo=$PWD; app=$(mktemp -d); cp -r tests/fixtures/specs $app; cd $app" Enter
Type "nvim -u $repo/editors/nvim/test/init.lua specs/001-photo-albums/tasks.md" Enter
Sleep 2.5s
Show

# Diagnostics: undefined, undefined-parent (story and namespace), ambiguous.
Sleep 2s
Type ":lua vim.diagnostic.setqflist()" Enter
Sleep 2.5s
Type ":cclose" Enter

# Hover on a task's parent story.
Type "/US1" Enter
Sleep 500ms
Type "K"
Sleep 2.5s
Escape

# References of T002: its task line, and the TypeScript comment that cites it.
# Enter opens the comment; Ctrl-o goes back.
Type "/T002" Enter
Sleep 500ms
Type "grr"
Sleep 3s
Enter
Sleep 2.5s
Ctrl+o
Type ":cclose" Enter

# Jump to the definition of FR-002 (Ctrl-] uses the LSP tagfunc), then list
# its references.
Type "/FR-002" Enter
Sleep 500ms
Ctrl+]
Sleep 2s
Type "grr"
Sleep 3s
Type ":cclose" Enter

# Find an id by name in every feature.
Type ":lua vim.lsp.buf.workspace_symbol('FR-003')" Enter
Sleep 3.5s
Hide
Type ":qa!" Enter
