# Records `ledger-lsp related --expired` (spec 006, story 3) on speckit-companion,
# one of the pinned corpus repositories (`mise run fetch:corpus`).
# Run from the repository root: vhs docs/media/expired-demo.tape
Output docs/media/expired-demo.gif

Require ledger-lsp
Set Shell "bash"
Set FontSize 18
Set Width 1400
Set Height 620
Set Padding 16
Set TypingSpeed 45ms
Set Theme "Catppuccin Mocha"

# Each item on three short lines: the full ones are longer than this window.
Hide
Type `show() { awk -F'\t' 'NF<4 { print; next } { sub(/specs\//, "", $4); printf "\n%.76s\n   names %s\n   later: %.100s\n", $1, $2, $4 }'; }; cd .corpus/speckit-companion; clear` Enter
Show

Type "ledger-lsp related --expired | show" Enter
Sleep 9s
