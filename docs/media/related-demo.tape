# Records `speckit-ls related` (spec 006) on this repository's own specs.
# Run from the repository root: vhs docs/media/related-demo.tape
Output docs/media/related-demo.gif

Require speckit-ls
Set Shell "bash"
Set FontSize 18
Set Width 1400
Set Height 620
Set Padding 16
Set TypingSpeed 45ms
Set Theme "Catppuccin Mocha"

# Two tidy columns: the full lines are longer than this window.
Hide
Type `show() { awk -F'\t' 'NF<3 { print; next } { r=$2; if (r ~ /^relates/) r=r "; " $3; printf "%-68.68s  %-52.52s\n", $1, r }'; }; clear` Enter
Show

# What may depend on a requirement and does not cite it.
Type "speckit-ls related 003:FR-002 --limit 8 | show" Enter
Sleep 7s

# What in the other features may depend on feature 004, and on which item.
Type "speckit-ls related 004 --limit 8 | show" Enter
Sleep 8s
