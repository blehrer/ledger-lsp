---
extends: feature, bug-fix
when: Any change to ledger-lsp's behavior, grammar, editors or CI in this repository.
---

# SpecKit feature (ledger-lsp)

- **Before** "Trace the affected subsystem." Find or create the feature under `specs/` with `/speckit-specify`, then `/speckit-plan` and `/speckit-tasks`. A change to what the server recognizes starts as an edit to `specs/001-ledger-lsp/contracts/grammar/*.bnf` (constitution principle I).
- **In** "Verify on the matching surface." The surfaces are the project `verify` skill's checks: `mise run check`, `mise run test:corpus`, and for editor-visible changes `mise run test:nvim` and `mise run test:vscode`. A corpus snapshot diff is reviewed line by line before `mise run accept:corpus`.
- **After** "Rebase into small, ordered commits." Mark the finished tasks `[x]` in the feature's `tasks.md` and run `/speckit-analyze`.
