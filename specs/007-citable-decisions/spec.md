# Feature Specification: Citable Decisions

**Feature Branch**: `claude/blast-radius-specs-179827126430244` (spec directory `007-citable-decisions`)

**Created**: 2026-12-26

**Status**: Draft

## Clarifications

### Session 2026-12-26

- Q: Do assumptions and promises belong only to decisions? → A: No. A requirement, success criterion or data-model entity is already a promise that others can rely on, and a spec's Assumptions section already lists what a feature takes for granted. Both take part, with nothing new to write.

**Input**: User description: "Blast radius can be local to architecture choices: a serial design conflicts with an async message bus somewhere in the service graph, or a translator between two formats misses nested objects because nobody knew where to look. What these share is a promise one place makes and another place relies on. Treat a decision as something you can point to, along with what it assumes and what it promises, and show what backs each assumption: tested, declared, claimed, guessed or expired. No percentage score."

## User Scenarios & Testing *(mandatory)*

SpecKit's plan step records design choices in `research.md`, as a decision,
its rationale and the alternatives. Nothing can point to one in a way tools
understand. Two choices can each be right and still conflict, because one
relies on something the other never promised, and neither text says so.

### User Story 1 - Point to a decision (Priority: P1)

A developer writes a decision's id in a task, a plan or a code comment. It
behaves like any other id: hover shows the decision, definition opens
it, references lists what cites it, and the citation walk passes through it.

**Why this priority**: Nothing can be said about a decision until it can be
named. It is useful alone, and this repository already writes such ids.

**Independent Test**: In a feature whose research numbers its decisions, cite
one from another feature's plan, and hover, open and list references for it.

**Acceptance Scenarios**:

1. **Given** a numbered decision and a citation of it in the same feature, **When** hover, definition or references is asked for, **Then** the answer has the form it has for any other entity.
2. **Given** a decision cited from another feature with its feature's number, **When** definition is asked for, **Then** that feature's decision opens.
3. **Given** a feature that numbers no decisions, **When** its text contains something shaped like a decision id, **Then** it is plain text, with no reference and no diagnostic.
4. **Given** a decision cited by a task, **When** a citation walk starts at the decision, **Then** the task is listed (005:FR-002).

---

### User Story 2 - Say what a decision assumes and promises (Priority: P2)

Under a decision, its author adds what it takes for granted and what others
may rely on, each as one plain line. An assumption can cite whatever makes the
promise it leans on: a decision, a requirement, a success criterion or a
data-model entity. The entries a spec already has under Assumptions count too,
with no change to how they are written. An agent can draft these lines from the
existing text, marked as its guesses, for a person to confirm.

**Why this priority**: This is the information that is missing today, but it
asks people to write something new, so it follows the part that asks nothing.

**Independent Test**: Give one decision an assumption that cites a second
decision's promise. From the second decision, list what relies on it.

**Acceptance Scenarios**:

1. **Given** a decision that promises something and another whose assumption cites it, **When** references are asked for on the first, **Then** the assumption is listed as relying on it.
2. **Given** an assumption that cites something undefined, **When** diagnostics are published, **Then** it is reported as any undefined reference is (001:FR-007).
3. **Given** a spec whose Assumptions section has an entry that cites a requirement of another feature, **When** the feature's assumptions are asked for, **Then** the entry is one of them and rests on that requirement.
4. **Given** a decision with neither line, **When** the feature is checked, **Then** nothing is reported: both lines are optional.

---

### User Story 3 - See what backs each assumption (Priority: P3)

Before a change, a reviewer asks for a feature's assumptions. Each shows what
backs it: tested, declared by the side that provides it, only claimed by the
side that relies on it, guessed by an agent, or expired. The weakest come
first, so the reviewer knows where to look.

**Why this priority**: It turns the written lines into something to act on,
and needs them to exist.

**Independent Test**: Write one assumption of each kind in a feature, ask for
the list, and confirm each has its label and the evidence behind it.

**Acceptance Scenarios**:

1. **Given** an assumption that names a test, **When** the list is asked for, **Then** it is labelled tested, with the test's location.
2. **Given** an assumption that cites a decision's promise, a requirement, a success criterion or a data-model entity, and names no test, **When** the list is asked for, **Then** it is labelled declared, with the promise.
3. **Given** an assumption that names nothing, **When** the list is asked for, **Then** it is labelled claimed, or guessed when it is marked as an agent's.
4. **Given** an assumption whose promise changed after the assumption was last checked, **When** the list is asked for, **Then** it says so beside the label.

### Edge Cases

- Research written without numbers: its decisions cannot be cited. In one large project that is 342 of 459. The server invents no ids, because they would shift when a decision is added.
- Two decisions with the same number in one feature: citing it is ambiguous, as for any entity (001:FR-009).
- A decision that later text replaces: its id still resolves, and an assumption resting on it is a candidate for expired.
- An assumption that names a test file that no longer exists: it is not tested; the missing file is reported.
- An assumption about something outside the repository, such as another team's service: it can name its evidence in words, and counts as claimed until a test or a promise in the repository backs it.
- An assumption that names both a test and a promise: tested wins, and both are shown.
- Letters and digits that look like a decision id but are a product's name, in a feature that does number its decisions: only defined numbers resolve, and the rest are not reported as errors.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The server MUST recognize a numbered decision in a feature's `research.md` as an entity. The grammar of 001:FR-001 MUST gain a production for it before any code does.
- **FR-002**: The accepted form of a decision's id MUST be [NEEDS CLARIFICATION: only the letter R and a number, as this repository writes them, or also the other forms found in the wild: the letter D and a number, or the word Decision and a number?]
- **FR-003**: A decision MUST be citable by its bare id inside its feature and by its qualified id anywhere, and definition, references, hover, completion and command-line queries MUST treat it as they treat any other entity.
- **FR-004**: A bare decision id MUST count as a reference only in a feature that defines numbered decisions, and one that matches no decision MUST be reported at most as a hint.
- **FR-005**: The citation walk MUST pass through decisions (005:FR-007), and a decision MUST be a valid start for related places (006:FR-001).
- **FR-006**: A decision MAY list what it assumes and what it promises, each entry on its own line in the decision's section. The server MUST recognize the entries and MUST NOT require them. Each entry under a spec's Assumptions heading MUST also count as an assumption, of the whole feature.
- **FR-007**: An assumption MUST be able to cite the entity whose promise it relies on, of any kind that states what holds: a decision, a requirement, a success criterion or a data-model entity, and to name a test or other file as evidence.
- **FR-008**: An assumption drafted by an agent MUST be marked as a guess in the text until a person removes the mark.
- **FR-009**: On request, the command MUST list a feature's assumptions with one label each, worked out from what the assumption names and never written by hand: *guessed* while it is marked as a guess, whatever it names; otherwise *tested* when it names a test that exists, *declared* when it cites a promise (FR-007), and *claimed* when it does neither.
- **FR-010**: An assumption that rests on something reported under 006:FR-011 MUST be labelled *expired*, whatever else backs it, with the later line as evidence.
- **FR-011**: The list MUST be ordered weakest first: expired, guessed, claimed, declared, tested. It MUST NOT give a percentage or a score.
- **FR-012**: The list MUST say when a promise or a named test changed after the assumption was last checked. That moment is known from [NEEDS CLARIFICATION: the repository's history of the two lines, which needs nothing written but counts any edit as a check, or a date the author writes, which is exact but can be forgotten?]
- **FR-013**: The prompt of 006:FR-008 MUST include the assumptions that rest on the entity, with their labels.
- **FR-014**: Labels MUST NOT be diagnostics, and MUST NOT affect the strict check of 001:FR-017.

### Key Entities

- **Decision**: a design choice recorded in a feature's `research.md`, with a number, a title, and optionally what it assumes and promises.
- **Assumption**: one line on what a decision or a whole feature takes for granted, with what it cites or names as evidence.
- **Promise**: what others may rely on: a line under a decision, or a requirement, success criterion or data-model entity itself.
- **Label**: what backs an assumption: tested, declared, claimed, guessed or expired.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every numbered decision in this repository's own specs, and every citation of one, resolves.
- **SC-002**: On the corpus, recognizing decisions adds no diagnostic at warning or error level, and a hand-checked sample of at least 50 recognized citations holds at least 49 real ones.
- **SC-003**: On a hand-labelled set with at least three assumptions of each kind, every label matches.
- **SC-004**: In a trial on two features their reader does not know, a person finds at least one assumption worth acting on in the first five listed.
- **SC-005**: Decision queries keep the latency budgets of 001:SC-002 and 004:SC-002.

## Assumptions

- `research.md` is where decisions live, because SpecKit's plan step writes them there. Decisions recorded elsewhere, such as separate decision records, are a follow-up.
- Numbering decisions is a habit projects can adopt. SpecKit's templates don't ask for it, and this feature doesn't change them.
- A trial on one feature of another project found ten assumptions: two tested, one declared, four only claimed, and three that later features had overturned. That is one feature read by one reader.
- Whether two promises conflict is for the person's agent to judge, through the prompt of feature 006. Tests with word lists could not do it.
- **Out of scope**: reading assumptions out of prose elsewhere in a document; ledger-lsp calling an LLM; decisions, assumptions and promises in other repositories. The last needs a name for each repository and a shared list of promises, and gets its own spec once this one has been used.

### Dependencies

- 001:FR-001, 001:FR-003, 001:FR-007 and 001:FR-009: grammar, resolution and diagnostics, which decisions join.
- 005:FR-002 and 005:FR-007: the walk that passes through decisions. **Feature 005 must be built first.**
- 006:FR-001, 006:FR-008 and 006:FR-011: related places, the prompt, and the evidence for *expired*. Stories 1 and 2 need only feature 005; FR-010 and FR-013 wait for feature 006.
