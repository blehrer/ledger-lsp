# Benchmark Method

`mise run bench` (`benches/lsp.rs`) measures each LSP operation end to end:
a fresh `ledger-lsp` process, JSON-RPC over stdio, on each repository of the
[Corpus Eval](Corpus-Eval.md).

- **definition, hover, references**: request → response, on 200 reference
  positions sampled with a fixed seed from references that resolve.
- **diagnostics**: `didChange` that adds an undefined id → the
  `publishDiagnostics` for that file. Up to 50 files per run, then reverted.
- **initial index**: `initialize` → the "indexed" log message.
- 5 runs per repository, each with a new server. The table reports the
  median across runs of each run's p50 and p95, and the range of the p95.

## What would make a number lie, and how it is ruled out

- **Work that never happened.** Every response is checked against the
  library's own resolution: a definition must return as many locations as
  there are definitions, a hover must have text, references must include the
  definition, and the diagnostics must name the id that was added. Failures
  are counted in the `errors` column and are not dropped from the timings.
- **Debug builds.** Benchmarks build with the release profile.
- **Noise.** Five runs; the p95 range shows the spread. A difference inside
  that range is no difference.

## What limits each operation

Measured during development on a 4 vCPU Xeon 2.3 GHz container, 5 runs × 200 samples:

- **definition and hover** take 0.13–0.16 ms at p50 on every repository,
  from 7 files to 761. Their cost does not grow with the index, so the
  limiter is the stdio JSON-RPC round trip, not the lookup (inferred from that
  scaling; not profiled).
- **references** grows with the number of references in the `specs/` root
  (0.20 ms on traderX, 0.48 ms on OpenELIS and speckit-companion): it resolves
  every reference in the root, a linear scan.
- **diagnostics** grows with the root as well (1.05 ms → 3.4 ms p50): after
  each edit the server recomputes diagnostics for every file in the root and
  republishes the ones that changed.

All are far under the targets in SC-002 (p95 under 10 ms for queries, under
50 ms for a diagnostics refresh). An index of references by target, or
diagnostics limited to files that cite the edited feature, are the next
steps if a larger workspace needs them.

## Where the numbers are published

- **Each `main` build:** the `benchmarks` job appends a section to its job
  summary and uploads `bench-results/` as an artifact.
- **Each release:** `bench-vX.Y.Z.md` and `bench-vX.Y.Z.json` are attached to
  the GitHub release, and the same section is appended to its notes.

`scripts/bench-report.sh LABEL` prints that section from `bench-results/`.
