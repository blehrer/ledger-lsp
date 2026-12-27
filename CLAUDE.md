# speckit-ls

A Rust (tower-lsp-server) language server for SpecKit entity references.

## How work is done here

- **SpecKit** drives features. Specs live in `specs/`; the constitution is
  `.specify/memory/constitution.md`; skills are `/speckit-*`. The grammar in
  `specs/001-ledger-lsp/contracts/grammar/` is the contract for the parser.
- **pstack** is the agent harness (enabled in `.claude/settings.json`). Work
  in `poteto-mode`; the project playbook `.agents/playbooks/speckit-feature.md`
  adds the SpecKit steps to pstack's Feature and Bug fix playbooks.
- **mise** holds tools (`mise.toml`) and tasks (`mise-tasks/`): `mise tasks`
  lists them, CI runs the same ones. Task naming is in the constitution
  (Task Conventions).
- **Git hooks** (`.githooks/`) check commits and pushes. If
  `git config core.hooksPath` prints nothing, run
  `git config core.hooksPath .githooks` before the first commit. Never skip
  them with `--no-verify`; give a push up to 10 minutes, for a first build.
- Verify with the project skill `.claude/skills/verify/` before calling work done.

## Layout

- `src/syntax.rs`: the grammar, one `// grammar: <rule>` marker per production.
- `src/workspace.rs`: features, resolution, definition/references/hover/diagnostics/completion.
- `src/walk.rs`: the citation walk (spec 005), tested on `tests/walk`.
- `src/related.rs`: related places (spec 006), tested on `tests/related`. `src/prompt.rs`: the prompt built from them.
- `src/server.rs`: tower-lsp-server wiring. `src/check.rs`: `speckit-ls check`.
- `tests/lsp.rs`: stdio e2e. `tests/corpus.rs`: corpus eval. `benches/lsp.rs`: p50/p95.
- `bench/agents/`: the agent benchmark (spec 004 story 3): frozen tasks, arms, runner. `tests/agents/`: its e2e test.
- `editors/nvim`, `editors/vscode`: clients and their e2e tests.
- `docs/`: user docs and the demo GIF. Benchmarks go to CI job summaries and release notes.

## Conventions

- Conventional Commits; release-please derives SemVer from them. A breaking
  change to the reference syntax is `feat!:`.
- A change in recognition updates the grammar, the parser marker, a test, and
  the corpus snapshot in one commit.
