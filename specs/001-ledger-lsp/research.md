# Research: Ledger LSP

## Reference syntax for namespaces

- **Decision**: `NNN:ID` or `NNN-slug:ID`, for example `002:FR-003`.
- **Rationale**: A survey of five SpecKit repositories (about 1,360 spec files) found no existing cross-feature syntax and no `NNN:` token in prose. `FR-002/FR-003` already appears as a list of two ids, so `/` is taken. The colon reads as "in".
- **Alternatives considered**: `002/FR-003` (collides with id lists), `[[002#FR-003]]` (wiki links, heavier to type), Markdown links to `spec.md#fr-003` (anchors are renderer-specific).

## What "undefined parentage" covers

- **Decision**: Two cases. A qualified reference whose namespace names no feature, and a task whose `[USn]` marker names no user story.
- **Rationale**: Both are a broken link from a child to its parent in the hierarchy feature → story → task. Plain `undefined` is kept for a missing entity inside a feature that exists.

## Data-model entities

- **Decision**: Accept `Entity:`-prefixed, backticked and PascalCase-with-two-capitals headings, plus headings that repeat a key entity name from `spec.md`.
- **Rationale**: Spec Kit has no `data-model.md` template. In the corpus, single-word headings are mostly section titles (`Relationships`, `Overview`, `Notes`).

## Parser approach

- **Decision**: Hand-written line scanner plus one regex for references, with an Aho-Corasick automaton per feature for entity names.
- **Rationale**: The grammars are line-oriented island grammars. A generated parser for full Markdown would add a dependency without recognizing more. The `grammar_rules` test keeps the two in step.

## tower-lsp

- **Decision**: `tower-lsp` 0.20, as requested.
- **Alternatives considered**: `tower-lsp-server` (a maintained fork with the same API); a switch is mechanical if 0.20 blocks something.

## Release automation

- **Decision**: release-please (`release-type: rust`) for the version bump, changelog and tag, then a matrix job that builds binaries and the `.vsix`.
- **Rationale**: SemVer from Conventional Commits with no manual tagging (SC-004).
