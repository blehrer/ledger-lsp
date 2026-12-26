# Feature Specification: References Across Repositories

**Feature Branch**: `claude/spec-cross-repo-1798326000` (spec directory `008-cross-repo-references`)

**Created**: 2026-12-26

**Status**: Draft

## Clarifications

### Session 2026-12-26

- Q: How is a reference to another repository written? → A: `library/002:FR-003`: the repository's name, a slash, then the reference as that repository writes it.
- Q: Where do the names come from? → A: From `.specify/workspace.yml`, the file that the Spec Kit extensions Multirepo Workspace Orchestration and speckit-crossrepo share. ledger-lsp adds no file, setting or alias of its own.

**Input**: User description: "Do we already have cross-repo reference?", "We should spec that next", and on the workspace file of speckit-crossrepo: "That file and the shared reference paradigm is what we want to target. No extra requirements like aliases."

## User Scenarios & Testing *(mandatory)*

Some teams spread one product over several repositories. With the two
extensions above, a central repository holds the specs, and its
`.specify/workspace.yml` names the others:

```yaml
schema_version: "1.0"
workspace:
  id: atlas
members:
  - id: library
    path: ../library
  - id: client
    path: ../client
```

A reference today stops at the edge of its `specs/` root. So a comment in
`client` cannot point to the requirement in `atlas` that it implements in a way
that a tool can follow, and nothing notices when that requirement goes away.

The names in the file are all that is needed. In this workspace,
`atlas/002:FR-003` is requirement 3 of feature 002 in the central repository,
and `library/001:FR-004` is one in the `library` member, if it has specs too.

### User Story 1 - Follow a reference into another repository (Priority: P1)

A developer reads `atlas/002:FR-003` in a code comment of `client`. Go to
definition opens the requirement in the central repository, and hover shows its
text. They set nothing up: the workspace file is already there.

**Why this priority**: Everything else needs the reference to resolve, and it
is useful alone.

**Independent Test**: Make the workspace above, write one reference in a
member and one in the central repository, and follow each from an editor and a
terminal.

**Acceptance Scenarios**:

1. **Given** a member without a `specs/` folder, **When** definition is asked for on `atlas/002:FR-003` in its code, **Then** the requirement in the central repository opens.
2. **Given** the central repository, and a member with its own specs, **When** definition is asked for on `library/001:FR-004` in a central plan, **Then** the requirement in that member opens.
3. **Given** two members, **When** one cites the other by its name in the file, **Then** it resolves in the same way.
4. **Given** any of these, **When** hover is asked for, **Then** it shows the entity's text, its feature, and the name of the repository it comes from.
5. **Given** `atlas/` typed in a document or comment of a member, **When** completion is asked for, **Then** it offers the central repository's features, and after one is chosen, its entities.
6. **Given** an agent in a member, **When** it asks the command for `atlas/002:FR-003`, **Then** it gets the same definition.
7. **Given** a repository in no workspace, **When** a document has the same words, **Then** they are plain text, as they are today.

---

### User Story 2 - Know when a reference has broken (Priority: P1)

A requirement is removed from the central repository. Whoever next opens or
checks a member that cites it sees that the reference is undefined. Someone
without the other checkout sees no error, only a note.

**Why this priority**: A reference that nobody checks is no better than prose.

**Independent Test**: Break a reference by editing the other repository, and
run the check with and without that repository on the machine.

**Acceptance Scenarios**:

1. **Given** the central repository has no such requirement, **When** a member is checked, **Then** the reference is reported as undefined, as a local one would be.
2. **Given** a member that the file names and whose folder is not there, **When** a central document cites it, **Then** the reference carries a note that says where it was looked for, and no warning or error.
3. **Given** the same, **When** the strict check runs, **Then** it passes, and says how many references it could not check.

---

### User Story 3 - See what a change reaches in the other repositories (Priority: P2)

Before changing a requirement in the central repository, its maintainer asks
what cites it. The answer holds the code comments and specs of every member,
beside the central ones. The citation walk goes on from there, and back.

**Why this priority**: This is the question the feature exists for. It needs
story 1.

**Independent Test**: From a requirement that two members cite, ask for
references, and take two steps of the walk through one of them.

**Acceptance Scenarios**:

1. **Given** a code comment in `client` that cites `atlas/002:FR-003`, **When** references are asked for on that requirement in the central repository, **Then** the comment is listed, and so is every central citation.
2. **Given** a task in a member's own specs that cites it, **When** the walk asks what cites it, **Then** the task is named with its repository, and the next step lists what cites that task.
3. **Given** a member that is not on this machine, **When** the command answers, **Then** it says that member was not searched, so a short list is not taken for a complete one.

### Edge Cases

- A repository whose workspace file is somewhere ledger-lsp does not look: names of the workspace are plain text there, and nothing is reported.
- Members that are folders of the central repository (`apps/web`): each name means that folder, and the folder's own `specs/`, if any.
- Two members with the same path, which the extensions allow for a member that only verifies: both names mean the same place, and its citations are listed once.
- A name in the file that means two things, such as a member with the workspace's own id, or two workspaces that both list this repository and use one name differently: a reference that uses it is ambiguous, and says so.
- A member without `specs/`: a reference that uses its name says that there is nothing to cite. Its code is still searched for citations.
- A workspace file that cannot be read, or that has a newer format: reported once, where the file is, and treated as absent. Fields that ledger-lsp does not use are ignored.
- A checkout that is behind, or on another branch: answers come from the files on disk. ledger-lsp does not fetch, so it cannot know that they are old.
- Members that cite each other: neither the index nor the walk goes round in circles.
- A bare id or `002:FR-003`: never looked for in another repository.
- A name that is also a word in a path or a URL, such as `github.com/acme/library/002`: not a reference, by the rule that already excludes text after `/`.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The names of repositories MUST come from `.specify/workspace.yml` alone: the workspace's id for the repository that holds the file, and each member's id for the folder at its path, relative to that repository.
- **FR-002**: A reference to another repository MUST be its name, `/`, and a qualified reference of 001:FR-002, such as `atlas/002:FR-003`. The grammar of 001:FR-001 MUST gain a production for it before any code does.
- **FR-003**: Such text MUST count as a reference only in the repositories of a workspace, and only with a name from its file. Everywhere else it MUST stay plain text, so nothing recognized today changes.
- **FR-004**: From a member, the workspace file MUST be found in a folder that holds the member, lies beside it, or lies directly inside it, and only a file that lists the member MUST count. This covers the three layouts the extensions describe, with nothing written in the member.
- **FR-005**: The reference MUST resolve in the `specs/` root at the top of that repository, by the rules of 001:FR-003 and 001:FR-009. A reference without a repository's name MUST never resolve in another repository.
- **FR-006**: Definition, references, hover, completion, the citation walk and the command-line queries MUST treat such a reference as they treat any other, in Markdown and in the code files of 003:FR-002, also in a member without a `specs/` root. Every answer that comes from another repository MUST name it.
- **FR-007**: What cites an entity MUST include the citations in every repository of the workspace that is on the machine.
- **FR-008**: When the named repository is on the machine, a reference to a feature or an entity it lacks MUST be reported as 001:FR-007 and 001:FR-008 say. Only problems in the current repository's own documents MUST be reported.
- **FR-009**: When the named repository is not on the machine, the reference MUST be reported as information that says where it was looked for, never as a warning or an error. The check of 001:FR-017 MUST count such references.
- **FR-010**: The command's answers MUST say which repositories of the workspace were not searched.
- **FR-011**: ledger-lsp MUST NOT use a network, clone or update a repository, or change a file in one, even where the workspace file gives an address. Of another repository it MUST read only what it would index if that repository were the open one.
- **FR-012**: A repository in no workspace MUST behave and perform as before.
- **FR-013**: A change to the workspace file, an edit to an open document of another repository of the workspace, and a changed file there MUST be seen as one in the current repository is (001:FR-011).
- **FR-014**: The benchmarks MUST report p50 and p95 latency in a workspace with two members.

### Key Entities

- **Workspace**: a central repository and its members, as its `.specify/workspace.yml` lists them.
- **Member**: a repository or folder of the workspace, with an id and a path.
- **Repository's name**: the workspace's id for the central repository, and the member's id for a member.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In a workspace made for either extension, a reference works with no change to any file but the one it is written in.
- **SC-002**: On the corpus, where no repository has a workspace file, no diagnostic, reference or answer changes.
- **SC-003**: On a workspace of three repositories made for this, citing each other in every direction, every reference resolves, every broken one is reported, and every citation is found from the entity it points to.
- **SC-004**: With one of the three missing, the strict check gives no error or warning about it, and every answer it would have added to says it was not searched.
- **SC-005**: In a workspace with two members of the size of the largest corpus repository, the editor budgets of 001:SC-002 hold.
- **SC-006**: The command answers within the budget of 004:SC-002 when it needs one other repository of that size.

## Assumptions

- Both extensions use one format: a workspace with an id, and members with an id and a path. Multirepo Workspace Orchestration defines it, at version 1.0. speckit-crossrepo builds on that and has no release yet. This rests on their documentation; the plan checks it against a workspace that each of them creates.
- The extensions name members in plans and tasks (`repo: library`), but describe no way to cite a single requirement of another repository. The form of FR-002 is ours, built on their names. It appears nowhere in the five corpus repositories, and the grammar already says that a namespace after `/` is no reference.
- The extensions need not be installed: the file is enough, and it can be written by hand.
- The central repository usually holds the specs, so most citations will come from members' code. Members may have specs too, and both directions work.
- The corpus holds no workspace, so the test set has to be made.
- **Out of scope**: aliases and names that a repository gives itself; a folder that differs from the file's on one person's machine; `depends_on`, `communicates_with` and the other fields of the file; the baseline specs the extension writes for members; contracts such as OpenAPI files as entities; related places across repositories (006); pinning a reference to a version.

### Dependencies

- 001:FR-002, 001:FR-003, 001:FR-007 to 001:FR-009, 001:FR-011 and 001:FR-017: the forms, resolution, diagnostics, freshness and check that this extends.
- 002:FR-003: completion after a namespace.
- 003:FR-002: the code files a reference can be in.
- 004:FR-004 and 004:FR-005: output forms and exit statuses.
- 005:FR-002, 005:FR-003 and 005:FR-006: the walk that crosses into other repositories.
- It needs neither feature 006 nor 007. Once this is built, an assumption of 007:FR-007 can cite another repository's promise with no change there.
