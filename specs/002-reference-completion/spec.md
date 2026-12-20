# Feature Specification: Reference Completion

**Feature Branch**: `claude/spec-002-completion-179772836317723` (spec directory `002-reference-completion`)

**Created**: 2026-12-19

**Status**: Draft

**Input**: User description: "Code completion for entity references, in two directions. Top down: typing a feature namespace (e.g. "002:" or the start of a feature directory name) lists the entities that feature defines, narrowing as the id is typed ("002:" then "FR-"). Bottom up: typing an id or part of one lists every feature that defines a matching entity, current feature first, each with its definition's first line, and picking one inserts the right reference form: the bare id for the current feature, the shortest unambiguous qualified form (or the full directory name when two features share a number) for another. Every inserted reference must be a form the 001 grammar already recognizes and must resolve to the chosen entity (no new syntax, never an ambiguous or undefined reference). Completion appears only where the text looks like an id or a feature prefix, not on ordinary prose. Story markers in tasks.md offer only local stories. Covers requirements, criteria, stories, tasks, checklist items and data-model entities (entities only after a namespace prefix). Features that don't define the id are not offered. Works in VS Code and in Neovim's built-in client (the plugin enables vim.lsp.completion). Completion joins the p50/p95 benchmarks."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Pick where an id comes from (Priority: P1)

Many features define the same ids: almost every spec has an FR-001. A planner
writing in one feature types an id, or the start of one, and the editor lists
every feature that defines a matching entity, each with the first line of its
definition, so the planner can see which FR-003 is which. The current
feature's entity comes first. When more than 200 items match, the editor shows
200 of them, each id across features before the next id, and further typing
narrows the list. Picking an item inserts the bare id when the
entity is in the current feature, and a qualified reference such as
`001:FR-003` when it is in another.

**Why this priority**: This is the case the server can answer and the author
cannot: identical ids across features are only told apart by their
definitions, which live in other files.

**Independent Test**: In a workspace where two features both define FR-003,
request completion after typing `FR-003` in a third feature's plan. Both
appear, labeled by feature and definition text; accepting each one inserts a
reference that go-to-definition resolves to that feature's FR-003.

**Acceptance Scenarios**:

1. **Given** FR-003 defined in the current feature and in feature 001, **When** completion is requested on `FR-003`, **Then** two items are offered: the current feature's first, inserting `FR-003`, then feature 001's, inserting `001:FR-003`.
2. **Given** an id typed only up to its first digits, **When** completion is requested, **Then** every entity of that kind whose id starts with those digits is offered, in every feature that defines one, up to 200 items: each id from every feature before the next id.
3. **Given** a feature number shared by two feature directories, **When** an entity from one of them is picked, **Then** the inserted reference uses its full directory name, so it is not ambiguous.
4. **Given** a document at the top of `specs/`, outside any feature, **When** any item is picked, **Then** the inserted reference is qualified, since a bare id there stops resolving as soon as a second feature defines it.

---

### User Story 2 - Browse a feature's entities (Priority: P1)

A planner who knows which feature they mean types its number or the start of
its directory name followed by `:`, and the editor lists the entities that
feature defines: requirements, criteria, stories, tasks, checklist items and
data-model entities, each with its definition's first line. Typing more of an
id narrows the list.

**Why this priority**: It is the other half of the same lookup and reuses the
same items; together the two stories cover "I know the feature" and "I know
the id".

**Independent Test**: Type `001:` in any feature's document and request
completion: the entities feature 001 defines are listed; after `001:` and then `FR-`, only
its requirements remain; accepting one inserts a reference that resolves to it.

**Acceptance Scenarios**:

1. **Given** the start of a feature's number or directory name, **When** completion is requested, **Then** the matching features are offered as namespaces, each with its title, and accepting one inserts the shortest unambiguous namespace followed by `:`.
2. **Given** a namespace followed by `:`, **When** completion is requested, **Then** that feature's entities are offered, grouped by kind, including its data-model entities.
3. **Given** a namespace and the start of an id, **When** completion is requested, **Then** only that feature's entities whose id starts with the typed text are offered.

---

### User Story 3 - Complete in both editors, only where it helps (Priority: P2)

Completion appears in VS Code and in Neovim's built-in client without extra
setup, and only while the text being typed looks like an id or a feature
prefix, so it does not interrupt prose. Inside a task's story marker in
`tasks.md`, only the feature's own stories are offered, since a marker cannot
name another feature's story.

**Why this priority**: A completion list that pops up on ordinary words gets
turned off; one that needs configuration goes unused.

**Independent Test**: The editor end-to-end tests type an id prefix and a
namespace in each editor and accept an item; typing a sentence of prose
produces no completion list.

**Acceptance Scenarios**:

1. **Given** a sentence of ordinary words, **When** it is typed, **Then** no completion items are offered.
2. **Given** the cursor inside a story marker of a task line, **When** completion is requested, **Then** only the current feature's user stories are offered, inserted in the marker's form.
3. **Given** Neovim set up as the docs describe, **When** an id prefix is typed, **Then** the completion list appears without further configuration.

---

### Edge Cases

- The cursor is in the middle of an existing reference: the item replaces the whole reference, not only the text before the cursor.
- A feature defines the same id twice: it is offered once, marked as having duplicate definitions, so the author sees the problem the `ambiguous` diagnostic reports.
- No feature defines a matching id: no items are offered; features that lack the id are never listed.
- An entity that no qualified reference can name (its feature directory has no number, or shares its number and has capitals in its name) is offered only inside its own feature, where the bare id names it.
- A bare number is offered namespaces only from two digits on, and only when it starts a feature directory name, so numbers in prose stay quiet.
- Data-model entities are named with ordinary capitalized words, so they are offered only after a namespace prefix, never for a bare capitalized word.
- A namespace followed by a partly typed id (`001:` then `FR-`) is read today as a reference to a data-model entity named `FR`, so it gets an `undefined` warning while the author is still typing. Completion must treat it as a namespace plus an id prefix, and the plan decides whether recognition changes too.
- The workspace is still being indexed: completion, like every request, waits until the first scan of the workspace ends, then answers from the full index. Answering during the scan is feature 003's work.
- Documents open with unsaved edits contribute their current text, as for definition and hover.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The server MUST offer completion items for entity references while the text before the cursor matches the start of a reference form that feature 001's grammar recognizes (an id, a partial id, a namespace, or a namespace followed by an id), as narrowed by the prefix rules of [contracts/completion.md](./contracts/completion.md), and MUST offer none elsewhere.
- **FR-002**: For an id or partial id without a namespace, the server MUST offer one item per (feature, entity) pair whose id matches the typed text (research R4), across every feature in the specs root, ordered with the current feature first, then by id, then by feature name.
- **FR-003**: For a namespace or partial namespace, the server MUST offer the matching features; after a complete namespace and `:`, it MUST offer that feature's entities whose id matches any typed id text (research R4).
- **FR-004**: Each item MUST show the entity's id, its feature, and the first line of its definition; its documentation MUST match the hover text for that entity.
- **FR-005**: Accepting an item MUST insert the bare id when the entity belongs to the document's feature, and otherwise the shortest qualified form whose namespace matches exactly one feature (the feature number, or its full directory name when the number is shared).
- **FR-006**: Every inserted reference MUST be a form feature 001's grammar recognizes, and MUST resolve, by feature 001's rules, to the entity of the item that inserted it, with no `undefined`, `undefined-parent` or namespace `ambiguous` diagnostic.
- **FR-007**: Inside a task's story marker in `tasks.md`, the server MUST offer only the current feature's user stories.
- **FR-008**: Data-model entities MUST be offered only after a namespace prefix.
- **FR-009**: An accepted item MUST replace the whole reference under the cursor when the cursor is inside one.
- **FR-010**: The Neovim configuration the docs describe MUST enable completion for the server in its buffers, and the VS Code extension MUST surface it with no extra setting; each editor's end-to-end test MUST accept a completion item.
- **FR-011**: The benchmarks MUST report p50 and p95 latency for completion alongside definition, references, hover and diagnostics.
- **FR-012**: An answer MUST hold at most 200 items: the first 200 in FR-002's order, so a cut list still shows each feature's closest ids. The list stays marked incomplete, so further typing narrows it (research R10).

### Key Entities *(include if feature involves data)*

- **Completion item**: One entity in one feature, offered at the cursor, with the text it inserts, the range it replaces, and the definition text it shows.
- **Insert form**: The reference text an item inserts: a bare id, or a namespace and an id joined by `:`.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On every corpus repository, for every entity, requested on its full id and on its qualified form from one document in each feature and from each document at the top of `specs/`, the entity is offered (on its full id, unless the answer holds 200 items, FR-012), and the reference each offered item inserts resolves to that item's entity: 100% round-trip agreement.
- **SC-002**: p95 latency of completion stays under 10 ms on the largest corpus repository, the budget of definition, references and hover in 001:SC-002.
- **SC-003**: Over a sample of prose lines from the corpus that contain no reference, completion offers no items on at least 99% of word positions.
- **SC-004**: Both editors' end-to-end tests accept a completion item and assert the inserted reference.
- **SC-005**: All of feature 001's tests pass unchanged.

## Assumptions

- Entity kinds offered are those feature 001 defines: requirements (functional and non-functional), success criteria, user stories, tasks, checklist items and data-model entities.
- Features that do not define a matching id are not offered; the `undefined` diagnostic already reports a missing definition.
- Ids are matched with feature 001's value rules, so a typed id with fewer leading zeros still matches (as FR-1 cites FR-001), while typed zeros are read as the padding the feature uses (research R4); inserted ids use the feature's own spelling.
- Completion inserts references only; it does not create definitions, rename entities or edit other files.
- The completion request uses the editor's ordinary completion mechanism; snippets and multi-file edits are out of scope.
