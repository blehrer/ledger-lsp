# ledger-lsp

A Rust (tower-lsp) language server for SpecKit entity references.

## How work is done here

- **SpecKit** drives features. Specs live in `specs/`; the constitution is
  `.specify/memory/constitution.md`; skills are `/speckit-*`. The grammar in
  `specs/001-ledger-lsp/contracts/grammar/` is the contract for the parser.
- **pstack** is the agent harness (enabled in `.claude/settings.json`). Work
  in `poteto-mode`; the project playbook `.agents/playbooks/speckit-feature.md`
  adds the SpecKit steps to pstack's Feature and Bug fix playbooks.
- **mise** holds tools (`mise.toml`) and tasks (`mise-tasks/`): `mise tasks`
  lists them, CI runs the same ones. Naming rules are below.
- Verify with the project skill `.claude/skills/verify/` before calling work done.

## Layout

- `src/syntax.rs`: the grammar, one `// grammar: <rule>` marker per production.
- `src/workspace.rs`: features, resolution, definition/references/hover/diagnostics.
- `src/server.rs`: tower-lsp wiring. `src/check.rs`: `ledger-lsp check`.
- `tests/lsp.rs`: stdio e2e. `tests/corpus.rs`: corpus eval. `benches/lsp.rs`: p50/p95.
- `editors/nvim`, `editors/vscode`: clients and their e2e tests.
- `docs/`: user docs and the demo GIF. Benchmarks go to CI job summaries and release notes.

## Conventions

- Conventional Commits; release-please derives SemVer from them. A breaking
  change to the reference syntax is `feat!:`.
- A change in recognition updates the grammar, the parser marker, a test, and
  the corpus snapshot in one commit.

## mise task names

- A task is a file `mise-tasks/<verb>/<target>`, named `verb:target`. Verb
  first, at most two segments.
- The verbs and targets are listed in `mise-tasks/lint/tasks`, which `check`
  runs. Add a word there, and say why in the commit, before using it.
- A bare verb is either the verb's only task (`fmt`, `bench`) or a
  `_default` file that depends on every `verb:*` (`lint`, `test`).
- Variants are flags (`#USAGE flag`) or env vars, not name segments:
  `test:nvim --container`, `NVIM_VERSION`.
- `eval:*` is slow and judged by a person (pstack's evals); it is never in
  `test` or `check`.
- `check` is the fast gate before every commit: `lint` and `test:server`.
  Editors and the corpus run in CI.
- A task declares what it needs in `#MISE depends` (`build:server`,
  `fetch:corpus`), so each one works on its own.
