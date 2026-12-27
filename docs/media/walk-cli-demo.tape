# Records `ledger-lsp walk` (spec 005) on this repository's own specs.
# Run from the repository root: vhs docs/media/walk-cli-demo.tape
Output docs/media/walk-cli-demo.gif

Require ledger-lsp
Set Shell "bash"
Set FontSize 18
Set Width 1400
Set Height 760
Set Padding 16
Set TypingSpeed 45ms
Set Theme "Catppuccin Mocha"

# Two tidy columns: the full lines are longer than this window.
Hide
Type `show() { cut -f1-3 | awk -F'\t' 'NF<2 { print; next } { printf "%s  %-92.92s %s\n", $1, $2, $3 }'; }; clear` Enter
Show

# What cites a requirement, and what cites that.
Type "ledger-lsp walk 002:FR-004 --steps 2 | show" Enter
Sleep 6s

# What in the other features leans on feature 004.
Type "ledger-lsp walk 004 | show" Enter
Sleep 7s

# And what feature 006 leans on.
Type "ledger-lsp walk 006 --cites | show" Enter
Sleep 7s
