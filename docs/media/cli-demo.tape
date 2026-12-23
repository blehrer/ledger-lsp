# Records the ledger-lsp command line: def, refs (a TypeScript comment too),
# complete and check. Needs ledger-lsp on PATH.
# Run from the repository root: vhs docs/media/cli-demo.tape
Output docs/media/cli-demo.gif

Require ledger-lsp
Set Shell "bash"
Set FontSize 18
Set Width 1280
Set Height 520
Set Padding 16
Set TypingSpeed 60ms
Set Theme "Catppuccin Mocha"

Hide
Type "app=$(mktemp -d); cp -r tests/fixtures/specs $app; cd $app; clear" Enter
Sleep 500ms
Show

# Where a requirement is defined.
Sleep 500ms
Type "ledger-lsp def 001:FR-002" Enter
Sleep 2.5s

# Every place that cites a task, TypeScript comments included.
Type "ledger-lsp refs 001:T002" Enter
Sleep 3s

# What a partly typed reference completes to.
Type "ledger-lsp complete 001:FR-0" Enter
Sleep 3s

# Every broken reference; exits 1, so it can gate CI. The counts it
# prints on stderr are left out.
Type "clear" Enter
Type "ledger-lsp check 2>/dev/null" Enter
Sleep 4.5s
