# Benchmark Method

`mise run bench` (`benches/lsp.rs`) measures each LSP operation end to end:
a fresh `speckit-ls` process, JSON-RPC over stdio, on each repository of the
[Corpus Eval](Corpus-Eval.md).

- **definition, hover, references**: request → response, on 200 reference
  positions sampled with a fixed seed from references that resolve.
- **diagnostics**: `didChange` that adds an undefined id → the
  `publishDiagnostics` for that file. Up to 50 files per run, then reverted.
- **completion**: request → response, one character before the end of each
  sampled reference, as if its last character were still to be typed. A
  sample is taken only where [spec 002's contract](../specs/002-reference-completion/contracts/completion.md)
  says the server answers: not on a bare entity name, a "User Story 1"
  phrase, or an id after `/` or inside a range like `T001-T004`.
- **symbol**: a `workspace/symbol` request → response, for the text of each
  sampled reference a query can ask about (as for `query def` below).
- **code action, copy prompt**: offering "What could a change here affect?" on
  the definition of what each sampled reference names, and building the prompt
  that picking it copies.
- **initial index**: `initialize` → the "indexed" log message.
- **query def, query refs**: the [agent queries](Agent-Setup.md) of spec 004
  as separate processes, `speckit-ls def REF --in FEATURE` from the
  repository root to exit, on the first 30 sampled references a query can
  ask about (not a task's story marker, not a bare id at the top of
  `specs/`). Process start and indexing are included; a run that does not
  exit 0 counts as an error.
- **query related, query related feature**: `speckit-ls related` in the same
  way, for the same references and for the features they are in. Finding
  nothing is no error.
- **hook**: the [edit hook](Agent-Setup.md#the-edit-hook-claude-code) as a
  separate process, from writing the event on stdin to exit, for edits to the
  files of the first 30 sampled references. Process start and indexing are
  included; a run that does not exit 0, or does not report exactly as many
  diagnostics as the library finds for that feature or file, counts as an
  error.
- 5 runs per repository, each with a new server. The table reports the
  median across runs of each run's p50 and p95, and the range of the p95.

## What would make a number lie, and how it is ruled out

- **Work that never happened.** Every response is checked against the
  library's own resolution: a definition must return as many locations as
  there are definitions, a hover must have text, references must include the
  definition, the diagnostics must name the id that was added, and a
  completion or a symbol search must offer at least one item. Failures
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

- **completion** grows with the number of features whose ids match the
  typed prefix: a short prefix like `T0` matched 1,935 items on
  speckit-companion. Answers stop at 200 items (spec 002, FR-012), which
  holds it to 3.6 ms at p95 there (2.6 ms p50), against 0.2 ms on traderX.
  Before the cap it was 11.2 ms at p95, mostly JSON: 590 KB per answer.

- **query def and query refs** cost what indexing costs, since each
  process indexes the repository and answers once: 6 ms on spring-react-demo,
  30 ms on traderX, 56 ms on skills-viewer, 105 ms on speckit-companion and
  113 ms on OpenELIS at p50, all under 120 ms at p95 (2 runs × 30 samples).
  The lookup itself is the same sub-millisecond call the server makes. Spec
  004's SC-002 budget is 300 ms at p95.

- **hook** costs the same as a query, since it too indexes once. In a run
  that timed both (4 vCPU container, 2 runs × 30 samples) its p95 was 265 ms
  on OpenELIS and 255 ms on speckit-companion, against 266 and 254 ms for
  `query def`; that container was about twice as slow as the one behind the
  query figures above. Spec 004's SC-008 budget is 300 ms at p95.

The LSP operations are far under the targets in spec 001's SC-002 (p95 under 10 ms for queries, completion included, under
50 ms for a diagnostics refresh). An index of references by target, or
diagnostics limited to files that cite the edited feature, are the next
steps if a larger workspace needs them.

## Where the numbers are published

- **Each `main` build:** the `benchmarks` job appends a section to its job
  summary and uploads `bench-results/` as an artifact.
- **Each release:** `bench-vX.Y.Z.md` and `bench-vX.Y.Z.json` are attached to
  the GitHub release, and the same section is appended to its notes.

`scripts/bench-report.sh LABEL` prints that section from `bench-results/`.
