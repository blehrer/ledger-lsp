# Contract: `textDocument/completion`

What the server offers, for which text, and what each item inserts. The
reference forms themselves are feature 001's
[references.bnf](../../001-ledger-lsp/contracts/grammar/references.bnf); this
contract adds no syntax (FR-006). See [research.md](../research.md) for why.

## Capability

```json
"completionProvider": {
  "triggerCharacters": [":", "-", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9"],
  "resolveProvider": true
}
```

## When the server answers

The *token* is the longest run of characters from `[A-Za-z0-9:.-]` that ends
at the cursor and starts at a word boundary (feature 001's boundary rule). The
server answers when the token matches `reference-prefix` below, and answers
with an empty list otherwise (FR-001). Positions inside a mermaid fence never
answer.

```ebnf
reference-prefix ::= namespace-prefix
                   | namespace ":" id-prefix?
                   | id-prefix
                   | namespace ":" name-prefix

/* At least two characters, and the start of some feature directory name in */
/* the document's specs/ root (research R2).                                */
namespace-prefix ::= digit digit ("-" | [a-z0-9])*

id-prefix        ::= ("FR" | "NFR" | "SC") ("-" id-digits?)?
                   | "US" "-"? ("P"? digit* [A-Za-z]?)
                   | "T" digit+ suffix?
                   | "CHK" digit*
id-digits        ::= digit+ ("." digit*)* suffix?

/* Data-model entities, only after a namespace (FR-008).                    */
name-prefix      ::= [A-Z] [A-Za-z0-9_]*
```

`namespace`, `digit` and `suffix` are 001's productions.

**Story markers**: when the cursor is between `[` and `]` after the task id of
a `tasks.md` task line, the token is the text after `[`. The server answers
only with the document's own feature's stories (FR-007).

## What it offers

| Token | Items |
| --- | --- |
| `namespace-prefix` | Features whose directory name starts with the token, inserting `<namespace>:` |
| `namespace ":"` | Every entity of that feature, data-model entities included (FR-003, FR-008) |
| `namespace ":" id-prefix` | That feature's entities matching the id prefix |
| `namespace ":" name-prefix` | That feature's entities whose name starts with the prefix |
| `id-prefix` | One item per (feature, entity) match across the root, data-model entities excluded (FR-002) |

A namespace that matches no feature, or several, gets no items.

Id matching follows research R4. Insert forms follow research R5. An entity
that no namespace names alone is not offered, and neither is a data-model
entity whose qualified reference would not read back as that entity ("Storage
Box": a qualified reference takes one word; an entity spelled like a story or
task id reads as that id).

## Each item

| Field | Value |
| --- | --- |
| `label` | The inserted text |
| `labelDetails.description` | Feature directory name, when the client declares `labelDetailsSupport` |
| `detail` | For entities, the definition's first line; when the feature defines the id more than once, `(defined N times)` is appended. Without `labelDetailsSupport`, it starts with the feature directory name and ` · `. For features offered as namespaces, the feature's title |
| `documentation` | Sent on `completionItem/resolve`, not in the list: Markdown, the same text `hover` shows for that definition (FR-004, research R8) |
| `data` | For entities, `{"feature": <feature directory>, "id": <canonical id or entity name>}`, which `completionItem/resolve` reads |
| `kind` | `Reference` (18) for entities, `Module` (9) for namespaces |
| `filterText` | The token's text at request time (research R3) |
| `sortText` | The item's rank, zero-padded, in this order: the current feature first, then by canonical id, then by feature name. Ids order by kind first, so entities are grouped by kind, and each id appears for every feature before the next id. Namespace items use the feature name |
| `textEdit` | `range`: from the token's start to the end of the reference under the cursor, or to the cursor if there is none (FR-009). `newText`: the insert form |

The list has `isIncomplete: true` and at most 200 items, the first 200 in
`sortText` order (FR-012, research R10).

## Guarantees

- Every `newText` that ends in an id or name matches 001's `reference`
  production as a whole token. Resolved from the document by 001's rules, it
  gives the item's entity, with no `undefined`, `undefined-parent` or
  namespace `ambiguous` diagnostic (FR-006, SC-001).
- The response is computed from the index as it stands. Until the first
  scan of the workspace ends, requests wait for it, as definition and hover
  do today; feature 003 removes that wait.
