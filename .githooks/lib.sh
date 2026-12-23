# Shared by the hooks. With mise, tasks and tools come from it; without it
# (some containers) the task files run directly, and a missing tool is named
# and left to CI, whose `check` job always runs the lints.
export MISE_TASK_RUN_AUTO_INSTALL=false # never start a long install mid-commit
export LEDGER_LSP=$PWD/target/release/ledger-lsp

# touches FILES REGEX: does any of the files match?
touches() { grep -qE "$2" <<<"$1"; }

has_mise() { command -v mise >/dev/null; }

have() {
  command -v "$1" >/dev/null || { has_mise && mise which "$1" >/dev/null 2>&1; } ||
    { echo "githooks: $1 is not installed, so its check is left to CI (mise install adds it)" >&2; return 1; }
}

# tool NAME ARGS...: a pinned tool, whether or not mise is active in this shell.
# Not `mise exec`, which would first install every other missing tool.
tool() {
  local bin
  bin=$(command -v "$1" || mise which "$1")
  shift
  "$bin" "$@"
}

# run TASK: a mise task by name.
run() {
  echo "githooks: $1" >&2
  if has_mise; then mise run "$1"; else bash "mise-tasks/${1/://}"; fi ||
    { echo "githooks: $1 failed" >&2; exit 1; }
}
