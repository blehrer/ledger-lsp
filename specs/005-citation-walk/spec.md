# Feature Specification: Citation Walk

**Feature Branch**: `claude/blast-radius-specs-179827126430244` (spec directory `005-citation-walk`)

**Created**: 2026-12-26

**Status**: Draft

## Clarifications

### Session 2026-12-26

- Q: Can only a requirement start a walk? → A: No. Every kind of thing a SpecKit repository defines can: a whole feature, user stories, functional and non-functional requirements, success criteria, tasks, checklist items and data-model entities, and decisions once feature 007 adds them.
- Q: A bare id in code can match many features. Does it count as leaning on each of them? → A: For a single entity yes, as find-references does, marked as ambiguous. For a whole feature no: on the largest corpus repository it would give a typical feature 92 citing items, none of them real (planning, 2026-12-26).
- Q: Where can a walk start when the cursor is on plain text? → A: At the item whose text it is in. Without this, Neovim and agents have to find the id by hand after every step.

**Input**: User description: "From one requirement, follow citations hop by hop: what cites it, what cites that, and the other way round. It needs no new syntax and no LLM. People do it in the editor through its call hierarchy; agents do it with a command. It is the first of several separate features about the blast radius of a change, each citing what it depends on in the others."

## User Scenarios & Testing *(mandatory)*

Before changing anything a spec defines, a person wants to know what the
change could reach. That may be a requirement, but it may as well be a story
to drop, a task to split, an entity to rename or a whole feature to replace.
Find-references (001:FR-005) answers one step: a list of lines that cite the
thing. It does not say which task, requirement or test each line belongs to,
and it stops there. The next step starts again by hand. For a whole feature
there is no such list at all.

What a walk answers from each kind of start:

| Start | What cites it | What it cites |
| --- | --- | --- |
| Feature | Items of other features that cite anything in it | Things in other features that its documents cite |
| User story | The tasks that carry its marker, and what else names it | What its text and scenarios name |
| Requirement or success criterion | Tasks, tests and other requirements that cite it | What its text names |
| Task | Tasks and notes that name it | Its story, and the requirements it cites |
| Checklist item | What names it | What it checks |
| Data-model entity | What names it | What its section names |

### User Story 1 - Follow what cites a thing (Priority: P1)

A developer about to change a requirement, a story, a task or an entity asks
for everything that cites it.
They see each citing item by name: a task, another requirement, a success
criterion, a section of the plan, a test file. They open one of those items and
see what cites it in turn, for as many steps as they like.

**Why this priority**: It is the question asked before a change, and the
smallest piece that is useful alone.

**Independent Test**: In a workspace where a requirement is cited by a second
feature's requirement, which is cited by a task, start at the first
requirement and reach the task in two steps, without typing an id.

**Acceptance Scenarios**:

1. **Given** a requirement cited in a task, **When** the developer asks what cites the requirement, **Then** the task is listed by its id, its feature and its text, with the line of the citation.
2. **Given** a listed item that is cited itself, **When** the developer opens it, **Then** what cites that item is listed the same way.
3. **Given** a requirement cited in a paragraph that belongs to no entity, **When** the developer asks what cites it, **Then** the paragraph's document and nearest heading are listed, and the walk ends there.
4. **Given** a requirement cited in a comment of a code file, **When** the developer asks what cites it, **Then** the code file is listed, and the walk ends there.
5. **Given** an item nothing cites, **When** the developer asks what cites it, **Then** the answer is empty and is not an error.
6. **Given** a user story, **When** the developer asks what cites it, **Then** the tasks that carry its marker are listed.
7. **Given** a task that later tasks name, **When** the developer asks what cites it, **Then** those tasks are listed.
8. **Given** a data-model entity named in requirements, **When** the developer asks what cites it, **Then** those requirements are listed.

---

### User Story 2 - Follow what a thing cites (Priority: P2)

A reviewer reading a requirement, a story or a task asks what it cites: the
requirements, stories and entities its own text names. They follow those the
same way, to see what it rests on.

**Why this priority**: The same walk in the other direction. It explains what
an item depends on, but the question before a change is story 1's.

**Independent Test**: From a task whose text cites two requirements, ask what
it cites and get exactly those two; open one and get what its text cites.

**Acceptance Scenarios**:

1. **Given** a task citing two requirements and carrying a story marker, **When** the reviewer asks what it cites, **Then** both requirements and the story are listed.
2. **Given** a requirement that continues over several lines, **When** the reviewer asks what it cites, **Then** citations on every one of those lines are listed.

---

### User Story 3 - Walk from a whole feature (Priority: P2)

A maintainer thinking of replacing or dropping a feature asks what in the
other features leans on it, and what it leans on in them. They see each
citing item beside the thing in the feature that it cites, and can carry on
from either.

**Why this priority**: Features depend on each other through single
citations spread over many files, and nothing gathers them today.

**Independent Test**: In a workspace where two features cite different
requirements of a third, start at the third feature and get both citing items,
each with the requirement it cites, and nothing from the third feature itself.

**Acceptance Scenarios**:

1. **Given** a feature whose requirements two other features cite, **When** the maintainer asks what cites the feature, **Then** every citing item outside it is listed with what it cites.
2. **Given** a feature whose spec cites requirements of two others, **When** the maintainer asks what the feature cites, **Then** those requirements are listed under their features.
3. **Given** citations between two items of the same feature, **When** the walk starts at that feature, **Then** they are left out.

---

### User Story 4 - Walk from the command line (Priority: P2)

An agent asks one command for the walk from an id, in either direction, to a
number of steps it chooses. It gets one answer that shows how each item was
reached, instead of a request per step.

**Why this priority**: Agents have no editor to click through, and one command
costs them less than many. The person's agent is also what later features
build on.

**Independent Test**: Run the command on a requirement with a two-step chain
and compare its items with those the editor shows step by step.

**Acceptance Scenarios**:

1. **Given** an id and a number of steps, **When** the agent runs the command, **Then** every item within that many steps is listed with its step and the item it was reached from.
2. **Given** items that cite each other in a circle, **When** the agent asks for more steps than the circle has, **Then** each item is listed once and the command ends.
3. **Given** a request for structured output, **When** the agent runs the command, **Then** it gets the same items as machine-readable data with a documented shape.

### Edge Cases

- An item cites the requirement several times: it is listed once, with every citing line.
- An item cites itself: it is not listed as reaching itself.
- The start is an id with more than one definition: each definition is offered as a start, as 001:FR-004 offers each for definition.
- The start is a namespace, such as the number before the colon in a qualified reference, or the title of a feature's spec: the walk starts at that feature.
- A namespace that matches more than one feature: each is offered as a start.
- The cursor is on plain text inside an entity's definition text: the walk starts at that entity.
- The start is text that is no reference and in no entity's text: there is nothing to walk, and the answer is empty.
- A citation that matches more than one definition, such as a bare id in code: the items it leads to are listed after the certain ones and marked as ambiguous.
- A range such as the ones 001:FR-005 describes cites every id it covers, so it counts in both directions.
- A story is cited by the markers of its tasks: those tasks are listed as citing it.
- A requirement cited by hundreds of items: all are listed in the editor. The command says how many there are and how many it shows.
- A citation inside a user story's text belongs to that story, up to the next heading of the same or a higher level.
- While the first index is still running, the walk answers from what is indexed so far, as 003:FR-015 requires of every request.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: From a reference or a definition of any entity that 001:FR-001 recognizes, whatever its kind, a person MUST be able to ask in the editor what cites that entity and what that entity cites, through the editor's own call hierarchy. Elsewhere in an entity's definition text, the start MUST be that entity.
- **FR-002**: "What cites it" MUST hold exactly the citations that find-references gives for the entity under 001:FR-005 and 003:FR-006, each placed under the item that contains it.
- **FR-003**: "What it cites" MUST hold every entity that a reference in the item's own text resolves to, by the rules of 001:FR-003.
- **FR-004**: The item that contains a citation MUST be the innermost entity whose definition text covers it: a list-item entity's text includes its continuation lines, and a heading entity's text runs to the next heading of the same or a higher level.
- **FR-005**: A citation in no entity's text MUST be shown under its nearest heading and document, and one in a code file under the file. These items end the walk.
- **FR-006**: The name of each item MUST be enough to identify it alone: the id qualified by its feature, and the start of its text. Some clients show an agent only the name.
- **FR-007**: Every listed entity MUST be usable as the start of the next step, in either direction, with no limit on the number of steps.
- **FR-008**: The walk MUST hold only citations. A place that is related but does not cite MUST never appear in it; feature 006 lists those separately (006:FR-002).
- **FR-009**: The command line MUST offer the same walk to a chosen number of steps, one by default, in the output forms and with the exit statuses of 004:FR-004 and 004:FR-005, and accept a reference as 004:FR-003 does.
- **FR-010**: The command MUST list each item once, at the fewest steps from the start, and MUST say when it leaves items out.
- **FR-011**: Each editor's end-to-end test MUST walk two steps from a requirement and one step from a feature, and the docs MUST show how to start a walk in each editor.
- **FR-012**: The benchmarks MUST report p50 and p95 latency for one step of the walk in each direction, from an entity and from a feature.
- **FR-013**: A whole feature MUST be a valid start, from a qualified reference's namespace, from the title of its spec, and by number or name on the command line. What cites it MUST be every item outside the feature that cites an entity in it. What it cites MUST be every entity outside it that its files cite. A citation that matches entities of more than one feature MUST be left out of a feature's walk. Each listed item MUST name the entity inside the feature that the citation joins it to.
- **FR-014**: An entity kind that a later feature adds to the grammar MUST join the walk without a change to this specification, in both directions.

### Key Entities

- **Item**: a node of the walk: an entity of any kind, a whole feature as the start, or the heading, document or code file that holds a citation outside any entity.
- **Step**: one move from an item to the items that cite it, or to the items it cites.
- **Walk**: the items reached from one start in one direction, each with its number of steps and the item it was reached from.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For every entity in the corpus, the citations under one step of "what cites it" are the same set that find-references gives, with none missing and none added, apart from an item's citations of itself.
- **SC-002**: For every pair of entities in the corpus, one is listed as citing the other exactly when the other is listed as cited by it.
- **SC-003**: One step answers within the budget 001:SC-002 sets for references, at the 95th percentile on the largest corpus repository.
- **SC-004**: On a hand-checked sample of at least 50 corpus citations, the containing item is right for at least 98%.
- **SC-005**: A person or an agent finds an item two citations away without typing a second id.
- **SC-006**: One test per kind of start in the table above, features included, gives the items the table names.

## Assumptions

- The walk is only as complete as the citations. In one large project we measured, 33% of functional requirements are cited in their feature's task list, so an empty walk does not mean that nothing depends on the start. The docs say so, and feature 006 covers part of the gap.
- The call hierarchy is the right surface: VS Code and Neovim have it built in, and Claude Code's language server client asks for it.
- Prose that mentions a feature without citing anything in it, such as "feature 002", is not a reference in the grammar of 001:FR-002, so the walk leaves it out.
- **Out of scope**: judging whether a citing item is really affected; walking code that calls other code; other repositories.

### Dependencies

- 001:FR-003 and 001:FR-005: resolution, and the set of references that the walk groups.
- 003:FR-006: citations in code files.
- 004:FR-003, 004:FR-004 and 004:FR-005: how a command takes a reference and answers.
- Nothing here depends on features 006 or 007, so this feature can be built first.
