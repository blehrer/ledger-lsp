#!/usr/bin/env bash
# Headless e2e assertions, then the VHS recording. Run from the repo root.
set -euo pipefail
nvim --headless -u editors/nvim/test/init.lua -l editors/nvim/test/e2e.lua
if [[ "${SPECKIT_LS_RECORD:-1}" == 1 ]] && command -v vhs >/dev/null; then
  mkdir -p docs/media
  vhs editors/nvim/test/demo.tape
fi
