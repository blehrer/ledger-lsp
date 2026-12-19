# Diagnostics

| Code | Severity | When |
| --- | --- | --- |
| `undefined` | warning | The feature exists, the id does not: `FR-999` in a spec with no FR-999. |
| `undefined-parent` | error | The parent is missing: `099:FR-001` with no feature 099, or `- [ ] T010 [US4]` with no User Story 4. |
| `ambiguous` | error | `001:FR-001` when two directories start with `001`; use `001-photo-albums:FR-001`. |
| `ambiguous` | warning | The id has two definitions in its feature, or a file at the top of `specs/` cites an id that several features define. |

`ledger-lsp check [DIR]` prints the same diagnostics and exits 1 on any error,
for CI. `--strict` makes it exit 1 on warnings too, so `undefined` and
same-feature `ambiguous` references also fail the build. This repository runs
`check --strict` on its own `specs/` (`mise run lint:specs`).
