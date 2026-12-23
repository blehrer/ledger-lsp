# Quickstart: ledger-lsp for Agents

Validation scenarios for stories 1 and 2. Commands run from the repository
root after `cargo build --release`; `L=target/release/ledger-lsp`.

## Story 1: queries

1. Definition across features: `$L def 001:FR-003` prints one line,
   `specs/001-ledger-lsp/spec.md:...: **FR-003** ...`, exit 0.
2. A bare id in a feature: `$L def FR-001 --in 004` prints this spec's
   first requirement; `cd specs/004-agent-queries && ../../$L def FR-001`
   prints the same.
3. References: `$L refs 001:FR-003` lists the same locations as the
   server's references on that reference in an editor.
4. Ids: `$L ids 004` lists this feature's requirements, criteria, stories
   and entities in id order.
5. Completion: `$L complete 001:FR-01` lists the items Neovim offers after
   typing `001:FR-01`, in the same order.
6. JSON: each command with `--json` parses with `jq .status`.
7. Failure: a requirement 001 does not define (`FR-` and `999` after
   `001:`) prints one line saying it is not defined and exits 1; a reference to
   an ambiguous id exits 3; outside a repository, exit 2.

Automated: `tests/cli.rs` (each query against the server's answer over
stdio, on `tests/fixtures`), and the corpus parity test in
`tests/corpus.rs` (SC-001). Latency: `mise run bench` reports query p50 and
p95 per repository (SC-002), and the hook's (SC-008).

## Story 2: the edit hook

1. `echo '{"tool_input":{"file_path":"'$PWD'/specs/004-agent-queries/spec.md"}}' | $L hook`
   prints nothing on a clean feature.
2. Cite a requirement 001 does not define in that spec and run the same command: it prints
   the hook JSON with an `undefined` diagnostic for that line. Revert.
3. A path outside `specs/` prints nothing.
4. In Claude Code in this repository, edit a spec to cite a missing id: the
   next message shows the diagnostic (SC-003). Rename the binary and edit
   again: the edit stands, Claude sees nothing, and the harness reports the
   hook's failure.

Automated: `tests/cli.rs` covers 1 to 3 through the binary.

## Story 3: the benchmark

1. `mise run test:agents` (needs Docker) runs two tasks under every
   arm against a fake model API and checks the measures, the isolation, the
   blind sheet and the report. It bills nothing.
2. Start the "agent benchmark" workflow with tasks `T01`: the job summary
   shows one row per arm, and the `grading` artifact has one answer per arm and names none.
3. Fill in `grades.csv` and run `mise run eval:agents report --out DIR`, where
   DIR holds both artifacts as `grading/` and `results/`: each arm shows its share of
   correct answers (SC-007).
