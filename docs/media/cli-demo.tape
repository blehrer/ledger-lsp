# Records the ledger-lsp command line: def, refs (a range and a TypeScript
# comment too), a story defined by its id, complete and check. Needs ledger-lsp on PATH.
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
Type "app=$(mktemp -d); cp -r tests/fixtures/specs $app; cd $app; mkdir src specs/004-export" Enter
Type "echo '// 001:FR-002: remember where the album was dropped' > src/reorder.ts" Enter
Type "echo 'This plan covers FR-001 to FR-003.' >> specs/001-photo-albums/plan.md" Enter
Type "echo '### US1 (P1) - Export an album' > specs/004-export/spec.md" Enter
Type "echo '- [ ] T001 [US1] Write the exporter' > specs/004-export/tasks.md; clear" Enter
Sleep 500ms
Show

# Where a requirement is defined.
Sleep 500ms
Type "ledger-lsp def 001:FR-002" Enter
Sleep 2.5s

# Every place that cites it, a range over it and TypeScript comments included.
Type "ledger-lsp refs 001:FR-002" Enter
Sleep 4s

# A story whose heading starts with its id.
Type "ledger-lsp refs 004:US1" Enter
Sleep 3s

# What a partly typed reference completes to.
Type "ledger-lsp complete 001:FR-0" Enter
Sleep 3s

# Every broken reference; exits 1, so it can gate CI. The counts it
# prints on stderr are left out.
Type "clear" Enter
Type "ledger-lsp check 2>/dev/null" Enter
Sleep 4.5s
