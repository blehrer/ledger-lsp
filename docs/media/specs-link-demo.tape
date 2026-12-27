# Records specs in a repository of their own: the link to them, check, and
# from a requirement to the code that cites it. Needs speckit-ls on PATH.
# Run from the repository root: vhs docs/media/specs-link-demo.tape
Output docs/media/specs-link-demo.gif

Require nvim
Require speckit-ls
Set Shell "bash"
Set FontSize 20
Set Width 1280
Set Height 620
Set Padding 16
Set TypingSpeed 50ms
Set Theme "Catppuccin Mocha"

Env NVIM_APPNAME "nvim.speckit-ls"

# Two repositories side by side: app has the code, plans has the specs.
Hide
Type "repo=$PWD; top=$(mktemp -d); mkdir -p $top/app/src $top/plans; cp -r tests/walk/specs $top/plans; cd $top/app" Enter
Type "git init -q . ; git init -q ../plans; PS1='app $ '" Enter
Type "echo '// 001:FR-001 and 001:FR-009: totals are stored in cents' > src/total.ts; clear" Enter
Sleep 500ms
Show

Sleep 500ms
Type "ln -s ../plans/specs specs" Enter
Sleep 1s
Type "ls . ../plans" Enter
Sleep 2.5s

# The code's own mistake, found in the other repository's specs.
Type "speckit-ls check ." Enter
Sleep 3.5s

Type "nvim -u $repo/editors/nvim/test/init.lua specs/001-billing/spec.md" Enter
Sleep 2.5s
Type "/FR-001\*" Enter
Sleep 1s

# What cites the requirement, the code in app included.
Type "grr"
Sleep 3s
Type "/total.ts" Enter
Sleep 1s
Enter
Sleep 3s
Hide
Type ":qa!" Enter
