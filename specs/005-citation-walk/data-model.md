# Data Model: Citation Walk

Nothing is stored. These are the shapes one request builds and drops.

## Outline

A file's headings and definition extents, by the rules of research R3.

| Field | Meaning |
| --- | --- |
| headings | line, level and text of each heading outside fenced blocks |
| extents | for each definition, its first line and the line after its last |

Every extent starts on its definition's line. Two extents are nested or
apart, never partly overlapping.

## Item

One node of the walk (FR-004, FR-005).

| Kind | Identity | Goes on? |
| --- | --- | --- |
| Entity | feature directory, key, and in the editor the definition's place | yes |
| Feature | feature directory | yes, only as the start |
| Section | document and nearest heading, or the document alone | no |
| Code file | path | no |

An item knows its name (contract, Names), its file, its full range and the
range to select.

## Citation

| Field | Meaning |
| --- | --- |
| from | the item that contains it |
| to | the entity, or several when ambiguous |
| place | path and range of the reference or id range |
| ambiguous | it matches more than one definition, by 001's rules |

Rules:

- `from` = `to` is dropped.
- Several citations between the same two items are one entry with every place.
- With a feature as the start, a citation inside the feature is dropped, and
  so is an ambiguous one.

## Walk (command only)

| Field | Meaning |
| --- | --- |
| start | an entity or a feature |
| direction | what cites it, or what it cites |
| steps | at least 1 |
| items | each with its step, the item it was reached from and its citations |
| total | items found; more than are listed when the limit cut some |

An item is added once, at its fewest steps, so a circle ends the walk. The
start is never one of the items.
