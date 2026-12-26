# Research: Citation Walk

Measured on 2026-12-26 with a throwaway prototype on the pinned corpus
(`tests/corpus/repos.txt`), ledger-lsp 0.5.1, in a cloud container. The
numbers size the design; the benchmark (R9) gives the ones to publish.

## R1. The editor surface

**Decision**: `textDocument/prepareCallHierarchy`,
`callHierarchy/incomingCalls` ("what cites it") and
`callHierarchy/outgoingCalls` ("what it cites").

**Rationale**: It is the one LSP request made for walking step by step. VS
Code, Neovim and Claude Code all ask for it, and the `ls-types` crate already
in use has its types.

**Alternatives considered**: a custom request (no client asks for it); type
hierarchy (Claude Code does not ask for it); a code lens (one step only, and
006 needs that place).

## R2. What clients do with the answer

Read in Neovim 0.13's runtime and in the strings of the installed Claude Code.

| Client | Shows | How the next step starts |
| --- | --- | --- |
| VS Code | a tree of item names and details | on the item itself |
| Neovim | a quickfix list, one line per citing range, with the item's name | at the cursor, which sits on the *citation* |
| Claude Code | item names, with where the call is | at a line and column the agent gives |

**Decision**: a cursor on plain text inside an entity's text starts at that
entity (FR-001). On a reference it still starts at what the reference names.

**Rationale**: after a step in Neovim the cursor is on the citation, so asking
again would return the item just left. One move off the id (`^`) now reaches
the citing item. The same rule lets an agent use any column of a listed line.

**Consequence**: every call must have at least one range, or Neovim drops
it, and the ranges must be in the caller's own file, as LSP says. Two cases
need care: see R6 and R7.

**Checked while building** (Claude Code 2.1.358, by the tool results it sends
to the model): `prepareCallHierarchy` lists every item of a start, but
`incomingCalls` follows only the first. For a bare id in code that three
features define, that is the first feature's; an agent gets the others by
asking at their definitions. A start on a definition has one item.

Also seen: a request sent right after the server starts is answered from what
is indexed so far (003:FR-015), so it can come back empty. This is the same for
definition and references, and is not part of this feature.

## R3. Which item contains a citation

**Decision**: compute a file's outline (heading levels and the extent of each
definition) when a step needs it. Nothing is added to the index.

- A heading definition runs to the next heading of the same or a higher level.
- A list-item definition runs over its continuation lines and nested items.
  It ends at a heading, at an item indented no deeper, or at a line indented
  no deeper that follows a blank line.
- A bold-paragraph definition ends at a blank line, a list, a heading or the
  next definition.
- `#` lines inside any fenced block are not headings.
- The innermost extent wins. Else the nearest heading above, else the file.

**Rationale**: outlining every Markdown file of a corpus repository took at most
8 ms, and one step touches only the citing files. With
find-references included, a step took 1.1 ms at the 95th percentile on the
slowest repository, against a budget of 10 ms (001:SC-002).

| Repository | Citations in an entity | Under a heading only | In code | p95 of a step |
| --- | --- | --- | --- | --- |
| openelis | 2,369 | 2,978 | 223 | 1.0 ms |
| speckit-companion | 2,184 | 2,505 | 828 | 1.1 ms |
| skills-viewer | 1,004 | 2,676 | 153 | 0.4 ms |
| traderx | 97 | 258 | 0 | 0.2 ms |
| spring-react-demo | 141 | 190 | 0 | 0.1 ms |

More than half of the Markdown citations are in no entity, mostly in plans,
research and task-list notes. Showing them by heading (FR-005) is therefore a
main case and not an exception.

**Alternatives considered**: an `end` on every `Def` (a definition that
only grew would count as changed, and every open file's diagnostics would run
again); a stored reverse index (more memory and invalidation for a step that
is already fast).

## R4. The set of citations

**Decision**: "what cites it" calls the function behind find-references and
groups its answer. "What it cites" resolves every reference and every id inside a range in the
item's extent, with the same resolver. An item's citations of itself are
dropped in both directions.

**Rationale**: SC-001 and SC-002 then hold by construction, and an entity
kind added to the grammar joins without new code here (FR-014).

## R5. Ambiguous citations

**Decision**: for one entity, keep them, put them last and mark the name
`(ambiguous)`. For a whole feature, leave them out; the command says how many.

**Rationale**: a bare id in code outside `specs/` matches every feature that defines it.
Counting those, a typical feature of speckit-companion gets 92 citing items.
Without them, 142 of its 143 features get none and the other gets 2.

| Repository | Median citing items, ambiguous counted | Features with a certain citing item |
| --- | --- | --- |
| speckit-companion | 92 | 1 of 143 (2 items) |
| skills-viewer | 41 | 1 of 13 (3 items) |
| openelis | 18 | 1 of 21 (1 item) |
| traderx, spring-react-demo | none | none |
| ledger-lsp itself | 5 | 7 of 9 (42 items for the most cited, test fixtures included) |

**What this says about the feature start**: it is useful where features cite
each other with a namespace, as this repository does. The corpus projects
seldom do, so there it will mostly be empty. The docs say so.

## R6. A whole feature as a start

**Decision**: one pass over the root. A citation can cross features only with
a namespace, or from a file outside every feature, so other references are
skipped before they are resolved.

- The item is the title line of the feature's `spec.md`, or line 1 of its
  first document if it has no spec.
- The names of the inner entities are part of the item's name, for example
  `003 plan.md, Constitution Check → FR-006, FR-009`.
- In "what it cites", a citation in the feature's other files cannot be given
  as a range, because LSP reads the ranges in the start's own file. Such an
  item gets the title's range and the citing place in its name.

**Rationale**: resolving every reference took 198 ms on speckit-companion,
almost all of it on bare ids in code that match many features. Skipping what
cannot cross avoids that work.

**Known limit**: Neovim places "what it cites" in the buffer the request came
from. Started from a namespace in another file, its lines point into that
file. Started from the feature's title, they are right.

## R7. An entity with several definitions

**Decision**: the editor gets one item per definition: the one under the
cursor first, then by path. Each has the same "what cites it"; "what it
cites" comes from that definition's own text. The command joins them into one
item with both places.

**Rationale**: an entity listed in `spec.md` and described in `data-model.md`
is one entity with two texts, and LSP ranges belong to one file.

## R8. The command

**Decision**: `ledger-lsp walk REF|FEATURE [--cites] [--steps N] [--limit N]`,
one step and 100 items by default. Breadth first, so each item appears at its
fewest steps. A step's code files are found by one scan for all the keys of
the walk, after the Markdown part is known.

**Rationale**: code files end the walk, so they never add a key. One scan
then costs what `refs` costs today, instead of one scan per key. Over the
corpus's Markdown, the whole reach of an entity is 1 to 11 items at the
median and 236 at most, so 100 rarely cuts.

**Alternatives considered**: two commands, `citing` and `cited` (easy to mix
up); a flag on `refs` (its answer is a list of locations, not of items).

## R9. Measuring

**Decision**: `benches/lsp.rs` gains `walk incoming`, `walk outgoing`,
`walk feature incoming` and `walk feature outgoing`, plus `query walk` as a
separate process beside the other commands.

**Rationale**: FR-012 and constitution IV. The published numbers come from
this benchmark and not from the prototype.
