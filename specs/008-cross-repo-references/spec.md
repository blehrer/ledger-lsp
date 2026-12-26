# Feature Specification: References Across Repositories

**Feature Branch**: `claude/spec-cross-repo-1798326000` (spec directory `008-cross-repo-references`)

**Created**: 2026-12-26

**Status**: Draft

**Input**: User description: "Do we already have cross-repo reference? Seems implicit here." and "We should spec that next." It follows from the talk on what a change can reach: what one service promises, another one relies on, and the two often live in different repositories.

## User Scenarios & Testing *(mandatory)*

A reference today stops at the edge of its `specs/` root. When a feature in
one repository relies on a requirement in another, the author can only say so
in prose, and no tool can follow it or notice when it breaks.

In the examples, `web` is the repository being read and `platform` is the one
it relies on. `platform/002:FR-003` means requirement 3 of feature 002 in
`platform`.

### User Story 1 - Cite another repository's entity and follow it (Priority: P1)

An author in `web` lists `platform` as a repository it relies on, and writes
`platform/002:FR-003` in a spec, a task or a code comment. With both
repositories checked out, go to definition opens the requirement in
`platform`, and hover shows its text and which repository it comes from.

**Why this priority**: Everything else needs a way to write the reference and
resolve it. It is useful alone.

**Independent Test**: Put two repositories side by side, list one in the
other, write one reference, and follow it from an editor and a terminal.

**Acceptance Scenarios**:

1. **Given** `platform` listed in `web` and checked out beside it, **When** definition is asked for on `platform/002:FR-003` in `web`, **Then** the requirement in `platform` opens.
2. **Given** the same reference, **When** hover is asked for, **Then** it shows the requirement's text, its feature, and that it comes from `platform`.
3. **Given** `platform/` typed in a document of `web`, **When** completion is asked for, **Then** it offers that repository's features, and after one is chosen, its entities.
4. **Given** the reference in a code comment of `web`, **When** definition is asked for, **Then** the answer is the same.
5. **Given** the same words in a repository that lists no `platform`, **When** the document is read, **Then** they are plain text, as they are today.
6. **Given** an agent in `web`, **When** it asks the command for `platform/002:FR-003`, **Then** it gets the same definition.

---

### User Story 2 - Know when a reference has broken (Priority: P1)

The requirement in `platform` is removed or renumbered. Whoever next opens or
checks `web` with a current checkout of `platform` sees that the reference is
undefined. Someone without `platform` on their machine sees no error, only a
quiet note that it could not be checked.

**Why this priority**: A reference that nobody checks is no better than prose.
False errors on machines without the other checkout would make people turn the
check off.

**Independent Test**: Break a reference by editing the other repository, and
run the check with and without that repository on the machine.

**Acceptance Scenarios**:

1. **Given** `platform` is checked out and has no such requirement, **When** `web` is checked, **Then** the reference is reported as undefined, as a local one would be.
2. **Given** `platform` is not on this machine, **When** a document of `web` is opened, **Then** the reference carries a note that says `platform` was not found and where it was looked for, and nothing is reported as an error or warning.
3. **Given** the same machine, **When** the strict check runs, **Then** it passes, and says how many references it could not check.
4. **Given** a build that does fetch `platform`, **When** the strict check is told that every listed repository must be there, **Then** a missing one fails it.

---

### User Story 3 - See who relies on me (Priority: P2)

Before changing a requirement, a maintainer of `platform` asks what cites it.
`platform` lists `web` too, so the answer holds the citations in `web` beside
its own. The citation walk goes on from there, and back.

**Why this priority**: This is the question the feature exists for: what a
change here reaches elsewhere. It needs story 1.

**Independent Test**: From a requirement that two other repositories cite, ask
for references, and take two steps of the walk into one of them.

**Acceptance Scenarios**:

1. **Given** `web` listed in `platform`, and a task in `web` that cites `platform/002:FR-003`, **When** references are asked for on that requirement in `platform`, **Then** the task is listed, and so is every citation in `platform`.
2. **Given** the same requirement, **When** the walk asks what cites it, **Then** the task is named with its repository, and the next step from it lists what cites it in `web`.
3. **Given** `web` calls the repository `platform` and a third repository calls it `core`, **When** references are asked for, **Then** the citations of both are listed: what counts is the repository meant, not the name used.
4. **Given** a listed repository that is not on this machine, **When** the command answers, **Then** it says that repository was not searched, so a short list is not taken for a complete one.

### Edge Cases

- A repository checked out under another folder name, or in several copies: the person says once, for their own machine, which folder a name means. That is not committed.
- A checkout that is behind, or on another branch: answers come from the files on disk. ledger-lsp does not fetch, so it cannot know that they are old.
- Two repositories that list each other: neither the index nor the walk goes round in circles.
- A repository that relies on a second, which relies on a third: opening a file of the second uses the second's own list. The first gets no references to the third unless it lists it.
- A bare id or `002:FR-003`: never looked for in another repository.
- A listed name that is also a word in a path or a URL, such as `github.com/acme/platform/002`: not a reference, by the rule that already excludes text after `/`.
- Two entries with one name, or a name that cannot be written in a reference: reported where the list is, and the entry is not used.
- A repository that holds several `specs/` roots: a name means the one at its top.
- A listed repository without `specs/`, such as one that offers only an API description: its name cannot be cited, and the list says so.
- An entry that tries to reach a folder of its choosing on the reader's disk: not possible, because the committed list holds names, not folders.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A repository MUST be able to list, in one committed file, the other repositories its documents may cite or be cited by. Each entry MUST have a short name, and MAY have the address it can be cloned from.
- **FR-002**: A reference to another repository MUST be the repository's name, `/`, and a qualified reference of 001:FR-002, such as `platform/002:FR-003`. The grammar of 001:FR-001 MUST gain a production for it before any code does.
- **FR-003**: Such text MUST count as a reference only when the name is listed in the document's own repository. In every other repository it MUST stay plain text, so nothing recognized today changes.
- **FR-004**: A listed repository MUST be looked for in the folder of that name beside the current repository. A person MUST be able to name another folder for their own machine, without changing a committed file.
- **FR-005**: The reference MUST resolve in the `specs/` root at the top of that repository, by the rules of 001:FR-003 and 001:FR-009. A bare id or a reference without a repository's name MUST never resolve in another repository.
- **FR-006**: Definition, references, hover, completion, the citation walk and the command-line queries MUST treat such a reference as they treat any other, in Markdown and in the code files of 003:FR-002. Every answer that comes from another repository MUST name it.
- **FR-007**: What cites an entity MUST include citations in every listed repository found on the machine, whatever name that repository uses for this one.
- **FR-008**: When a listed repository is on the machine, a reference to a feature or an entity it lacks MUST be reported as 001:FR-007 and 001:FR-008 say. Only problems in the current repository's own documents MUST be reported.
- **FR-009**: When a listed repository is not on the machine, its references MUST be reported as information that says where it was looked for, never as a warning or an error. The check of 001:FR-017 MUST count them. On request, it MUST fail when a listed repository is missing.
- **FR-010**: The command's answers MUST say which listed repositories were not searched.
- **FR-011**: ledger-lsp MUST NOT use a network, clone or update a repository, or change a file in one. Of another repository it MUST read only what it would index if that repository were the open one.
- **FR-012**: A repository that lists no other MUST behave and perform as before.
- **FR-013**: An edit to an open document of another listed repository, and a changed file there, MUST be seen as one in the current repository is (001:FR-011).
- **FR-014**: The benchmarks MUST report p50 and p95 latency with two listed repositories.

### Key Entities

- **Listed repository**: a name for another repository, with an optional address to clone it from.
- **Repository list**: the committed file that holds them. Being in it means "we cite each other", and says nothing about which one relies on the other.
- **Local folder**: where a listed repository is on one person's machine, when it is not beside the current one.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A person with two repositories side by side adds one entry and one reference, and follows it, in under two minutes, from the documentation alone.
- **SC-002**: On the corpus, where no repository lists another, no diagnostic, reference or answer changes.
- **SC-003**: On a set of three repositories made for this, citing each other in both directions, every reference resolves, every broken one is reported, and every citation is found from the side it points to.
- **SC-004**: With one of the three missing, the strict check gives no error or warning about it, and every answer it would have added to says it was not searched.
- **SC-005**: With two listed repositories of the size of the largest corpus one, the editor budgets of 001:SC-002 hold.
- **SC-006**: The command answers within the budget of 004:SC-002 when it needs one other repository of that size.

## Assumptions

- The other repository also uses SpecKit and is checked out on the same machine. A look at other tools supports this: OpenSpec lists other repositories by name in a committed file, keeps the folder of each on the person's own machine, and never clones one itself. Sphinx also has each project choose its own names for others.
- The `/` form is free. It appears nowhere in the five corpus repositories, and the grammar already says that a namespace after `/` is no reference.
- The need comes from the owner's experience of services that depend on each other. The corpus holds five separate public projects, and their specs hardly mention another repository. So it cannot show how people would use this, and the test set has to be made.
- A repository can use a name of its own choice for another. There is no shared list of names to agree on.
- **Out of scope**: reading contracts such as OpenAPI files as entities; related places across repositories (006), until they have proven themselves inside one; pinning a reference to a version; several `specs/` roots of one repository citing each other. Each can follow.

### Dependencies

- 001:FR-002, 001:FR-003, 001:FR-007 to 001:FR-009, 001:FR-011 and 001:FR-017: the forms, resolution, diagnostics, freshness and check that this extends.
- 002:FR-003: completion after a namespace.
- 003:FR-002: the code files a reference can be in.
- 004:FR-004 and 004:FR-005: output forms and exit statuses.
- 005:FR-002, 005:FR-003 and 005:FR-006: the walk that crosses into other repositories.
- It needs neither feature 006 nor 007. Once this is built, an assumption of 007:FR-007 can cite another repository's promise with no change there.
