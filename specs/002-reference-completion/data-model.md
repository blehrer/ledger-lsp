# Data Model: Reference Completion

Completion adds no stored state. It reads feature 001's index
([001 data model](../001-ledger-lsp/data-model.md)), and the types below live
only for one request.

## Completion Context

What the text before the cursor asks for. Parsed from the document's current
text (open buffers included) on each request.

| Field | Meaning |
| --- | --- |
| `token` | Text from the token's start to the cursor ([contract](./contracts/completion.md)) |
| `replace` | Range the inserted text replaces: the token plus the rest of any reference under the cursor (FR-009) |
| `namespace` | The namespace before `:`, if any |
| `prefix` | Id or name text after the namespace, possibly empty |
| `marker` | Whether the cursor is inside a task's story marker |

Exactly one of these holds: a *namespace prefix* (no `:` yet), a *qualified
prefix* (`namespace` set), a *bare id prefix*, or a *marker prefix*. Any other
text gives no context and an empty list.

## Completion Item

One entity in one feature, or one feature as a namespace.

| Field | Source |
| --- | --- |
| `feature` | The entity's feature directory |
| `key` | 001's entity key (kind and normalized value) |
| `defs` | The feature's definitions of that key; more than one marks a duplicate |
| `insert` | The Insert Form, below |
| `rank` | 0 for the document's own feature, else 1; then key order; then feature name. Answers keep the first 200 (FR-012) |

**Rules**
- An item is built only if an Insert Form exists for it.
- At most one item per (feature, key), so duplicates show once.
- Bare-id contexts skip `Entity` keys (FR-008). Marker contexts keep only
  `Story` keys of the document's own feature (FR-007).

## Insert Form

| Case | Form |
| --- | --- |
| Entity in the document's own feature, bare or marker context | the key in the feature's spelling (research R4) |
| Feature number unique in the root | `<number as written in its directory name>:<spelled id>` |
| Number shared, directory name matches 001's `namespace` production | `<directory name>:<spelled id>` |
| Otherwise | none: the item is not offered |

A qualified context keeps the namespace the author typed when it names one
feature; the rows above apply to bare contexts. Invariant (SC-001): resolving
the inserted text from the document gives `Resolved` or
`AmbiguousDefinition` on the item's own definitions, never another feature's.
