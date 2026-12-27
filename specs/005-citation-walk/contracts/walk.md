# Contract: The Citation Walk

[research.md](../research.md) explains the choices; this is what callers can
rely on. A contract file is an item of its own kind since feature 008:
[contract-paths.md](../../008-citable-contracts/contracts/contract-paths.md).

## Capability

`initialize` answers `callHierarchyProvider: true`.

## Names

Some clients show only an item's name (FR-006), so it says everything:

| Item | Name |
| --- | --- |
| Entity | its id as another feature writes it, then its text: `003:FR-006 Find-references on an entity MUST ...` |
| Feature | `003-code-references`, then its title |
| Section | feature number, path in the feature, heading: `003 plan.md, Constitution Check` |
| Code file | its path from the project's root |

- The text is cut at 80 characters, with `…`.
- An item reached only by ambiguous citations ends with `(ambiguous)`.
- In a feature's walk, the entities inside the feature follow the name:
  `→ FR-006, FR-009` on what cites it, `← FR-006, plan.md` on what it cites.
  A citation in no entity's text is named by its file.

`detail` holds the kind and the feature. `kind` is `Class` for a data-model
entity, `Key` for other entities (as `workspace/symbol` gives), `Module` for a
feature, `String` for a section and `File` for a code file. `data` is private
to the server.

## `textDocument/prepareCallHierarchy`

| Cursor on | Items |
| --- | --- |
| a reference's id, or a definition's | the entity, one item per definition; the one under the cursor first |
| a reference's namespace | the feature, or each feature it matches |
| the title line of a `spec.md` | that feature |
| other text in an entity's definition text | that entity |
| anything else, or an undefined reference | `null` |

`range` is the definition's extent, `selectionRange` its id. For a feature
they are its whole spec and the title line. A feature without a spec stands at
its first document.

## `callHierarchy/incomingCalls`: what cites it

One call per citing item. `from` is the item, `fromRanges` every citation in
it. Certain ones first, then ambiguous ones; inside each group by path and
line. A section or code file as the start answers `[]`, as does an entity
nothing cites.

## `callHierarchy/outgoingCalls`: what it cites

One call per definition of each cited entity. `fromRanges` holds the
citations in the start's own text. The order is that
of the first citation, certain ones before ambiguous ones.

For a feature the order is by the place of the cited entity, so one feature's
entities are together. A citation outside the start's file is given as the
title's range, with the citing entity or file in the name.

`fromRanges` is never empty, in either direction.

## `ledger-lsp walk`

```text
ledger-lsp walk REF|FEATURE [--cites] [--steps N] [--limit N] [--in FEATURE] [--json]
```

- `REF`, `--in` and the root are as in 004's contract. `FEATURE` is a
  feature's number or directory name.
- An argument that reads as a reference is one, and a feature otherwise.
- Without `--cites`: what cites it. With `--cites`: what it cites.
- `--steps` is 1 by default and `--limit` 100. Both take a whole number from 1.

Text output has one line per item, breadth first, with tabs between fields:

```text
STEP	NAME	REACHED FROM	path:line:col[, path:line:col ...]
```

`REACHED FROM` is the id of the item one step nearer the start, or the
feature's name. The places are the citations between the two. The several
definitions of one entity are one item, at the first of them. From a feature,
no step lists what is inside it.

A last line says when nothing is found (`nothing cites 001:FR-005`), and when
something is left out: `100 of 236 items shown (--limit)`, or
`12 ambiguous citations left out` for a feature.

With `--json`:

```json
{
  "status": "found | nothing | ambiguous",
  "total": 236,
  "items": [
    { "step": 1, "name": "...", "id": "003:FR-006", "kind": "Fr",
      "feature": "003-code-references", "from": "001:FR-005",
      "ambiguous": false,
      "path": "specs/003-code-references/spec.md", "line": 131, "column": 5,
      "citations": [ { "path": "...", "line": 131, "column": 40 } ] }
  ],
  "note": "..."
}
```

`path`, `line` and `column` are the item's own place. `kind` is `Section` or
`Code` for items that end the walk; those have no `id`.

Exit statuses are 004's: 0 found, 1 nothing, 2 usage error, 3 ambiguous (the
start matches several definitions or features; the items are still given for
an entity, and the note names the features otherwise).
