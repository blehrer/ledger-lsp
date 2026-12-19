#!/usr/bin/env bash
# Prints a Markdown section for bench-results/bench.md: label, date, commit,
# machine and corpus revisions, then the p50/p95 table. CI appends it to the
# job summary (main) and to the release notes (each release).
#
#   scripts/bench-report.sh LABEL
set -euo pipefail
cd "$(dirname "$0")/.."
label=${1:?label, e.g. v0.2.0 or main-abc1234}
table=bench-results/bench.md
[[ -s "$table" ]] || { echo "no $table; run mise run bench" >&2; exit 1; }
sha=$(git rev-parse --short HEAD)
date=$(date -u +%Y-%m-%d)
cpu=$(grep -m1 'model name' /proc/cpuinfo 2>/dev/null | cut -d: -f2 | xargs || true)
machine="$(nproc 2>/dev/null || echo ?) × ${cpu:-$(uname -m)}, $(uname -s)"
corpus=$(awk '!/^#/ && NF {printf "%s@%s ", $1, substr($3,1,7)}' tests/corpus/repos.txt)
cat <<MD
## Benchmarks: $label

$date · commit \`$sha\` · $machine

Corpus: $corpus

$(cat "$table")

How these are measured: [Benchmark Method](https://github.com/${GITHUB_REPOSITORY:-blehrer/ledger-lsp}/blob/$sha/docs/Benchmark-Method.md).
MD
