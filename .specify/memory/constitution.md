# speckit-ls Constitution

## Core Principles

### I. The Grammar Is the Contract
Every entity the server recognizes is defined by a production in
`specs/001-ledger-lsp/contracts/grammar/`. The parser names the production it
implements next to the code, and a test fails when a production has no
implementation or an implementation names no production. A behavior change to
recognition starts as a grammar change.

### II. Prove It on Real Specs
Unit fixtures are necessary but not sufficient. Every change to parsing or
resolution runs against pinned clones of real SpecKit repositories
(`mise run fetch:corpus`, `mise run test:corpus`). A regression on the corpus
blocks the change the same way a failing unit test does.

### III. Test Behavior, Not Implementation
Tests drive the server the way an editor does: JSON-RPC over stdio, real
documents, real positions. Neovim and VS Code each have an end-to-end test.
Internal helpers are tested only where the LSP surface cannot reach them.

### IV. Measured Latency
Each LSP operation (definition, references, hover, diagnostics, completion, call
hierarchy, code actions)
has a p50 and p95 measured end to end over stdio on the corpus. Numbers come from
`mise run bench`, are published with the machine and corpus revision (the
`main` build's job summary, each release's notes and assets), and are
explained before they are reported.

### V. Simplicity
Smallest change that meets the spec. No speculative configuration, no
abstraction with one caller. Fenced mermaid blocks are ignored rather than
parsed until a spec asks for them.

## Delivery Constraints

- Rust stable, `tower-lsp-server`, single static binary `speckit-ls`.
- Tool versions live in `mise.toml` and tasks in `mise-tasks/`; CI runs the
  same `mise` tasks a developer runs, named as in Task Conventions.
- The Spec Kit CLI (`specify`) is one of those tools, pinned to a release. To
  upgrade Spec Kit, bump it in `mise.toml`, run
  `specify integration upgrade claude`, and review the regenerated files in
  the same commit.
- Versions follow SemVer and are cut by release-please from Conventional
  Commits. A breaking change to the reference syntax is a major bump.

## Languages

Which language new code is written in is the maintainer's choice.

- Before writing a program, script or test in a language that the repository
  does not already use for that kind of work, ask the maintainer. The question
  comes with a rundown of each language in the repository and what it is used
  for, and says what each option would add.
- Extending code that exists, in its own language, needs no question.
- A program the project would have to maintain is weighed against an existing
  tool that does the job, and the pull request says why it was written.

## Documentation Conventions

- Docs name Neovim's config directory as `~/.config/${NVIM_APPNAME:-nvim}`
  (and the same for its data, state and cache directories), never a bare
  `~/.config/nvim`, so the path is right for anyone who runs Neovim under
  another app name.
- Every Neovim a test, task or check starts runs with
  `NVIM_APPNAME=nvim.speckit-ls`, so no user config, plugin or shada reaches
  the run, and the Neovim e2e test checks that Neovim's paths follow it.

## Secrets and CI Permissions

No credential (token, key, password, certificate) is ever committed, printed
to a log, or put in an artifact, and CI is built so that a compromised
dependency gets as little as possible.

- `lint:secrets` (gitleaks) scans every commit, the index and the working
  tree's changes; `check` runs it, so CI fails on a leak. Ignore patterns for
  credential files (`.env*`, `.secrets`, `.vars`, `*.pem`, `*.key`) stay in `.gitignore`.
- Two secrets are stored; any other needs an amendment here.
  - `RELEASE_PLEASE_TOKEN`: a fine-grained token for this repository only,
    with Contents and Pull requests read and write. Only release-please and
    CI's release-PR merge job read it; neither runs repository code. It exists
    because a PR or merge made with `github.token` starts no workflows.
  - `ANTHROPIC_API_KEY`: pays for the agent benchmark. Only `agents.yml` reads
    it, a workflow started by hand and never by a push or pull request, in the
    one step that runs the agents. That step hands it to a gateway container;
    the agents' containers never hold it.
- Workflows default to `contents: read`. A job that needs more declares it,
  with a comment saying why, and a job that can write runs no build code
  (cargo build scripts, npm packages): build jobs hand their output to it as
  artifacts.
- Every action is pinned to a full commit SHA, with its version in a comment.
  Checkouts set `persist-credentials: false`.
- Untrusted or computed values reach `run:` through `env:`, never as `${{ }}`
  inside the script.
- `lint:ci` (actionlint and zizmor) checks the workflows; `check` runs it.
- Local CI runs (`test:ci`, act) never receive a token: the task strips them
  from act's environment, points act's `.env`, `.secrets`, `.vars` and
  `.input` files at `/dev/null`, and refuses a user actrc that adds secrets.

## Task Conventions

Every task has a name that says what it does and to what, so `mise tasks` reads
as a map of the project and wildcards select whole classes of work.

- A task is a file `mise-tasks/<verb>/<target>`, named `verb:target`: verb
  first, at most two segments.
- The allowed verbs and targets are listed in `mise-tasks/lint/tasks`, which
  `check` runs. A new word is added there, with the reason in the commit,
  before a task uses it.
- A bare verb is either that verb's only task (`fmt`, `bench`) or a
  `_default` file that depends on every `verb:*` (`lint`, `test`).
- Variants are flags or environment variables, never extra name segments
  (`test:nvim --container`, `NVIM_VERSION`).
- `eval:*` tasks are slow and judged by a person; they are never part of
  `test` or `check`.
- `check` is the fast gate: `lint` and `test:server`. Editor and corpus tests
  run in the pre-push hook and in CI (Git Hooks).
- A task declares what it needs in `#MISE depends`, so each task runs on its
  own.

## Git Hooks

Checks run on the developer's machine first; CI is the backstop.

- Hooks are plain scripts in `.githooks/`, turned on with git's own
  `core.hooksPath`, which `mise install` and `scripts/cloud-setup.sh` set. No
  hook manager.
- `pre-commit` takes seconds and checks what is staged; `commit-msg` checks for
  a Conventional Commit; `pre-push` runs the `mise` tasks for what the push
  changes. A hook runs an existing task rather than its own copy of a check.
- A hook can be skipped, so CI's `check` job runs on every pull request, and
  every job runs on `main` before a release. What a hook cannot run (Windows,
  macOS, other Neovim versions, VS Code) stays in CI.

## Development Workflow

- SpecKit drives features: `/speckit-specify` → `/speckit-plan` →
  `/speckit-tasks` → `/speckit-implement`. Specs live in `specs/`.
- Agents work through pstack (`poteto-mode`); its verification and
  review gates apply on top of this constitution.
- `mise run check` (rustfmt, clippy, task names, workflows, secrets, own
  specs, server tests and grammar coverage) passes before every commit.

## Governance

This constitution supersedes other practice docs. Amendments update the
version below and note the reason in the commit message. Reviews check
compliance with the principles above.

**Version**: 1.11.1 | **Ratified**: 2026-12-19 | **Last Amended**: 2026-12-27
