# Data Model: Entity References in Code and Config Files

Spec 003 extends feature 001's index
([001 data model](../001-ledger-lsp/data-model.md)). Code files add
references and no definitions. The server state gains what the background
scan and the panic guard need.

## Language

One per row of the [File types](./contracts/code-regions.md#file-types)
table: TypeScript, TSX, JavaScript, Kotlin, Java, Python, Lua, SQL, C, C++,
C#, Shell, Dockerfile, Helm, YAML, JSON, TOML, Groovy, XML, Terraform, Go,
Rust.

| Field | Meaning |
| --- | --- |
| `grammar` | The tree-sitter language from the crate in research R4 (Helm: the vendored Go-template grammar, R5) |
| `comments`, `strings`, `interpolations` | Node kinds from the [Region kinds](./contracts/code-regions.md#region-kinds) table |
| `injection` | Helm only: YAML is parsed on the Go-template grammar's `text` ranges (R5) |

Chosen from the path alone (R7), except for shell scripts with no extension,
where the first line is read. Static data, with no state.

## Code File (spec: Key Entities)

An indexed file whose `Loc.role` is `Code(Language)`.

| Field | Meaning |
| --- | --- |
| `loc.root` | The `specs/` root (R7): an ancestor named `specs`, else `specs/` in the nearest ancestor that has one. It must hold a feature |
| `loc.feature` | The feature directory if the file is under one, else none |
| `text` | The text as read or as sent by the editor |
| `masked` | `text` with every byte outside citation regions replaced by a space (R6) |
| `refs` | 001 references found in `masked`, with positions in `text` |
| `entity_refs` | Bare entity names in `masked`, only when `loc.feature` is set |

**Rules**
- No definitions, ever (FR-009). Its feature's definitions don't depend on
  it, so changing it never re-checks other files (R9).
- Stored only if it passes the prefilter (R8), or is open, or is in a
  feature directory. A file that is skipped has no references, by
  construction.
- `masked` has the same byte length as `text` and the same line breaks.

## Citation Region (spec: Key Entities)

A byte range of a code file: one comment node, or one string node minus its
interpolation nodes, or a Helm template comment. It exists only while the
file is parsed, and what remains of it is `masked`.

## Server State (changes to `src/server.rs`)

| Field | Change |
| --- | --- |
| `Backend.state` | `RwLock<State>` becomes `Arc<RwLock<State>>`, shared with the scan task |
| `State.scanned` | Exists. Also gates publishing: no diagnostics before the swap (R2) |
| `State.dirty` | Exists. Also gets the paths that watched-file events and `didClose` touch during the scan |
| `State.published` | Moves to `Backend.published`, behind its own async mutex. The mutex is held while diagnostics are computed (under the read lock) and sent, so the later of two edits always has the last word (R9) |

**Lifecycle of the initial index**

```text
initialize ──▶ initialized ──▶ scanning ──(adopt under write lock)──▶ scanned
                                │  requests answered from open documents
                                │  edits indexed, close and disk events go to dirty
                                └─ no diagnostics published
scanned: "indexed N files" logged, diagnostics published for every file
```

## Workspace changes (`src/workspace.rs`)

| Item | Change |
| --- | --- |
| `classify` | Also returns `Code(Language)` locations for listed types under a `specs/` root (R7). The directory-to-root lookup is memoized for the scan. |
| `update` | Parses first, then swaps the entry, so a panic leaves the old entry whole (R3). Returns whether the file's definitions changed (R9). |
| `completion` | For code files, reads the context from the masked line (R6). |

`syntax::scan_refs` takes the masked line to match on and the original line
to compute positions, and Markdown passes the same line twice.
