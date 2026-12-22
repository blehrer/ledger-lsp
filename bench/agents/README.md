# Agent benchmark task set (spec 004, story 3)

The frozen task set for [spec 004](../../specs/004-agent-queries/spec.md)'s
benchmark (FR-011 to FR-015, SC-005 to SC-007; research R8). Each file in
`tasks/` is one task: its prompt, the repository and revision it runs on, and
its answer key. Keys were written, and checked against the repository with
the v0.2.0 server, before any arm was run.

| | |
| --- | --- |
| Set version | `v1` (draft, not yet frozen) |
| Freeze | git tag `agent-tasks-v1` on the commit that adds this set, before spec 003's first implementation commit (FR-012) |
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

1. **Its own checkout.** Export the pinned revision with `git archive` into a
   new temporary directory that has no `CLAUDE.md` or `AGENTS.md` above it.
   The export has no `.git`, so no other revision, `bench/` included, is
   reachable.
2. **Bare mode.** Run `claude --bare -p` with `ANTHROPIC_API_KEY`, a new
   empty `CLAUDE_CONFIG_DIR` and `--no-session-persistence`. Bare mode loads
   no CLAUDE.md, auto memory, hooks, skills, plugins, subagents or MCP
   servers, from the checkout or the machine. The checkout's own `CLAUDE.md`
   and `.claude/` stay as files the agent may read, the same in every arm.
3. **The arm only through flags.** Every run passes the same `--model`,
   `--max-turns` and prompt. The arm adds only its `PATH` (the pinned `rg`
   always, `ledger-lsp` at the arm's version in the ledger-lsp arms) and one
   `--append-system-prompt-file bench/agents/arms/<arm>.md` that names those
   tools.
4. **No network** but the model API, so the keys can't be fetched.
5. **Proof kept.** The run's `system/init` event (`--output-format
   stream-json --verbose`) is stored with its result. A run whose init lists
   a plugin, MCP server or tool outside its arm is discarded and run again.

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

## Grading

A person grades each answer against its key as `correct`, `partial` or
`wrong`, using the task's grading note. SC-007's share of correct answers
counts `correct` only. Line numbers may be off by a few lines and still
count; file and function names must match.

## Open before freezing (draft only; this section goes when the tag is made)

Guesses in this draft, each for the maintainer to confirm or change:

1. **Revision** is `ledger-lsp-v0.2.0`, the last release, because it has
   both shipped specs and the code they describe. A later `main` commit
   works too if it lands first.
2. **Prompts are the lookup step of real work** ("before I reword X, list
   ..."), not whole implementations, so each has one checkable answer. Full
   "implement this spec" tasks would need a test suite as their key.
3. **Two controls** (T14, T15) need code that cites no id, so spec 003
   cannot help them. They count toward SC-005's third.
4. **Grades** are correct, partial or wrong; SC-007 counts correct only.
5. **No edits**: every prompt tells the agent to answer, not change files.
