# Feature Specification: GFM Block Structure

**Feature Branch**: `claude/practical-goodall-c1t0zq` (spec directory `002-gfm-block-structure`)

**Created**: 2026-12-19

**Status**: Draft

**Input**: User description: "GFM block structure as the base of the reference grammar. Today ledger-lsp recognizes Markdown structure (fences, headings, list items) with its own line-by-line grammar in specs/001-ledger-lsp/contracts/grammar/common.bnf, which disagrees with how GitHub renders the same files in places (a fix for inline triple backticks already landed). Make GitHub Flavored Markdown (a pinned CommonMark/GFM spec version) decide block structure: fenced code, indented code, HTML blocks, block quotes, lists and their continuation lines, ATX and setext headings, tables. The Spec Kit layer (entity ids, definitions, qualified references, task and story markers, namespacing) stays in BNF and applies to the text of the blocks GFM yields. Goal: if GitHub shows text as code, ledger-lsp treats it as code; if GitHub shows a list item or heading, ledger-lsp sees the same one. Decide whether references inside inline code spans and non-mermaid code still count (today they do). Constraints: keep p50/p95 within the 001 benchmark budget; keep the corpus snapshots stable except for intended changes, each reviewed; amend constitution principle I (The Grammar Is the Contract) so the contract is GFM for blocks plus the BNF for the Spec Kit layer; no change to the reference syntax users write."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Definitions match what GitHub renders (Priority: P1)

A spec author writes `- **FR-004**: …` as a list item, or `## FR-004 …` as a
heading, and reviewers read the spec on GitHub. ledger-lsp defines FR-004
exactly when GitHub shows that line as a list item or heading. Text that GitHub
shows as code (a fenced block, an indented block, a fence nested in a list
item) never defines an entity, and Markdown that only looks like a fence or a
list to a line-by-line reader does not hide or invent definitions.

**Why this priority**: A definition the server misses produces `undefined`
warnings on every citation; one it invents hides real mistakes. Both erode
trust in every other feature, and `check --strict` turns them into CI failures.

**Independent Test**: Index a fixture set where each case renders differently
on GitHub than a line-by-line reading suggests (an indented code block holding
`- **FR-001**: …`, a fence inside a list item, a paragraph continuation that
looks like a list item, a setext heading). Definitions match the rendered
structure.

**Acceptance Scenarios**:

1. **Given** a line `- **FR-001**: Example` indented four spaces after a blank line (an indented code block), **When** the spec is indexed, **Then** FR-001 is not defined by it.
2. **Given** a fenced code block nested inside a list item, **When** the spec is indexed, **Then** its lines define nothing, and definitions after the block are found.
3. **Given** `FR-002 Title` followed by a line of `=` or `-` (a setext heading), **When** the spec is indexed, **Then** FR-002 is defined, as it is for `## FR-002 Title`.
4. **Given** a definition list item whose text wraps onto continuation lines, **When** a reader hovers a citation of it, **Then** the hover shows the whole item text, not only its first line.

---

### User Story 2 - Citations keep working wherever readers see them (Priority: P1)

A planner cites `FR-007` in prose, in a table cell, inside inline code
(`` `FR-007` ``), in a quoted passage, or in a non-mermaid code block. Each
citation still navigates, still appears in "find references", and is still
checked by diagnostics, exactly as in feature 001. Mermaid diagrams stay
ignored. Text GitHub does not show at all (HTML comments) is not checked.

**Why this priority**: Moving to GFM must not regress navigation. The corpus
has 202 lines that cite ids in inline code and 413 that cite them in tables.

**Independent Test**: Run the 001 stdio end-to-end tests and the corpus eval
unchanged; every citation they assert still resolves at the same positions.

**Acceptance Scenarios**:

1. **Given** `` `FR-001` `` in inline code, **When** go-to-definition is invoked on it, **Then** the server jumps to FR-001's definition.
2. **Given** a citation in a table cell, a block quote, or a non-mermaid fenced block, **When** references of its entity are requested, **Then** the citation is listed with its exact source range.
3. **Given** an HTML comment that cites an id the feature does not define, **When** diagnostics are computed, **Then** no diagnostic is reported for it.
4. **Given** a citation inside a ```` ```mermaid ```` block, **When** diagnostics are computed, **Then** it is ignored, as in 001.

---

### User Story 3 - Maintainers change recognition against one contract (Priority: P2)

A maintainer adding a new entity form reads one contract: the pinned GFM spec
decides blocks, and the Spec Kit BNF decides what inside a block defines or
cites an entity. The grammar coverage test still ties every BNF production to
parser code, and every corpus snapshot change from this feature is listed and
explained.

**Why this priority**: The constitution makes the grammar the contract; this
feature changes what the contract is, so maintainers need it stated before
any code changes.

**Independent Test**: Review the amended constitution principle I, the grammar
README and the BNF files; the coverage test passes; the snapshot diff for this
feature has a reviewed explanation per changed line.

**Acceptance Scenarios**:

1. **Given** the amended grammar directory, **When** a maintainer looks up how a fence is recognized, **Then** it points to the pinned GFM spec section rather than a BNF production.
2. **Given** a BNF production with no parser code, **When** the test suite runs, **Then** the grammar coverage test fails, as in 001.

---

### Edge Cases

- A fence opened inside a list item or block quote and never closed ends where its container ends, as in GFM, not at the end of the file.
- A line of `---` after a paragraph is a setext heading in GFM, not a thematic break; a bold definition paragraph followed by `---` becomes a heading definition with the same id.
- A list item that is a lazy continuation of the previous paragraph does not start a new definition.
- Tab characters and container markers (`>`, list indentation) before a reference do not shift its reported range: ranges are positions in the source text.
- An unterminated HTML comment hides text to the end of its HTML block, as GitHub does.
- Windows line endings and a missing final newline behave as in 001.
- A document that is not valid Markdown in any meaningful sense (binary-like or huge) is still indexed without error, within the latency budget.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The server MUST decide block structure (paragraphs, ATX and setext headings, list items and their continuation lines, block quotes, fenced and indented code, HTML blocks, tables, thematic breaks) as a pinned version of the GitHub Flavored Markdown specification defines it.
- **FR-002**: The server MUST recognize entity definitions only in the blocks that feature 001's grammars name for them (list items, headings, bold-led paragraphs, task and checklist items, data-model headings), as GFM identifies those blocks, and never in code blocks, HTML blocks or block quotes.
- **FR-003**: The server MUST recognize references in the text of every block except mermaid code blocks and HTML comments, including inline code spans, table cells, block quotes and non-mermaid code blocks.
- **FR-004**: The server MUST report every definition and reference with its range in the source document, in the same position encoding as feature 001, whatever container markers precede it.
- **FR-005**: A definition's hover text MUST be the text of its whole block (for a list item, the item's first paragraph including continuation lines), not only its first source line.
- **FR-006**: The reference syntax authors write MUST NOT change: every reference form and entity id that feature 001 recognizes is recognized the same way outside the cases FR-001 to FR-003 change.
- **FR-007**: The grammar contract MUST state the pinned GFM version, which Spec Kit productions apply in which blocks, and the decisions in FR-002 and FR-003; the 001 grammar coverage test MUST keep every remaining BNF production tied to parser code.
- **FR-008**: The project MUST amend constitution principle I so that the contract is the pinned GFM specification for block structure plus the BNF for the Spec Kit layer.
- **FR-009**: Every corpus snapshot change this feature causes MUST be listed with the GFM rule or requirement that explains it, and reviewed before it is accepted.

### Key Entities *(include if feature involves data)*

- **Block**: A unit of document structure as GFM defines it (paragraph, heading, list item, code block, HTML block, block quote, table), with its source range and its text.
- **Definition site**: A block whose kind and text match a Spec Kit production that defines an entity.
- **Citation site**: Any span of block text, outside the excluded blocks, that matches a reference production.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For every fixture in a GFM conformance set built for this feature (at least one case per block kind in FR-001), the definitions and references found match what GitHub's rendering shows: 100% agreement.
- **SC-002**: p95 latency of definition, references and hover stays under 10 ms, and of a diagnostics refresh after an edit under 50 ms, on the largest corpus repository (001:SC-002), and no operation's p95 grows by more than 50% over feature 001's published numbers.
- **SC-003**: All of feature 001's stdio end-to-end, editor end-to-end and corpus expectation tests pass without changes to their assertions.
- **SC-004**: Every changed corpus snapshot line is explained in the review notes; unexplained changes: zero.
- **SC-005**: `ledger-lsp check --strict` still passes on this repository's own specs.

## Assumptions

- The pinned version is the GitHub Flavored Markdown Spec 0.29-gfm (GitHub's published spec), with CommonMark 0.31.2 behavior where the plan finds the two differ and GitHub's rendering follows the newer one; the plan records the choice and any known deviations of the chosen parser.
- References inside inline code and non-mermaid code keep counting (decided for this feature): authors quote ids in code, the corpus does this on 202 lines, and dropping them would regress 001. Code never defines.
- Block quotes cite and never define: a quoted `- **FR-001**: …` is usually a quote from another spec. The corpus has 2 such lines.
- HTML comments are hidden from readers on GitHub, so ids inside them are ignored; the corpus has none today, but Spec Kit templates use comments for author guidance.
- GitHub's sanitizing of raw HTML (which tags it strips) is out of scope; raw HTML blocks other than comments keep their references.
- GFM extensions beyond tables and task list items (autolinks, strikethrough, footnotes) do not change block structure and need no special handling.
- The language server protocol surface (capabilities, diagnostics codes, the `check` output format) is unchanged.
