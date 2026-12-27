# Records the code action "What could a change here affect?" (spec 006) in
# Neovim: pick it on a requirement, and paste the prompt it copied.
# Run from the repository root: vhs docs/media/prompt-demo.tape
Output docs/media/prompt-demo.gif

Require nvim
Set Shell "bash"
Set FontSize 18
Set Width 1400
Set Height 900
Set Padding 16
Set TypingSpeed 50ms
Set Theme "Catppuccin Mocha"

Env NVIM_APPNAME "nvim.speckit-ls"

# In a copy, so that the workspace is that small project.
Hide
Type "repo=$PWD; app=$(mktemp -d); cp -r tests/related/. $app; cd $app; clear" Enter
Type "nvim -u $repo/editors/nvim/test/init.lua specs/001-billing/spec.md" Enter
Sleep 2.5s
Type "/FR-001" Enter
Sleep 500ms
Show
Sleep 2s

# gra lists the actions at the cursor; 1 picks the only one.
Type "gra"
Sleep 2.5s
Type "1" Enter
Sleep 2s

# The prompt, pasted into an empty buffer as into an assistant.
Type ":enew | set wrap" Enter
Type "P"
Sleep 6s
Ctrl+d
Sleep 5s
Hide
Type ":qa!" Enter
