# Feature Specification: Ledger LSP

**Feature Branch**: `001-ledger-lsp`

**Created**: 2026-12-19

**Status**: Draft

**Input**: User description: "A LSP for SpecKit entity references. BNF grammars for the templates. Entity references namespaced under spec ids. Written in Rust with tower-lsp. Semver CI via GitHub Actions. First class support for Neovim and VS Code. References, definitions, hover, diagnostics (ambiguous references, undefined, undefined parentage). Ignore fenced mermaid code. Benchmarks: p50, p95 for each LSP operation. Test on clones of a few SpecKit repos. Harness: Lauren Tan's pstack. Use mise for tasks and deps."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Jump from a reference to its definition (Priority: P1)

A spec author reading `tasks.md` sees `FR-007` and jumps to the line in
`spec.md` that defines it. From another feature's plan they write
`NNN:SC-003` and jump into feature NNN's success criteria.

**Why this priority**: Navigation is the reason to have a language server.
Every other capability reuses the resolution it needs.

**Independent Test**: Open a feature's `tasks.md` in an editor, invoke
go-to-definition on a requirement id, and land on its definition line.

**Acceptance Scenarios**:

1. **Given** `FR-007` defined in `specs/001-x/spec.md`, **When** the author asks for the definition of `FR-007` in `specs/001-x/tasks.md`, **Then** the editor opens `spec.md` at the `FR-007` line.
2. **Given** features `001-x` and `NNN-y`, **When** the author asks for the definition of `NNN:SC-003` written in `001-x/plan.md`, **Then** the editor opens `NNN-y/spec.md` at `SC-003`.
3. **Given** a task line `- [ ] T012 [US1] ...`, **When** the author asks for the definition of `US1`, **Then** the editor opens the `User Story 1` heading.

---

### User Story 2 - See every use of an entity (Priority: P1)

Before changing a requirement, the author lists every task, plan line,
checklist item and other feature that cites it.

**Why this priority**: Changing a requirement safely needs its blast radius.

**Independent Test**: Invoke find-references on an `FR-` definition and get
every local and qualified reference across the workspace.

**Acceptance Scenarios**:

1. **Given** `FR-002` cited in `tasks.md` and as `001:FR-002` in another feature, **When** the author asks for references from the definition, **Then** both citations are listed, and the definition is included when the client asks for declarations.

---

### User Story 3 - Read an entity without leaving the line (Priority: P2)

Hovering over `SC-004` shows its text, its feature and where it is defined.

**Why this priority**: Most lookups are reads; a hover is cheaper than a jump.

**Independent Test**: Hover over a task id and see its description and parent story.

**Acceptance Scenarios**:

1. **Given** a reference to `T004`, **When** the author hovers it, **Then** the hover shows the task text, its parent story and its feature.
2. **Given** an ambiguous reference, **When** the author hovers it, **Then** the hover lists each candidate.

---

### User Story 4 - Catch broken references as you type (Priority: P1)

The server flags references that point at nothing, at an unknown feature, or
at more than one thing.

**Why this priority**: Spec drift is silent today; `/speckit-analyze` finds it late.

**Independent Test**: Write `FR-NNN` in a task, and `NNN:FR-001` in a plan,
and see one diagnostic on each.

**Acceptance Scenarios**:

1. **Given** no `FR-NNN` in the feature, **When** a document cites `FR-NNN`, **Then** an `undefined` warning covers the reference.
2. **Given** no feature numbered NNN, **When** a document cites `NNN:FR-001`, **Then** an `undefined-parent` error covers the namespace.
3. **Given** a task `- [ ] T010 [US4] ...` and no User Story 4, **When** tasks.md is open, **Then** an `undefined-parent` error covers `US4`.
4. **Given** two directories `001-a` and `001-b`, **When** a document cites `001:FR-001`, **Then** an `ambiguous` error lists both features.
5. **Given** `FR-003` defined twice in one spec, **When** a document cites `FR-003`, **Then** an `ambiguous` warning lists both definitions.

---

### User Story 5 - Use it in my editor today (Priority: P2)

A Neovim or VS Code user installs the server and gets the features above on
SpecKit markdown with no further setup.

**Why this priority**: The user asked for first-class support in both editors.

**Independent Test**: Run each editor's end-to-end test against the fixture workspace.

**Acceptance Scenarios**:

1. **Given** Neovim 0.11+ with the bundled plugin, **When** a spec file is opened, **Then** the client attaches and definition works.
2. **Given** VS Code with the extension, **When** a spec file is opened, **Then** the client attaches and diagnostics appear.

### Edge Cases

- References inside fenced ```` ```mermaid ```` blocks are ignored, while references in other fences and inline code still count.
- Ids compare by value: `FR-1`, `FR-01` and `FR-001` are one entity, as are `US1` and `US-1`.
- Sequential (`001-`) and timestamp (`20260101-120000-`) feature prefixes both work as namespaces.
- Feature directories without a number (`OGC-68-storage`, `amr`) are features too; only numbered ones can be named by a qualified reference.
- A spec may be named `<slug>.spec.md` instead of `spec.md`.
- `cdm:position:22214:IBM` is a key, not a namespace: a namespace right after `:`, `/`, `.`, `#` or `-` does not start a reference.
- Several `specs/` roots in one workspace (for example fixtures) do not see each other's features.
- Files at the top of `specs/`, outside any feature, resolve local ids across every feature of that root and report ambiguity when more than one feature defines them.
- An unsaved buffer wins over the file on disk.
- Non-ASCII text before a reference does not shift its range (LSP UTF-16 columns).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The server MUST recognize the entity definitions in [contracts/grammar](./contracts/grammar/README.md): `FR-`, `NFR-`, `SC-`, user stories and key entities in `spec.md`, tasks in `tasks.md`, `CHK` items in `checklists/*.md`, and entities in `data-model.md`.
- **FR-002**: The server MUST recognize local references (`FR-001`, `US1`, `User Story 1`) and qualified references (`NNN:FR-001`, `NNN-slug:FR-001`, `NNN:Album`) anywhere in an indexed document, as `references.bnf` defines.
- **FR-003**: The server MUST resolve a local reference within the feature that contains the document, and a qualified reference within the feature its namespace names, in the same `specs/` root.
- **FR-004**: The server MUST answer `textDocument/definition` with every definition the reference resolves to, and with the feature's `spec.md` when the cursor is on a namespace.
- **FR-005**: The server MUST answer `textDocument/references` with every reference that resolves to the entity under the cursor, from a reference or a definition, honoring `includeDeclaration`. A range such as `SC-001 to SC-005`, as `references.bnf` defines it, counts as a reference to every id between its ends, and MUST NOT be reported for an id it passes over that is not defined.
- **FR-006**: The server MUST answer `textDocument/hover` with the entity's kind, id, defining text, feature and location, and with the candidates of an ambiguous reference.
- **FR-007**: The server MUST publish an `undefined` diagnostic for a reference whose feature resolves and whose entity does not.
- **FR-008**: The server MUST publish an `undefined-parent` diagnostic for a qualified reference whose namespace names no feature, and for a task whose story marker names no user story.
- **FR-009**: The server MUST publish an `ambiguous` diagnostic for a namespace that matches more than one feature, and for an entity id with more than one definition.
- **FR-010**: The server MUST ignore the contents of fenced code blocks whose info string is `mermaid`.
- **FR-011**: The server MUST index the workspace on startup and keep the index current through open-document edits and watched file changes.
- **FR-012**: The project MUST ship a Neovim plugin and a VS Code extension, each with an end-to-end test. The Neovim test MUST run in a container with Neovim, and the run MUST be recorded with VHS. It MUST run on the oldest supported Neovim minor release and on the newest patch of each minor release since.
- **FR-013**: The project MUST version releases with SemVer from Conventional Commits through GitHub Actions, and attach binaries for Linux, macOS and Windows.
- **FR-014**: The project MUST define its tool versions in `mise.toml` and its tasks as mise file tasks in `mise-tasks/`, named `verb[:target]`.
- **FR-015**: The project MUST keep its docs and the VHS recording in the repository (`docs/`). CI MUST publish benchmark results in the job summary of each `main` build, and attach them to each release, as assets and in its notes.
- **FR-016**: Tests MUST assert observable behavior, and each test layer MUST be shown to fail when that behavior breaks (a broken server for the editor tests, mutation testing for the parser and resolver), following pstack's test principles.
- **FR-017**: `ledger-lsp check` MUST print every diagnostic and exit non-zero when any is an error; with `--strict` it MUST also exit non-zero on a warning. The project MUST run it with `--strict` on its own `specs/`.

### Non-Functional Requirements

- **NFR-001**: Benchmarks MUST report p50 and p95 latency for definition, references, hover and diagnostics, measured over stdio against the corpus.
- **NFR-002**: The corpus MUST be pinned clones of at least three public SpecKit repositories.

### Key Entities *(include if feature involves data)*

- **Feature**: A directory directly under `specs/` (usually `NNN-slug/`) that namespaces every entity defined inside it.
- **Entity**: Something a feature defines once and other documents cite: a requirement, criterion, user story, task, checklist item or key entity.
- **Reference**: A citation of an entity, local or qualified by a namespace.
- **Diagnostic**: A finding on a reference: undefined, undefined parent, or ambiguous.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On every corpus repository, every task's parent story resolves or is reported, and indexing finishes without error.
- **SC-002**: p95 latency of definition, references and hover is under 10 ms, and of a diagnostics refresh after an edit under 50 ms, on the largest corpus repository.
- **SC-003**: The Neovim end-to-end test and the VS Code end-to-end test pass in CI.
- **SC-004**: A release PR opens automatically after a `feat:` or `fix:` commit lands on `main`.

## Assumptions

- Authors keep SpecKit's file names (`spec.md`, `tasks.md`, `data-model.md`, `checklists/`).
- Entity names in prose are matched by exact case; plurals and lower-case mentions are not references.
- Neovim 0.11 or later, for `vim.lsp.config`.
- References from files outside any `specs/` root are out of scope for this feature.
