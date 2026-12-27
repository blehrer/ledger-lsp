# Reference Syntax

The BNF in [`contracts/grammar`](../specs/001-ledger-lsp/contracts/grammar/README.md)
is authoritative; this page is the short version.

## Definitions

| Entity | Defined in | Forms |
| --- | --- | --- |
| `FR-001`, `NFR-001`, `SC-001` | `spec.md` or `*.spec.md` | `- **FR-001**: ...`, `### FR-001: Title`, `**FR-001: Title**`, dotted `FR-01.1` |
| `US1` | `spec.md` | `### User Story 1 - Title (Priority: P1)`, `### US1 - Title`, `### US1 (P1) - Title` |
| Key entity | `spec.md` | `- **Album**: ...` under `### Key Entities` |
| Entity | `data-model.md` | `## Entity: Album`, ``### `Album` ``, `### PhotoAlbum`, or a heading repeating a key entity |
| `T001` | `tasks.md` | `- [ ] T001 [P] [US1] ...`, any checkbox state (`[~]`), bold ids. Without a checkbox, only if no line with one has that id: `- T001, T002 can run in parallel` cites them |
| `CHK001` | `checklists/*.md` | `- [ ] CHK001 ...` |

Each feature is one directory under `specs/`. Numbered (`001-photo-albums`)
and unnumbered (`OGC-68-storage`) directories both work.

## References

| Form | Resolves in |
| --- | --- |
| `FR-001`, `US1`, `US-1`, `User Story 1`, `T012`, `CHK003` | the feature containing the document |
| `Album` (whole word, exact case) | the feature's entities |
| `002:FR-001` | the feature numbered 002 in the same `specs/` root |
| `002-sharing:FR-001` | the feature directory named exactly that |
| `002:Album` | entity `Album` of feature 002 |

A range (`SC-001 to SC-005`, `SC-001 through SC-005`, `T001-T004`, `US1–US3`,
`FR-001..FR-004`) also cites the ids between its ends, so find-references on
`SC-003` lists it. Both ends must be written in full. A gap in a range is not
reported; an undefined end is.

In TypeScript files (`.ts`, `.mts`, `.cts`, `.tsx`), references count inside
comments and string literals and nowhere else: not in the `${}` of a template
string, and not in identifiers or regular expressions. Such a file uses the
nearest `specs/` directory above it, which can be
[a link to another repository](Editor-Setup.md#specs-in-a-repository-of-their-own). Outside a feature directory, a bare id
resolves only if one feature defines it, so write `002:FR-001`. Code defines
no entities.

### Contracts

A path to a contract is a reference too. A contract is any file, of any type,
in a `contracts/` folder: a feature's, or the one beside `specs/`.

| Form | Example |
| --- | --- |
| A path through `contracts/` | `contracts/api.yaml`, `specs/001-storage/contracts/api.yaml`, `../001-storage/contracts/api.yaml` |
| A Markdown link to one | `[the API](contracts/api.yaml#orders)`; beside the contract also `[the API](./api.yaml)` |

The path is looked for beside the document, in its feature, at the top of
`specs/`, then at the top of the repository, and the first place that has the
file wins. A document or a code comment outside every feature then looks in all
of them, and is ambiguous if several have the file. A string in code does not.

Definition opens the contract, hover shows its feature and how it begins, and
references list every path that means the same file. In the
[citation walk](Editor-Setup.md#follow-citations) the file is one item. A path
that leads to no contract is plain text, and is not reported. A bare `api.yaml`, the folder alone
and patterns such as `contracts/*.yaml` are plain text too. A section or a line
after the path is ignored.

### Values and exceptions

Ids compare by value: `FR-1`, `FR-01` and `FR-001` are one id.
Not references: anything inside a ```` ```mermaid ```` fence, the prefix of a
larger id (`US-021-001`), and colon keys (`cdm:position:22214:IBM`).
