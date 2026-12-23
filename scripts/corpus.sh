#!/usr/bin/env bash
# Fetches the pinned SpecKit corpus into .corpus/<name>, whole: specs
# and the code that cites them. Idempotent: an existing whole checkout at the
# pinned revision is left alone. One from before spec 003 held only specs/ and
# is fetched again.
set -euo pipefail
cd "$(dirname "$0")/.."
dest=.corpus
mkdir -p "$dest"
while read -r name url rev; do
  [[ -z "$name" || "$name" == \#* ]] && continue
  dir="$dest/$name"
  if [[ -d "$dir/.git" && "$(git -C "$dir" rev-parse HEAD 2>/dev/null)" == "$rev" &&
    "$(git -C "$dir" config core.sparseCheckout)" != true ]]; then
    echo "ok   $name $rev"
    continue
  fi
  rm -rf "$dir"
  git init -q "$dir"
  git -C "$dir" remote add origin "$url"
  git -C "$dir" fetch -q --depth 1 --filter=blob:none origin "$rev"
  git -C "$dir" checkout -q FETCH_HEAD
  echo "got  $name $rev"
done < tests/corpus/repos.txt
