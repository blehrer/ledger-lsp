#!/bin/bash
# Setup for Claude Code cloud sessions (environment "Speckit LSP"). The
# environment's setup script only runs this file, so changes here reach new
# sessions on the branch that has them. Runs as root in a fresh container.
#
# Installs the tools pinned in mise.toml, VS Code and xvfb for test:vscode,
# and warms the server build, the extension build and the corpus. A failed
# step prints a warning instead of stopping the session from starting.
#
# Network: needs mise-versions.jdx.dev and tuf-repo-cdn.sigstore.dev (for
# mise) on top of the package managers; test:nvim --container also needs
# pkg-containers.githubusercontent.com. Starts no background services: start
# dockerd by hand for the container test.
set -uo pipefail
cd "$(dirname "$0")/.."
step() { "$@" || echo "setup: '$*' failed (exit $?)"; }

# The repository's git hooks (.githooks). Global, so they are on in every clone
# this container makes, even when the tool installs below fail.
step git config --global core.hooksPath .githooks

# VS Code and xvfb for `mise run test:vscode`
if [ ! -f /etc/apt/sources.list.d/vscode.list ]; then
  curl -fsSL https://packages.microsoft.com/keys/microsoft.asc | gpg --dearmor > /usr/share/keyrings/microsoft.gpg
  echo "deb [arch=amd64 signed-by=/usr/share/keyrings/microsoft.gpg] https://packages.microsoft.com/repos/code stable main" > /etc/apt/sources.list.d/vscode.list
fi
step apt-get update -qq
step apt-get install -y -qq code xvfb

# Pinned tools: rust, node, neovim, uv, specify, cargo-mutants
step mise trust --yes .
step mise install --yes

# Warm caches so the first check/test run is fast
step mise run build:server
step mise run build:vscode
step mise run fetch:corpus
