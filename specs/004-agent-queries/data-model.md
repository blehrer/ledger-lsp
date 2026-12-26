# Data Model: ledger-lsp for Agents

No new stored data: every query reads feature 001's in-memory index, built
fresh on each run (research R3). These are the shapes a query passes
around, from [spec.md](./spec.md)'s Key Entities.

| Entity | Fields | Rules |
| --- | --- | --- |
| Query | command (`def`, `refs`, `hover`, `complete`, `ids`), reference or prefix, feature (optional), format (text or JSON) | The reference is a whole 001 `reference`; the prefix a 002 `reference-prefix`; the feature a namespace or a path inside a feature (research R4) |
| Answer | status (found, nothing, ambiguous), items, hover text, note | Ambiguous when the reference resolves to more than one definition; maps to an exit status (contracts/cli.md) |
| Answer item | path (relative to the root), line, column, text; for `ids` the id and kind; for `complete` the label and feature | Never the unsaved query document's own location (research R2) |
| Check hook event | the edited file's absolute path | Only `tool_input.file_path` is read; a path outside `specs/` yields nothing |
| Hook result | the edited feature, or the edited file when it sits directly under `specs/`, and its diagnostics in `check`'s line form | Empty when that feature or file is clean; never blocks (research R6) |

Story 3 (research R8), in `bench/agents/`:

| Entity | Fields | Notes |
| --- | --- | --- |
| Benchmark task | id, set, kind, repo, revision, prompt, answer key, grading note | One file in `tasks/` |
| Task set | version, freeze tag (`agent-tasks-<version>`) | The runner refuses tasks that differ from the tag (FR-012) |
| Arm | name, tools (each pinned by version, and by checksum per processor), plugin that connects them to the harness (if any), rule file (none for `bare`) | `config.json`, `arms/<name>.md` and `plugins/<plugin>/` |
| Run result | task, arm, attempt, outcome, tokens read and its three parts, output tokens, tool calls, search commands used, turns, wall time, cost, answer, label | In `results.json`, with the set, revision, model, harness and each arm's versions (FR-015). The label is the answer's name on the grading sheet |
| Grade | label, `correct`, `partial` or `wrong` | `grades.csv`, filled in by the grader |
