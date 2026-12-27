# speckit-ls

A language server for [Spec Kit](https://github.com/github/spec-kit) entity
references: definitions, references, hover, diagnostics and completion for `FR-001`,
`SC-002`, `US1`, `T012`, `CHK003` and key entities, within a feature or
namespaced under another one (`002:FR-003`, `002-sharing:FR-003`), and for
paths to [contract files](docs/Reference-Syntax.md#contracts).

Formerly `ledger-lsp`; releases up to the rename keep that name. A community
project, not affiliated with GitHub.

![speckit-ls in Neovim](docs/media/nvim-demo.gif)

**Docs:** [`docs/`](docs/README.md). Benchmarks for each release are in its
release notes; [Benchmark Method](docs/Benchmark-Method.md) explains them.

## Diagnostics

| Code | Example |
| --- | --- |
| `undefined` | `FR-999` where the feature defines no FR-999 |
| `undefined-parent` | `099:FR-001` with no feature 099; `- [ ] T010 [US4]` with no User Story 4 |
| `ambiguous` | `001:FR-001` when `001-a/` and `001-b/` both exist; an id defined twice |

References inside ```` ```mermaid ```` fences are ignored.

## Install

Download a binary, or a `.vsix` with the binary bundled, from
[Releases](https://github.com/blehrer/speckit-ls/releases), or build it
(needs a C compiler, for the bundled parsers):

```sh
cargo install --git https://github.com/blehrer/speckit-ls
```

**Neovim 0.11+** (tested on the newest 0.11, 0.12 and 0.13; see
[`versions.txt`](editors/nvim/test/versions.txt)): uses the built-in
`vim.lsp`, no plugin manager needed. Add `editors/nvim` to `runtimepath`, or
copy [`lsp/speckit_ls.lua`](editors/nvim/lsp/speckit_ls.lua) into
`~/.config/${NVIM_APPNAME:-nvim}/lsp/` and call `vim.lsp.enable('speckit_ls')`. See
[Editor Setup](docs/Editor-Setup.md) for both, and for plugin managers.

**VS Code:** install the `.vsix` for your platform. `speckit-ls.serverPath`
overrides the bundled binary.

**CI:** `speckit-ls check [DIR]` prints every diagnostic and exits 1 on errors; add `--strict` to fail on warnings too.

![speckit-ls on the command line](docs/media/cli-demo.gif)

**Agents:** `speckit-ls def|refs|hover|complete REF` and `speckit-ls ids FEATURE` answer from the command line what the server answers in an editor, `speckit-ls walk REF` lists what cites an item, and what cites that, `speckit-ls related REF` suggests what may depend on it without citing it (with `--prompt`, as a question for an assistant), and `speckit-ls hook` shows a Claude Code agent the broken references in a spec it just edited. See [Agent Setup](docs/Agent-Setup.md).

## Develop

Tools are in [`mise.toml`](mise.toml), tasks in [`mise-tasks/`](mise-tasks) (`test/nvim` is `test:nvim`); `mise tasks` lists them.

```sh
mise install              # pinned tools, and turns on the git hooks in .githooks
mise run check            # fmt, clippy, task names, workflows, secrets, unit + stdio e2e, own specs
mise run test:corpus      # eval on pinned real Spec Kit repositories
mise run test:nvim        # headless Neovim e2e
mise run test:vscode      # VS Code e2e
mise run bench            # p50/p95 per LSP operation
```

Without mise, turn the hooks on with `git config core.hooksPath .githooks`.
They check formatting, secrets and the message on commit, and lints, server
tests, corpus and Neovim on push, for the files that changed.

The project is specified with Spec Kit in
[`specs/001-ledger-lsp`](specs/001-ledger-lsp/spec.md); the BNF grammars are
its [contracts](specs/001-ledger-lsp/contracts/grammar/README.md). Agents work
through [pstack](https://github.com/cursor/plugins/tree/main/pstack); see
[CLAUDE.md](CLAUDE.md).

Claude Code cloud sessions set up with [`scripts/cloud-setup.sh`](scripts/cloud-setup.sh)
(the environment's setup script only runs it).

Releases follow SemVer from Conventional Commits (release-please) and need no
manual step. On each push to `main`, release-please opens or updates a release
PR; once CI on `main` passes, CI merges that PR, which tags the release, and
the release workflow builds and publishes the binaries, the `.vsix` files and
the benchmarks. Only `feat:` and `fix:` (and breaking) commits make a release.
This needs the `RELEASE_PLEASE_TOKEN` secret; without it the release PR waits
for a manual merge. If a release fails partway, run the release workflow by
hand with its tag. To force a version, put a `Release-As: X.Y.Z` footer in a
commit message on `main`. A commit's subject ends at its first blank
line, so leave one between the subject and the body, or the changelog entry runs
on into the body.
