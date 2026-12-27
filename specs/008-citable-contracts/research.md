# Research: Citable Contracts

The numbers come from a script run on the five corpus repositories at the
revisions of `tests/corpus/repos.txt`, on 2026-12-27. It applied the rules
below with regular expressions, so it is a prototype of them, not the parser.
In code it told comments from strings by a rough test of the line.

## What the corpus holds

| Repository | Contracts | Named by something | Paths and links in Markdown that resolve |
| --- | --- | --- | --- |
| openelis | 20 | 17 | 56 |
| skills-viewer | 20 | 9 | 20 |
| speckit-companion | 75 | 32 | 48 |
| spring-react-demo | 1 | 1 | 2 |
| traderx | 33 | 33 | 101 |
| **All** | **149** | **92** | **227** |

- Of the 227, 189 are found beside the document, 16 in the feature and 22 at
  the top of the repository. None needed the search in every feature.
- In TypeScript there are 19 paths: 7 lead to a contract, 3 of them only by
  the search in every feature. The others are mostly strings in tests.
- **No repository has a `contracts/` folder at its top.** That half of FR-001
  rests on Spec Kit's guide, and only fixtures can test it.
- 9 of the 46 contracts that are not Markdown hold ids such as `FR-001`.

## R1. A path is its own kind of reference, beside the ids

**Decision**: the parser puts contract paths in a list of their own. Each has
its text, its range, and where it was written: Markdown text, a Markdown
link, a comment or a string. Ids and entity names stay as they are.

**Rationale**: an id means the same wherever its feature is known; a path
depends on the folder of the document that holds it. A contract is known by
where it is, not by a feature and a key. With its own list, no code that
resolves ids changes, which is the simplest way to keep SC-003.

**Alternatives considered**: a new kind of id. It would reach completion,
spelling, ranges and symbol search, and each would need an exception.

## R2. What counts as a path

**Decision** (the production is in [the contract](./contracts/contract-paths.md)):

- **Text**: an unbroken run of letters, digits and `_ - . / @ ~ +` that holds
  `contracts/` as a whole folder name. Full stops at its end are dropped.
- **Link**: a Markdown link whose target leads to a contract. The reference is
  the whole link, so its text needs no path. An id inside the link's text is
  still that id, and wins when the cursor is on it.
- **Not a path**: a folder (`contracts/`), a pattern such as `contracts/*.yaml`
  or `**/contracts/api.yaml`, and a web address. The first draft ruled out any
  path that touches `*`, but two lines of openelis write one in bold.
- A section after `#` is ignored. A line after `:` is outside the run.
- A link without `contracts/` in its target is kept only in a document that is
  itself in a contracts folder. Nowhere else can such a link reach a contract
  by FR-003's places.

**Rationale**: a run that matches no file is plain text
(R8), so the rule can be generous. The corpus has 6 kinds of near miss, such
as `ports/env/contracts/dependencies`, and none resolves.

**Alternatives considered**: paths with spaces. The corpus has none. A
Markdown link can still name one with `%20` or `<...>`.

## R3. Which files are contracts

**Decision**: a file is a contract if one of the folders above it is named
`contracts`, and that folder is inside a feature, at any depth, or directly
beside a `specs/` root. The first scan already visits every file that ignore
files allow. It now also keeps the paths of contracts. It reads their text
only where it does today: Markdown and code.

**Rationale**: one contract of openelis is in `005-eqa-module/addendum/contracts/`,
a part of a feature with its own plan. Two documents name it. Keeping paths
costs nothing measurable, and a 68 KB API description need not stay in memory.

**Consequences**:
- A contract that ignore files exclude is none, as FR-010 of feature 003 has
  it for code. The corpus has no such file.
- Ids inside YAML or JSON are not read until 003 adds those types. So story 3
  works today for contracts in Markdown and TypeScript, and 8 of the 9 files
  above wait for 003. What cites them works at once.

## R4. The order of places, and a linked `specs/`

**Decision**: FR-003's order, by these rules:

1. Beside the document. A path that begins with `../` is looked for only here.
2. In the document's feature.
3. At the top of the `specs/` root.
4. At the top of the repository: the directory that holds `specs/`. If code
   uses a linked `specs/`, that is first the directory with the link, then the
   one with the real `specs/`.
5. In every feature, only for a document or a comment outside all features.

In Markdown a path that begins with `/` is looked for only at the top of the
repository, as GitHub does for links.

**Rationale**: a source repository that links to its specs may hold its own
pinned copy of an API contract, and its code means that copy. A document in
the specs repository can't know which source repositories link to it, so it
looks in its own.

**Consequence**: seven file names are shared by features of speckit-companion,
one of them by six features. The order gives one answer inside a feature. Only
comments outside every feature can be ambiguous.

## R5. Comments and strings

**Decision**: the code reader reports for each region whether it is a comment
or a string, and a path keeps that. A string is never looked for in every
feature.

**Rationale**: tests of speckit-companion have strings such as
`contracts/api.md` that name files the test writes. By the full search they
would lead to unrelated contracts.

**Cost**: the quick test that decides whether a code file is worth parsing
must also let `contracts/` through. That is 15 more files of 770 at most in
speckit-companion, and at most 1 in each other repository.

## R6. Answers

**Decision**:

- **Definition** opens the file at its first line.
- **References** list every path that means the contract, and with the
  declaration, the file itself.
- **Hover** shows the path, the feature, and then the first heading of a
  Markdown file, or the first 5 lines of another. The lines are read from disk
  when asked for, at most 4 KB. A file that is not text shows its path alone.
- **Commands**: an argument that is a reference today stays one. Otherwise, if
  it leads to a contract from the working directory, or by R4 from the feature
  of `--in`, it is that contract.
- The first line of a Markdown contract that is a title is a start for the
  walk, as the title of a spec is for its feature.

**Rationale**: the first five lines hold a `title` in 29 of the corpus's 38
YAML and JSON contracts, without reading any meaning from the format
(FR-009). Seven of the other nine are example messages, which have none.

**Limit**: editors do not attach ledger-lsp to YAML or JSON. From inside such
a contract, the command is the way to ask; from a path to it, the editor works.

## R7. The walk

**Decision**: a new kind of item, Contract. It stands for the whole file in
place of its headings, and for a TypeScript contract in place of the code
file. An entity defined in a contract stays its own item. What an entity
cites now includes the contracts its text names. The walk of a whole feature
includes its contracts too: who names them from outside, and which contracts
elsewhere it names.

**Rationale**: FR-007 asks for both directions, and SC-005 for the same
citations as find-references. Both come from one list, so they can't differ.

Related places (006) still name the heading inside a contract, because their
score was judged by headings and is frozen (006, research R11). No file in a
`contracts/` folder can define an entity today: the grammar reads definitions
only in `spec.md`, `data-model.md`, `tasks.md` and checklists at their usual
places. The rule for such an entity is kept for when that changes.

## R8. A contract that is gone

**Decision**: nothing is reported. A path that names no file is plain text.

**Rationale**: the first draft put a message at information level on such a
path. Judged by reading each one, it would appear nine times in the corpus:

| Paths | What they name | A missing contract of this repository? |
| --- | --- | --- |
| 2 in openelis, feature 002 | an API description that was never written | yes |
| 4 in skills-viewer, feature 020 | test contracts shown in the plan, never written | yes |
| 2 in openelis, analyzer documents | files of a component in a submodule | no |
| 1 in speckit-companion, feature 582 | an example inside a table | no |

It is rare, and one in three would be wrong. The maintainer decided on
2026-12-27 to leave it out.

## R9. Noticing changes

**Decision**: the file watchers of the server and of VS Code add
`**/contracts/**`. No document is checked again when a contract comes or goes,
because no diagnostic depends on one (R8). The next request sees the change.

**Limit**: as for documents, a folder outside the one that is open in the
editor may not be watched.

## R10. Speed

**Decision**: no index from contract to paths. A request goes through the
stored paths of the root and resolves each, as references to an id do now.

**Rationale**: the largest corpus repository stores fewer than 150 paths, and
each needs at most five lookups in a table. The scan adds one search for
`contracts/` per line. The first pull request measures both before anything
else is built on them (SC-006).
