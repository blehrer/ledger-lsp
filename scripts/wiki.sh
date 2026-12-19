#!/usr/bin/env bash
# Assembles the GitHub wiki from wiki/, docs/media/ and bench-results/.
#
#   scripts/wiki.sh build DIR             copy pages and media into DIR
#   scripts/wiki.sh bench DIR LABEL       write DIR/Benchmarks.md from bench-results/
#                                         and prepend LABEL's numbers to Benchmarks-History.md
#
# DIR is normally a clone of <repo>.wiki.git. Both commands are idempotent:
# rerunning with the same inputs leaves DIR unchanged.
set -euo pipefail
cd "$(dirname "$0")/.."
cmd=${1:?build or bench}
dir=${2:?wiki dir}
mkdir -p "$dir/media"

case "$cmd" in
build)
  cp wiki/*.md "$dir/"
  if compgen -G "docs/media/*" >/dev/null; then cp docs/media/* "$dir/media/"; fi
  ;;
bench)
  label=${3:?label, e.g. v0.2.0 or a commit}
  table=bench-results/bench.md
  [[ -s "$table" ]] || { echo "no $table; run mise run bench" >&2; exit 1; }
  sha=$(git rev-parse --short HEAD)
  date=$(date -u +%Y-%m-%d)
  cpu=$(grep -m1 'model name' /proc/cpuinfo 2>/dev/null | cut -d: -f2 | xargs || uname -m)
  machine="$(nproc 2>/dev/null || echo ?) × ${cpu:-unknown}, $(uname -s)"
  corpus=$(awk '!/^#/ && NF {printf "%s@%s ", $1, substr($3,1,7)}' tests/corpus/repos.txt)
  section=$(cat <<MD
## $label

$date · commit \`$sha\` · $machine

Corpus: $corpus

$(cat "$table")
MD
)
  {
    echo "# Benchmarks"
    echo
    echo "Latest numbers. Older releases are in [[Benchmarks History|Benchmarks-History]]; how they are measured is in [[Benchmark Method|Benchmark-Method]]."
    echo
    echo "$section"
  } >"$dir/Benchmarks.md"
  hist="$dir/Benchmarks-History.md"
  [[ -f "$hist" ]] || printf '# Benchmarks History\n\nNewest first. One section per release or main-branch run.\n' >"$hist"
  if ! grep -qF "## $label" "$hist"; then
    { sed -n '1,3p' "$hist"; echo; echo "$section"; echo; sed -n '4,$p' "$hist"; } >"$hist.tmp"
    mv "$hist.tmp" "$hist"
  fi
  cp bench-results/bench.json "$dir/media/bench-$label.json" 2>/dev/null || true
  ;;
*)
  echo "unknown command $cmd" >&2
  exit 2
  ;;
esac
