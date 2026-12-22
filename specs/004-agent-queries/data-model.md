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

Story 3's entities (Benchmark task, Task set, Arm, Run result) are shaped
when that story is tasked (research R8).
