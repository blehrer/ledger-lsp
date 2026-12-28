# Agent benchmark task set v2 (draft)

A draft, not frozen, and nothing has been run on it. In v1 every setup got all
15 tasks right, so it can only compare cost. These 18 tasks are meant to be
hard enough that the setups differ in how much they get right.

| | |
| --- | --- |
| Set version | `v2`, draft; a tag `agent-tasks-v2` freezes it |
| Repository | [`alfredoperez/speckit-companion`](https://github.com/alfredoperez/speckit-companion) at `363ebbb8aef10f90ebf5339033e98d55d5dbbbd3` |
| Why there | 146 features, 94 of them with an FR-007, and code that cites ids without saying which feature |
| Runs | 3 per task and setup: 18 x 3 x 3 = 162 |

## What each kind asks

| Kind | Tasks | Question it answers |
| --- | --- | --- |
| `impact` | T01 to T06 | What does a change touch, at one, two and three steps away? |
| `audit` | T07, T08, T14 | Is something present or absent across many files? |
| `trace` | T09, T10 | Which feature does this code comment mean, and does the code still meet it? |
| `edit` | T11, T12 | Renumber everywhere, and nowhere else |
| `query-building` | T13 | From a plain description, with no id, to the right lookups |
| `gap` | T15, T16 | Does it say "nothing specifies this" when that is true? |
| `control` | T17 | Code that cites no id, so ledger-lsp should not help |
| `edit-then-query` | T18 | Does it look again after its own edit? |

Impact has the most tasks. Its keys list what is directly cited, what depends
on that, and what other features depend on. Those distances are scored
separately, so the result shows how far each setup got.

## How the keys were made

- Written from the files and a separate script, without ledger-lsp.
- Each `path:line` in a key was opened again and read. The ids for T08 and T14
  were counted by two scripts, and the T11 patch by counting each id before
  and after.
- Only then compared with ledger-lsp 0.5.0. No key changed because of it.

That comparison showed three gaps in 0.5.0: it read only the two ends of a
range such as "SC-001 through SC-005", `ledger-lsp refs` listed no citation in
code, and a `### US1` heading was not a story. 0.5.1 fixed all three. Checked
again on 2026-12-27 with a build of `main` after 0.6.0: the ids it finds
uncited are exactly those in the keys of T08 and T14.

T14 was written as a trap that relied on the first gap. It is now an ordinary
audit, and no task depends on a fault in the tool.

The second group in T01 to T06 (what depends on a change without citing it)
is a judgement. A person should read those keys before the set is frozen.

T02 and T03 ask about 597:FR-007 and 597:FR-013. The matching of
`ledger-lsp related` was tuned on lines that depend on these two
(`tests/corpus/related-gold.txt`, the first set). A setup that may use
`related` has an unfair start there, so those two need other requirements
before such a setup is run.

## Before a run

1. T02 and T03 get other requirements if a setup may use `related`. A person
   reviews the keys, and the set is frozen with a tag.
2. `config.json` pins the current ledger-lsp release, 0.5.1 or later.
3. The runner learns to: fetch another repository; give edit tasks a writable
   copy and save the diff; grade T11, T12 and T18 against the patches; record
   scores per distance or step; repeat a task.
4. A pilot of one run each (54 runs) drops only tasks that every setup passes
   or every setup fails.

At v1's average of about $0.12 an answer, the pilot is about $6 and the full
run about $19. Harder tasks will cost more; the pilot gives the real figure.

Spec 004's FR-012 wanted tasks frozen before spec 003 was built. Its first part
has already shipped, so v2 can't claim that; the keys were made without the
tool instead. Results are never compared with v1's.
