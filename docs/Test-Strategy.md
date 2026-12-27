# Test Strategy

The tests follow pstack's principles: test behavior, not implementation;
prove it works on the real artifact; explain the number.

## Layers

| Layer | Drives | Asserts |
| --- | --- | --- |
| Unit (`src/*`) | the parser and resolver through their public functions | definitions, references, ranges, resolutions on small inputs |
| Grammar coverage (`grammar_rules`) | the BNF files and `src/syntax.rs` | every production has an implementation marker, and every marker names a production |
| Stdio e2e (`tests/lsp.rs`) | a real `speckit-ls` process over JSON-RPC | what an editor sees: locations, hover text, diagnostic codes and ranges, edits and watched-file events |
| Editors | headless Neovim; VS Code's extension host | the same four features through each real client |
| Corpus eval (`tests/corpus.rs`) | five pinned public Spec Kit repositories | snapshots of every diagnostic, gold facts about specific lines, the SC-001 invariant |
| Benchmarks (`benches/lsp.rs`) | a real process on the corpus | p50/p95 per operation, with every response checked |
| Agent benchmark runner (`tests/agents`) | `eval:agents` with real containers and a fake model API | measures, fresh sessions, no network or key in the agent's container, a grading sheet that names no arm |

## Where each check runs

| | On commit | On push | Pull request | `main` |
| --- | --- | --- | --- | --- |
| Formatting, staged secrets, task names, commit message | yes | | | |
| Lints, own specs, server tests (`check`) | | changed parts | yes | yes |
| Server tests on macOS and Windows | | | on server or test changes | yes |
| Corpus eval | | changed parts | forks | yes |
| Neovim | | newest, headless | forks, client changes | yes, every version |
| VS Code | | | forks, client changes | yes |

The first two columns are the git hooks in `.githooks/`. They run a check only
where its tool is installed and say when they skip one. A change to `ci.yml`
runs every job.

## Does a test fail when the behavior breaks?

A test that keeps passing when the behavior breaks proves nothing. Two ways
this is checked:

- **Broken server.** Each editor test is run once with `SPECKIT_LS=/bin/cat`
  and must fail. Running it that way caught a real fault: VS Code kept a
  `speckit-ls.serverPath` from an earlier run in its profile, so the test passed
  against a broken server. Each run now uses a fresh profile.
- **Mutation testing.** `mise run eval:mutants` (cargo-mutants) changes the parser
  and resolver one operator at a time and runs the suite. The first run over
  `syntax.rs`, `workspace.rs` and `text.rs` left these behaviors untested:
  deleting a file, definition columns, a qualified reference at column 0, and
  the data-model identifier rule. Each now has a test. Other surviving mutants
  sat in code that looked dead (a parameter no caller set, a filter no input
  could fail), and that code was removed rather than tested.
- **The corpus checks the cleanup.** One such removal changed the corpus
  snapshot: 18 more references in skills_viewer. The old code treated every
  data-model heading as a tentative entity definition and hid the ids inside
  it, so `### Spec Compliance Models (FR-001)` cited nothing. The snapshot
  diff found the bug, and a unit test now pins the fix.

Second pass after the new tests: 200 of 213 viable mutants caught. The 13
survivors were read one by one: equivalent mutants (an interval end that no
input can reach) or the dead code described above.

## Evals

The [agent benchmark](../bench/agents/README.md) is separate: it measures coding
agents with and without speckit-ls, runs by hand and is graded against answer keys.

The corpus eval is the eval: deterministic checks only, with no model judge,
and the committed snapshot is the control arm. A change to recognition
shows up as a snapshot diff that names each line gained or lost. A line
is only accepted (`mise run accept:corpus`) once someone has read it in the
source repository and decided whether it is a fix or a regression. See
[Corpus Eval](Corpus-Eval.md) for how the first run's false positives turned
into grammar rules.
