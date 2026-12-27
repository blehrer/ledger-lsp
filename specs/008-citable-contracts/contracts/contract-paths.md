# Contract: Contract Paths

[research.md](../research.md) explains the choices; this is what callers can
rely on.

## Grammar

In 001's `references.bnf`:

```ebnf
/* A path that names a contract (spec 008). It is a reference only if it     */
/* leads to a contract; which files are contracts, and where a path is       */
/* looked for, are in specs/008-citable-contracts/data-model.md.             */
contract-ref    ::= contract-path | contract-link
contract-path   ::= (path-part "/")* "contracts" ("/" path-part)+
path-part       ::= [A-Za-z0-9_.@~+-]+
contract-link   ::= "[" [^\]\n]* "]" "(" ws* ("<" link-target link-section? ">"
                    | link-target link-section?) link-title? ")"
link-target     ::= [^)#<>\n]+
link-section    ::= "#" [^)>\n]*
link-title      ::= ws+ [^)\n]*
/* A path is maximal: no character of path-part or "/" touches it. Letters   */
/* are those of any script, and closing full stops are not part of it. One   */
/* that begins with "/" is a path only in Markdown, and not after "*", where */
/* it is the end of a pattern. "//" after ":" begins a web address.          */
path-context    ::= [^:*]
```

- `reference` itself does not change, so ranges, namespaces and completion
  never see a path.

## Where a path is looked for

The first place that has a contract wins:

1. beside the document (the only place for a path that begins with `../`)
2. in the document's feature
3. at the top of the `specs/` root
4. at the top of the repository (the only place for one that begins with `/`)
5. in every feature: only from a document or a comment outside all of them,
   and ambiguous if several match

## Editors

| Request | On a contract path |
| --- | --- |
| definition | the file, at its first line; all of them if ambiguous |
| references | every path that means the contract; with the declaration, the file |
| hover | below |
| diagnostics | none: a path that names no file is plain text |
| call hierarchy | the item below |

On an id inside a link's text, every request answers for the id.

```markdown
**specs/001-storage/contracts/api.yaml** (contract of 001-storage)

    openapi: 3.0.3
    info:
      title: Storage API
```

The lines of a file that is not Markdown are a code block, so that an editor
keeps them apart.

An ambiguous path lists each file and says `ambiguous`.

## The walk

| Field | Value |
| --- | --- |
| name | `001 contracts/api.yaml`, then `, ` and the title of a Markdown file; at the top of the repository `contracts/api.yaml` |
| detail | `Contract`, with the feature if any |
| kind | `File` |

The title line of a Markdown contract is a start.

## Commands

`def`, `refs`, `hover` and `walk` accept a contract's path where they accept
`REF`:

```sh
speckit-ls refs specs/001-storage/contracts/api.yaml
speckit-ls refs contracts/api.yaml --in 001
speckit-ls walk contracts/orders.yaml --steps 2
```

- The path is tried from the working directory, then as above from the
  feature of `--in`, or of the working directory.
- Output and exit statuses are 004's and 005's. In JSON, `kind` is `Contract`
  and `id` is the path from the root.
- A contract that nothing names: `refs` gives the file itself, as for an id
  that nothing cites, and says `nothing cites contracts/api.yaml`. The status
  is 0, because the contract was found. `walk` gives 1, as it does today when
  nothing cites its start.
- A path that leads to no contract is a usage error (2), as an argument that
  is no reference is today.
