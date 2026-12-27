# Feature Specification: Citable Contracts

**Feature Branch**: `claude/spec-contracts-1798327000` (spec directory `008-citable-contracts`)

**Created**: 2026-12-26

**Status**: Draft

## Clarifications

### Session 2026-12-26

- Q: Should references cross into other repositories? → A: No. Spec Kit has no support for that and its maintainers leave it to each team. Its guide says to agree on a contract file, and to keep a pinned version or a copy of it in each repository that relies on it. This feature works on those files, inside one repository.
- Q: Should it build on a community extension for several repositories? → A: No. Only on what Spec Kit itself does, or on something very widely used.

**Input**: User description: "Make contract files citable", chosen after "Do we already have cross-repo reference?" and "I'm kind of hesitant to integrate with anything that isn't official, or at least isn't very popular." It follows from the talk on what a change can reach: a promise one place makes and another place relies on.

## User Scenarios & Testing *(mandatory)*

A contract says what one component may expect of another: an API description,
a message format, the output of a command. Spec Kit's plan step writes
contracts to a feature's `contracts/` folder. Its guide on contract-driven
development also keeps agreed ones in a `contracts/` folder at the top of a
repository, whether the repository owns them or holds a copy.

People already cite these files, by path: `contracts/openapi.yaml` in a plan,
a task or a code comment. Today ledger-lsp sees only text there. This feature
reads those paths as references. It adds nothing new to write.

### User Story 1 - See who relies on a contract (Priority: P1)

Before changing `contracts/orders-api.yaml`, a developer asks what cites it.
They get every plan, task, requirement and code comment that names the file,
in every feature of the repository.

**Why this priority**: This is the question the feature exists for. When the
contract is what two repositories share, it is also how far a change made
elsewhere reaches into this one.

**Independent Test**: In a repository where two features and one code file name
a contract by different paths, ask for its references and get all three.

**Acceptance Scenarios**:

1. **Given** a task that names `contracts/openapi.yaml` of its own feature, **When** references are asked for on that path, **Then** the task is listed, and so is every other place that means the same file.
2. **Given** a plan that writes `specs/001-storage/contracts/api.json` and a document beside the file that links to `./api.json`, **When** references are asked for on either, **Then** both are listed.
3. **Given** a code comment that names the contract, **When** references are asked for, **Then** the comment is listed.
4. **Given** an agent with no editor, **When** it gives the command the contract's path, **Then** it gets the same list.
5. **Given** a contract that nothing names, **When** the command is asked, **Then** it says that nothing cites it and is not an error.

---

### User Story 2 - Follow a path to its contract (Priority: P1)

A reader of a task sees `contracts/openapi.yaml`. Go to definition opens the
file, and hover shows which feature it belongs to and how it begins.

**Why this priority**: It is the other half of story 1: the same path has to
mean the same file in both directions.

**Independent Test**: Follow a path written in each of the ways found in real
specs, from an editor and a terminal.

**Acceptance Scenarios**:

1. **Given** a path relative to the document, to its feature, or to the top of the repository, **When** definition is asked for on it, **Then** the contract opens.
2. **Given** a Markdown link whose target is a contract, **When** definition is asked for on it, **Then** the contract opens, whatever the link's text says.
3. **Given** a path to a contract, **When** hover is asked for, **Then** it shows the file's path, its feature if it has one, and its title or first lines.
4. **Given** a code comment outside every feature that names `contracts/openapi.yaml`, and three features that have such a file, **When** definition is asked for, **Then** all three are given and hover says that the path is ambiguous.

---

### User Story 3 - Walk through a contract (Priority: P2)

A requirement is cited in a contract, and tasks and code cite the contract
rather than the requirement. A person walking from the requirement reaches the
contract, and in the next step what relies on it.

**Why this priority**: The citation walk ends today at a contract, which is
where the requirement's effect on others begins. It needs story 1.

**Independent Test**: From a requirement that only a contract cites, take two
steps and reach a task that names the contract.

**Acceptance Scenarios**:

1. **Given** a contract that cites a requirement, **When** the walk asks what cites the requirement, **Then** the contract is one of the items, once.
2. **Given** that item, **When** the next step is asked for, **Then** it lists what names the contract.
3. **Given** a contract, **When** the walk asks what it cites, **Then** it lists the entities that its text cites.

---

### User Story 4 - Notice a contract that is gone (Priority: P3)

A contract is renamed. Whoever opens a plan that still names the old path sees
a note on it.

**Why this priority**: It is useful, but rare. Beside 225 paths that
lead to a contract, five real projects have nine that lead nowhere.

**Independent Test**: Rename a contract, and see a note on each path that
named it and on nothing else.

**Acceptance Scenarios**:

1. **Given** a path in a contracts folder that names a file that does not exist, **When** the document is opened, **Then** the path carries a note.
2. **Given** the same, **When** the strict check runs, **Then** it does not fail because of it: a plan may name a contract before it is written.

### Edge Cases

- `contracts/` alone, or with a wildcard: it names a folder, not a contract, so it is no reference.
- Words that only look like a path, such as `ports/env/contracts/dependencies`: a path without a file extension that matches no file is plain text.
- One path that fits two places, such as a file in the feature's folder and one at the top of the repository: the nearest wins: beside the document, then the feature, then the top of the repository.
- A path with a section or a line after it, such as `openapi.yaml §8.1` or `api.json:862`: it is a reference to the file. The rest is ignored for now.
- A file name without its folder, such as `openapi.yaml`: plain text. Many features have a file of that name.
- A `contracts/` folder that belongs to something else, such as a package of source code: only a folder in a feature, or at the top of the repository, counts.
- A contract that is a Markdown file with requirements or tasks in it: what it defines or cites today stays the same.
- A copy of another repository's contract: it is a contract like any other. Which version it copies is written in words, as Spec Kit's guide suggests, and ledger-lsp does not check it.
- A path in a code string, such as a test that writes its own `contracts/api.yaml`: only a reference if it leads to a contract by where the file is, never by searching every feature.
- Folders inside `contracts/`: files in them are contracts too.
- A source repository whose `specs/` is a link to another repository's: code looks in the `contracts/` folder beside the link first, then in the one beside the real `specs/`. A document in the specs looks only in its own repository.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Every file in a `contracts/` folder inside a feature, or in one at the top of the repository beside `specs/`, at any depth and of any type, MUST count as a contract.
- **FR-002**: A path that contains `contracts/` and names a contract MUST be a reference to it, and so MUST a Markdown link whose target is one. The grammar of 001:FR-001 MUST gain a production for it before any code does.
- **FR-003**: A path MUST be looked for beside the document, then in its feature, then at the top of the `specs/` root, then at the top of the repository. The first place that has the file wins. A path in a document or a code comment outside every feature that is found in none of these MUST be looked for in every feature, and is ambiguous if more than one has it. A path in a code string MUST NOT be looked for in every feature: in real code, such strings often name a test's own files.
- **FR-004**: Such paths MUST be recognized in Markdown, and in the comments and strings of the code files of 003:FR-002.
- **FR-005**: Definition MUST open the contract. References MUST list every path that means it, however it is written. Hover MUST show the contract's path, its feature if any, and its title or first lines.
- **FR-006**: The command-line queries of definition, references, hover and the walk MUST accept a contract's path, relative to the working directory or as FR-003 finds it.
- **FR-007**: A contract MUST be an item of the citation walk, in place of its headings (005:FR-005): a citation in its text belongs to the contract, and what cites the contract is the next step (005:FR-007). An entity that a contract's text defines stays its own item.
- **FR-008**: In Markdown, a path that contains `contracts/`, ends in a file extension and names no file MUST be reported as information, never as a warning or an error, and MUST NOT affect the strict check of 001:FR-017.
- **FR-009**: Contracts MUST NOT be checked for being valid, and no meaning MUST be read from their format.
- **FR-010**: ledger-lsp MUST NOT read other repositories or use a network for this.
- **FR-011**: A contract that is added, renamed or removed MUST be noticed as a changed document is (001:FR-011).
- **FR-012**: The benchmarks MUST report p50 and p95 latency for references on a contract.

### Key Entities

- **Contract**: a file in a `contracts/` folder of a feature or of the repository. Its identity is where it is.
- **Contract path**: text or a link that names a contract, in any of the ways of FR-003.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the corpus, every path that names an existing contract by the rule of FR-003 resolves to it, checked against a separate script.
- **SC-002**: A hand-checked sample of at least 50 recognized paths in the corpus holds at least 49 real ones.
- **SC-003**: On the corpus, no diagnostic at warning or error level is added or lost.
- **SC-004**: Every path reported as missing in the corpus is judged by a person, and at least two in three do name a contract of this repository that is not there. If not, story 4 is not released. The plan's count is six of nine; the others are two files of another component and an example.
- **SC-005**: For every contract in the corpus, the references and the first step of the walk hold the same citations.
- **SC-006**: The budgets of 001:SC-002 and 004:SC-002 hold on the largest corpus repository.

## Assumptions

- The five corpus repositories hold 149 contracts, and all five have at least one. Their Markdown names about 90 of them, 225 times by a path or a link. None of the five has a `contracts/` folder at its top. Two of them also do so in code comments. So the habit exists, and no one has to learn a new form.
- About 160 more lines hold only the bare file name. Some are drawings of a folder tree and some are real mentions. Reading them as references is a follow-up, once the paths have proven themselves.
- Contracts are mostly Markdown (103), then YAML and JSON (38), and a few TypeScript files (8). So a contract is a whole file here. Citing one operation or section inside it is a follow-up, and would need rules for each format.
- **Out of scope**: references into other repositories; checking that a copied contract matches its source; finding contracts outside a `contracts/` folder; completing paths while typing, which editors do; related places (006) and decisions (007) that start from a contract, until those features exist.

### Dependencies

- 001:FR-001, 001:FR-003 to 001:FR-006, 001:FR-011 and 001:FR-017: grammar, resolution, answers, freshness and the check.
- 003:FR-002: the code files a path can be in.
- 004:FR-004 and 004:FR-005: output forms and exit statuses.
- 005:FR-002, 005:FR-005 and 005:FR-007: the walk that contracts join.
- It needs neither feature 006 nor 007. An assumption of 007:FR-007 may later rest on a contract, which is a promise by its nature.
