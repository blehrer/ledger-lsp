# Records ledger-lsp in Neovim: diagnostics, hover, definition, references.
# Run from the repository root: vhs editors/nvim/test/demo.tape
Output docs/media/nvim-demo.gif

Require nvim
Set Shell "bash"
Set FontSize 15
Set Width 1280
Set Height 760
Set Padding 16
Set TypingSpeed 60ms
Set Theme "Catppuccin Mocha"

Hide
Type "nvim -u editors/nvim/test/init.lua tests/fixtures/specs/001-photo-albums/tasks.md" Enter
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

# Jump to the definition of FR-001 (Ctrl-] uses the LSP tagfunc).
Type "/FR-001" Enter
Sleep 500ms
Ctrl+]
Sleep 2.5s

# References of FR-002 from its definition.
Type "/FR-002" Enter
Sleep 500ms
Type "grr"
Sleep 3s
Type ":qa!" Enter
