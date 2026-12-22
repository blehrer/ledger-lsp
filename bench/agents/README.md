# Agent benchmark task set (spec 004, story 3)

The frozen task set for [spec 004](../../specs/004-agent-queries/spec.md)'s
benchmark (FR-011 to FR-015, SC-005 to SC-007; research R8). Each file in
`tasks/` is one task: its prompt, the repository and revision it runs on, and
its answer key. Keys were written, and checked against the repository with
the v0.2.0 server, before any arm was run.

| | |
| --- | --- |
| Set version | `v1`, frozen |
| Freeze | git tag `agent-tasks-v1`, made before spec 003's first implementation commit (FR-012) |
| Repository | this one, `blehrer/ledger-lsp` |
| Revision | `ledger-lsp-v0.2.0` = `2535dd90486678e9e3dda683dc5273d2f7ebbc97` (specs 001 and 002 shipped, code present) |
| Tasks | 15: 8 answered from `specs/`, 7 needing lookups in code (SC-005 asks for 12 and a third) |

## Rules

- A change to any task, prompt or key after the tag makes `v2`, tagged
  `agent-tasks-v2`. Results from different versions are never compared
  (acceptance scenario 3).
- Every arm runs every task (SC-006). Tasks that need code stay in the arms
  without spec 003: text search can still answer them (edge case, FR-013).
- The agent runs in an export of the pinned revision, which has no
  `bench/` and no git history, so it never sees these keys (see
  [Fresh session per task](#fresh-session-per-task)).
- Each prompt ends with the same instruction: answer in the reply, edit no
  file. The grader reads only the final answer.

## Fresh session per task

Each run, one task under one arm, starts with nothing that an earlier run,
the maintainer's machine or this repository's agent setup put there:

1. **Its own checkout and container.** Export the pinned revision with
   `git archive` into a new temporary directory and mount it read-only, alone,
   in a new container. The export has no `.git`, so no other revision,
   `bench/` included, is reachable, and no `CLAUDE.md` or `AGENTS.md` sits
   above it.
2. **Bare mode.** Run `claude --bare -p` with a new empty `CLAUDE_CONFIG_DIR`
   and `--no-session-persistence`. Bare mode loads no CLAUDE.md, auto memory,
   hooks, plugins or MCP servers, from the checkout or the machine. The
   checkout's own `CLAUDE.md` and `.claude/` stay as files the agent may
   read, the same in every arm.
3. **The arm only through its tools and one prompt file.** Every run passes
   the same `--model`, limits, `--tools Bash,Read` and prompt. The arm adds
   only its tools on `PATH` and `--append-system-prompt-file
   bench/agents/arms/<arm>.md`, which names those tools.
4. **No network** but the model API. The container is on an isolated Docker
   network whose only other member is a gateway: Caddy, a stock reverse proxy,
   configured by `Caddyfile`. It forwards Messages API calls and adds the API
   key, so the agent can fetch nothing else and never holds the key.
5. **Proof kept.** The whole event stream, the `system/init` event included,
   is stored with the results. A run whose init lists a tool, an MCP server or
   a plugin that should not be there (Claude Code's own built-in plugins
   aside), or that ends in an API error or a timeout, is discarded and run
   once more.

## Task kinds

`kind` in each file's front matter:

- `spec`: the answer is in `specs/` Markdown. Every arm with ledger-lsp
  can answer it with the spec 004 queries.
- `code-cited`: the answer is in code comments that cite a spec entity by
  id. Spec 003 is expected to help here (find-references reaches code).
- `code-uncited`: the answer is in code that cites no id. A control: no arm
  has a lookup advantage, so differences here are noise or overhead.

| Task | Kind | Framed as |
| --- | --- | --- |
| [T01](tasks/T01.md) | spec | impact of rewording 001:FR-009 |
| [T02](tasks/T02.md) | spec | coverage of spec 001 by its tasks |
| [T03](tasks/T03.md) | spec | which tasks verify 002:SC-003 |
| [T04](tasks/T04.md) | spec | the budget 002:SC-002 borrows |
| [T05](tasks/T05.md) | spec | next free ids for a spec 002 amendment |
| [T06](tasks/T06.md) | spec | story 3 of spec 002: tasks and requirements |
| [T07](tasks/T07.md) | spec | cross-feature citations from 002 into 001 |
| [T08](tasks/T08.md) | spec | a bare id in a top-level doc |
| [T09](tasks/T09.md) | code-cited | which FR-009 a code comment means |
| [T10](tasks/T10.md) | code-cited | every code citation of 002:FR-012 |
| [T11](tasks/T11.md) | code-cited | the test that proves 002:SC-003 |
| [T12](tasks/T12.md) | code-cited | spec ids cited in `tests/corpus.rs`, resolved |
| [T13](tasks/T13.md) | code-cited | where 002:FR-006 is implemented and tested |
| [T14](tasks/T14.md) | code-uncited | where 001:FR-010 is implemented |
| [T15](tasks/T15.md) | code-uncited | what implements 001:FR-017 |

## Arms

`config.json` names each arm's tools and pins every tool, Claude Code
included, by version and checksum.

| Arm | Tools |
| --- | --- |
| `grep` | Claude Code's own `grep`; no ripgrep |
| `rg` | ripgrep |
| `lsp-pre-003` | ripgrep, and ledger-lsp 0.3.0: the release with the spec 004 queries and without spec 003 |
| `lsp-ast-grep` | the same, and ast-grep for code. The two are separate commands; ledger-lsp does not call ast-grep |

An arm steers the agent in two ways:

- **What exists.** A tool outside the arm is not in the container. ripgrep
  needs one step more: Claude Code carries its own copy and offers it as `rg`
  when `PATH` has none, so the `grep` arm puts a "command not found" stub there.
- **What it is told.** `arms/<arm>.md` says which tool to use instead of which.
  `grep` can't be taken away in the same way (Claude Code provides that too), so
  following this is up to the agent. The report counts the search commands each arm
  ran, which shows how often it did.

Every arm searches the same v0.2.0 checkout; ledger-lsp 0.3.0 is the tool, not
the revision under study, since 0.2.0 has no query commands. The arm with
spec 003 (FR-013) joins `config.json` when a release has it. All arms are then
run again together: a comparison is always within one run.

## Running it

The same script runs in GitHub Actions and on a personal machine: Linux or a
Mac, with Docker 28 or later and a signed-in `gh`. The agents always run in Linux
containers, so a Mac with Apple silicon uses the `arm64` Linux pins, not macOS
builds. The script asks Docker which processor to use.

- **GitHub Actions** (Linux only): start the
  [agent benchmark workflow](../../.github/workflows/agents.yml) by hand. The
  key is the repository secret `ANTHROPIC_API_KEY`.
- **Your machine:** the key comes from `ANTHROPIC_API_KEY`, or on a Mac from
  the login keychain; the script prints the command that stores it there.

```bash
mise run eval:agents setup                                      # fetch the pinned tools
mise run eval:agents run --model claude-opus-5-6 --task T01     # bills the key
mise run eval:agents report                                     # after grading
```

Start with one task to see the cost. A run of one task under one arm stops
at 40 turns, 1 USD or 15 minutes, whichever comes first; reaching the turn or
cost limit counts as an answer not given.

`mise run test:agents` drives the runner against a fake model API and bills nothing.

## Measures

Per run, from Claude Code's result event, summed over every model it called:

- **Tokens read**: uncached input + cache reads + cache writes, that is,
  everything the model was given to read. The sum does not depend on how warm
  the prompt cache was; its three parts are stored beside it, and output
  tokens separately.
- **Tool calls**: distinct tool uses in the event stream.
- **Searches**: how often `grep`, `rg`, `find`, `ast-grep` and `ledger-lsp`
  started a command in the agent's shell calls.
- **Wall time**: Claude Code's own duration, container start excluded.
- **Cost**: Claude Code's estimate in USD. It does depend on the cache.

## Grading

A run writes two directories, and the workflow uploads them as two artifacts:

- `grading/`: `grading.md` has each task's prompt, key and answers, labelled
  `T01-A`, `T01-B` in an order drawn at random per task, and `grades.csv` has a row
  per answer. Neither names an arm, and every arm's prompt tells the agent
  not to say which tools it used.
- `results/`: `results.json` and the transcripts. They name the arms, so
  leave them closed until the grades are in.

A person grades each answer against its key as `correct`, `partial` or
`wrong`, using the task's grading note. SC-007's share of correct answers
counts `correct` only. Line numbers may be off by a few lines and still
count; file and function names must match.

`report` refuses a sheet with a grade missing (SC-006), then prints each arm's
medians and its share of `correct` (SC-007).

## Decisions at the freeze

The maintainer accepted these when the set was frozen:

1. **Revision** is `ledger-lsp-v0.2.0`, the last release with both shipped
   specs and the code they describe, and none of spec 003.
2. **Prompts are the lookup step of real work** ("before I reword X, list
   ..."), not whole implementations, so each has one checkable answer.
3. **Two controls** (T14, T15) need code that cites no id, so spec 003
   cannot help them. They count toward SC-005's third.
4. **Grades** are correct, partial or wrong; SC-007 counts correct only.
5. **No edits**: every prompt tells the agent to answer, not change files.
