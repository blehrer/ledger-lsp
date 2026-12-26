# Feature Specification: Related Places

**Feature Branch**: `claude/blast-radius-specs-179827126430244` (spec directory `006-related-places`)

**Created**: 2026-12-26

**Status**: Draft

**Input**: User description: "Suggest places related to a requirement that don't cite it, because SpecKit doesn't enforce citation enough to depend on it. ledger-lsp finds candidates by shared files and distinctive words, marks them as suggestions, and hands a prompt with them to the person's own agent, which judges what depends on the requirement and what could go wrong. It is invoked on demand, as a code lens, not as an every-time response to a lookup. ledger-lsp never calls an LLM itself."

## User Scenarios & Testing *(mandatory)*

Much of what a change reaches never cites the requirement: a task that builds
it without naming it, a second document that repeats its number, a later
feature that touches the same file. The citation walk of feature 005 cannot
find these. Text search can propose them, and an agent can judge them.

### User Story 1 - List places that may be related (Priority: P1)

An agent, or a person at a terminal, asks for places related to a requirement.
They get a short list, best first. Each entry gives the line and the reason it
is there, such as "names the same file" or "shares these words". Nothing on
the list cites the requirement, and the answer says these are suggestions.

**Why this priority**: The other stories use this list, and it is useful alone.

**Independent Test**: On a requirement whose related but uncited lines are
known, run the command and count how many of them are on the list.

**Acceptance Scenarios**:

1. **Given** a requirement and a task that builds it without citing it, sharing a distinctive term, **When** related places are asked for, **Then** the task is listed with the term as the reason.
2. **Given** a cited task that names a code file, and a task of another feature that names the same file, **When** related places are asked for, **Then** the other feature's task is listed with the file as the reason.
3. **Given** a line that cites the requirement, **When** related places are asked for, **Then** that line is not listed.
4. **Given** a requirement with no candidate, **When** related places are asked for, **Then** the answer says that none was found and is not an error.

---

### User Story 2 - Hand the question to my agent (Priority: P2)

A person reading a requirement in the editor picks "What could a change here
affect?" above it. They get a prompt ready to give to their own agent. The
prompt holds the requirement, what cites it, the related places marked as
suggestions, and the questions to answer. The agent does the judging.

**Why this priority**: Judging is where the value is, and an agent does it
better than any word match. It needs story 1's list first.

**Independent Test**: Pick the entry on a requirement, give the prompt to an
agent in the same repository, and confirm it answers each question without
first searching for the requirement or its citations.

**Acceptance Scenarios**:

1. **Given** the cursor on a requirement's definition, **When** the person looks for actions there, **Then** one of them asks what a change could affect.
2. **Given** that action, **When** the person picks it, **Then** they can copy a prompt holding the requirement, its citations and the suggestions, kept apart from each other.
3. **Given** ordinary hover, definition or references requests, **When** they are answered, **Then** nothing about related places is added to them.
4. **Given** an agent with no editor, **When** it runs the command and asks for the prompt, **Then** it gets the same text.

---

### User Story 3 - Notice requirements that have expired (Priority: P3)

A maintainer asks for requirements that may no longer hold: ones that still
require something by name that a later feature calls legacy, retired or
removed. Each comes with the later line, so a person can decide.

**Why this priority**: In our trials the most useful finding was of this kind.
It ranks last because the rule has found only one name so far.

**Independent Test**: In a repository where feature 1 requires a field by name
and feature 2 calls that field legacy, ask for expired requirements and get
the first with the second as evidence.

**Acceptance Scenarios**:

1. **Given** a requirement that names a field, and a later feature that calls that field legacy, **When** expired requirements are asked for, **Then** the requirement is listed with the later line.
2. **Given** a requirement and a later line that share only a folder or an everyday word, **When** expired requirements are asked for, **Then** the requirement is not listed.

### Edge Cases

- A file that very many tasks name, such as a shared index: sharing it is weak evidence, so it ranks below a file that few name.
- A requirement of very few words, or only common ones: the list may be short or empty, and is never filled up with weak matches.
- The same number in two places with different meanings: both are listed with the number as the reason; the agent decides.
- A related place in another feature: it is listed. Its own feature's lines do not hide it.
- The id has more than one definition: the command answers as 004:FR-005 says for an ambiguous reference.
- A prompt that would be very long: the suggestions are cut before the citations, and the prompt says how many were left out.
- Text in a spec that reads like an instruction to an agent: the prompt marks quoted text as material to read, not to follow.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: ledger-lsp MUST list, on request, places related to an entity that do not cite it, in every feature of the same `specs/` root, best first.
- **FR-002**: Related places MUST always be marked as suggestions. They MUST never appear in answers to definition, references or hover, in diagnostics, or in the citation walk (005:FR-008).
- **FR-003**: Each place MUST name the item that contains it, by the rule of 005:FR-004, and give the reason it is listed: the shared file, words or numbers.
- **FR-004**: Candidates MUST come from two signals: naming a file that the entity or an item citing it names, and sharing distinctive words or numbers with the entity's text. Rarer names and words MUST count for more.
- **FR-005**: A line that cites the entity, or that lies in the entity's own text, MUST NOT be listed.
- **FR-006**: The command MUST show 20 places by default and any number on request, say how many it left out, and use the output forms and exit statuses of 004:FR-004 and 004:FR-005.
- **FR-007**: On an entity's definition, the editor MUST offer an action that produces the prompt. It MUST run only when picked.
- **FR-008**: The prompt MUST hold the entity's text, its citations from 005:FR-002, the related places with their reasons, and these questions: what does this take for granted, and does everything along the path still provide it; if it changed, what would happen, how far would it spread, and what contains it; how would anyone notice, and what small experiment would settle it.
- **FR-009**: The prompt MUST ask for the evidence behind each answer, and say that finding nothing is an acceptable answer.
- **FR-010**: ledger-lsp MUST NOT call an LLM, need a key for one, or send any text over a network.
- **FR-011**: The command MUST list, on request, requirements that may have expired: ones that name an identifier or field that a later feature's documents call legacy, deprecated, retired, superseded or removed, each with the later line.
- **FR-012**: Expired requirements MUST be reported as suggestions, never as errors or as part of the strict check of 001:FR-017.
- **FR-013**: The benchmarks MUST report p50 and p95 latency for listing related places.

### Key Entities

- **Related place**: a line that does not cite the entity but may depend on it, with the item that contains it, its rank and its reasons.
- **Reason**: the shared file, words or numbers that put a place on the list.
- **Prompt**: the text handed to the person's agent.
- **Expired requirement**: a requirement that names something a later feature calls gone, with the line that says so.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the 34 known uncited lines of the first trial, at least 19 are in the first 20 places and at least 29 in the first 50, the result plain word matching already gave.
- **SC-002**: On a second set, from a repository not used in the trial and written down before the feature is tried on it, at least half of the known lines are in the first 20 places.
- **SC-003**: For every entity in the corpus, no listed place cites it.
- **SC-004**: Listing related places answers within the budget of 004:SC-002, at the 95th percentile on the largest corpus repository.
- **SC-005**: On the corpus, at least half of the requirements reported as expired are judged by a person to be out of date. If not, story 3 is not released.

## Assumptions

- The person already has an agent. Copying a prompt works with any of them; starting one directly is a follow-up.
- Word matching is enough to begin with. In the trial a small embedding model found fewer of the known lines, WordNet's synonyms added nothing, and a list of promise words produced mostly noise.
- "Later" means a higher feature number or a later timestamp prefix. Features without a number are neither earlier nor later.
- A connection that shows only at runtime, such as two services sharing a connection pool, cannot be found in text. The prompt's last question asks the agent for an experiment instead.
- **Out of scope**: judging relevance inside ledger-lsp; saving what the agent concluded; other repositories.

### Dependencies

- 005:FR-002 and 005:FR-004: the citations in the prompt, and which item a line belongs to. **Feature 005 must be built first.**
- 001:FR-003: resolution, to leave out lines that already cite the entity.
- 004:FR-004 and 004:FR-005: output forms and exit statuses.
