# Feature Specification: Entity References in Code and Config Files

**Feature Branch**: `claude/spec-003-code-refs-179773062520318` (spec directory `003-code-references`)

**Created**: 2026-12-20

**Status**: Draft

**Input**: User description: "Spec 003: entity references outside Markdown. ledger-lsp's definition, hover, references, diagnostics (and completion once spec 002 lands) work in comments and string literals of source and config files, not only in specs/ Markdown. Definitions stay in specs/; code files only cite entities. Recognition uses tree-sitter grammars bundled into the binary (binary size is not a concern; no runtime grammar loading, no reliance on the editor's parsers). Only comment and string nodes are scanned; template-string interpolations are out of scope for now. Languages: TypeScript, JavaScript, Kotlin, Java, Python, Lua, SQL, C, C++, C#, Bash/shell, Dockerfile, Helm charts (YAML with Go templates), YAML, JSON, TOML, Gradle (Groovy and Kotlin DSL), XML, Terraform (HCL), Go, Rust. Find-references from a spec entity reaches the code that cites it (traceability). A code file belongs to no feature, so a bare id resolves as for documents at the top of specs/ (one defining feature, else ambiguous); qualified ids are the normal form. Neovim and VS Code clients attach to these file types."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Trace a requirement into the code (Priority: P1)

A developer or reviewer looking at a requirement in a spec asks for its
references and sees, beside the specs that cite it, every test, source file
and config file whose comments or strings cite it. They can tell what
implements or checks a requirement without searching the repository by hand.

**Why this priority**: Traceability from spec to code is the reason to read
code at all. No other tool connects SpecKit ids to the code that cites them.

**Independent Test**: In a workspace with a spec defining a requirement and a
test file whose comment cites it qualified, find references on the
requirement's definition: the test file's citation is in the list.

**Acceptance Scenarios**:

1. **Given** a requirement cited in a comment of a source file, **When** references are requested on its definition, **Then** the source file's citation is listed with the spec citations.
2. **Given** a requirement cited inside a string literal, such as a test name or an assertion message, **When** references are requested, **Then** that citation is listed.
3. **Given** the same id text in an identifier or other code outside comments and strings, **When** references are requested, **Then** it is not listed.

---

### User Story 2 - Navigate from code to the spec (Priority: P1)

A developer reading code sees a comment such as `// covers 001:FR-003` and
hovers over the reference or goes to its definition. The hover shows the
requirement's text and feature, and go-to-definition opens the spec at that
line, as it does from Markdown.

**Why this priority**: It is the same lookup as story 1 in the other
direction, and it reuses what the server already answers for Markdown.

**Independent Test**: Open a source file whose comment cites a qualified
requirement and request hover and definition on it: the hover names the
requirement and definition lands on its line in the spec.

**Acceptance Scenarios**:

1. **Given** a qualified reference in a comment, **When** hover is requested on it, **Then** the hover text is the same as for that reference in Markdown.
2. **Given** a bare id in a code file that exactly one feature defines, **When** definition is requested, **Then** it lands on that feature's definition.
3. **Given** a bare id in a code file that several features define, **When** definition is requested, **Then** every definition is offered and the reference is reported as ambiguous, as a hint.

---

### User Story 3 - Catch stale citations (Priority: P2)

A requirement is renumbered or a feature is renamed, and code still cites the
old id. The editor marks the citation with the same diagnostics as in
Markdown, and `ledger-lsp check` reports it in CI, so stale traceability links
are found before they mislead.

**Why this priority**: Citations in code rot silently; a diagnostic makes the
rot visible. It depends on stories 1 and 2's recognition.

**Independent Test**: Cite an id that no feature defines in a comment and run
`ledger-lsp check` on the workspace: the citation is reported with its file,
line and diagnostic code.

**Acceptance Scenarios**:

1. **Given** a citation in code whose feature exists but whose id does not, **When** the file is open, **Then** it shows the `undefined` diagnostic.
2. **Given** a citation in code naming a feature that does not exist, **When** the file is open, **Then** it shows the `undefined-parent` diagnostic.
3. **Given** the same citations, **When** `ledger-lsp check` runs on the workspace, **Then** it reports them with the same codes and severities.

---

### User Story 4 - Works in both editors for every listed language (Priority: P2)

Neovim and VS Code attach the server to every listed file type without extra
setup, so the stories above work wherever the developer is editing. Once
reference completion (feature 002) exists, it works in these files' comments
and strings too.

**Why this priority**: A feature that needs per-language configuration goes
unused, but it builds on stories 1 to 3.

**Independent Test**: Each editor's end-to-end test opens a non-Markdown source
file, hovers over a citation in a comment, and asserts the hover text.

**Acceptance Scenarios**:

1. **Given** the Neovim config or the VS Code extension installed as the docs describe, **When** a file of a listed type is opened, **Then** the server attaches to it.
2. **Given** a file type that is not listed, **When** it is opened, **Then** the server does not attach and does not index it.

---

### Edge Cases

- **Template strings** (JavaScript template literals, Python f-strings, Kotlin and Groovy string templates, HCL interpolation, Go templates in Helm charts): their literal text is scanned, and the interpolated expressions are not.
- **Helm chart templates**: YAML comments, YAML strings and Go template comments (`{{/* … */}}`) are scanned; template actions are not.
- **JSON**: it has no comments, so only string values and keys are scanned.
- **Non-Markdown files inside a feature directory** (such as contract files in `specs/<feature>/contracts/`): they belong to that feature, so bare ids resolve there as in its Markdown.
- **Doc comments, block comments and line comments** all count as comments.
- **No `specs/` root**: a file with no `specs/` directory among its ancestors' children is not indexed.
- **Ignored and generated files**: files excluded by the repository's ignore files are not indexed, as for Markdown.
- **Parse failures**: a file that is not valid in its language is still scanned in the comments and strings that can be found; the server never stops indexing the workspace because of one file.
- **Unsaved edits**: open documents contribute their current text, as for Markdown.
- **A file changes on disk while it is open** (a branch switch, a formatter): the editor text stays authoritative until the document is closed, then the file on disk is read.
- **Indexing still running**: requests on an open file are answered at once from what is indexed so far; definitions in files not yet read appear once indexing finishes.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: In files of the listed types, the server MUST recognize entity references, in the forms feature 001's grammar defines, inside comments and string literals, and MUST NOT recognize them anywhere else in those files.
- **FR-002**: The listed types MUST be: TypeScript, JavaScript, Kotlin (including Gradle Kotlin build scripts), Java, Python, Lua, SQL, C, C++, C#, shell scripts (Bash and POSIX sh), Dockerfiles, Helm chart templates, YAML, JSON, TOML, Gradle Groovy build scripts, XML, Terraform, Go and Rust.
- **FR-003**: In template strings, only the literal text MUST be scanned, never interpolated expressions.
- **FR-004**: A file of a listed type MUST use the `specs/` root of the nearest ancestor directory that contains one. If that `specs/` is a link to the `specs/` of another repository, the linked directory MUST serve as the root. Inside a feature directory it MUST resolve bare ids in that feature; elsewhere it MUST resolve bare ids as a document at the top of `specs/` does.
- **FR-005**: Definition and hover MUST work on references in these files, with the same results as for the same reference in Markdown at the same place in the `specs/` hierarchy.
- **FR-006**: Find-references on an entity MUST include its citations in these files.
- **FR-007**: The server MUST publish feature 001's diagnostics (`undefined`, `undefined-parent`, `ambiguous`) for references in these files, with the same codes and severities, except that a bare id with more than one definition MUST be a hint on each such reference, not a warning.
- **FR-008**: `ledger-lsp check` MUST report references in these files under the directories it is given.
- **FR-009**: Files of these types MUST NOT define entities. Definitions stay in feature 001's Markdown.
- **FR-010**: Indexing MUST skip files excluded by the repository's ignore files, as it does for Markdown.
- **FR-011**: Recognition for every listed type MUST ship inside the single `ledger-lsp` binary. It MUST NOT depend on parsers installed in the editor or downloaded at runtime.
- **FR-012**: The Neovim config and the VS Code extension MUST attach the server to every listed type. Each editor's end-to-end test MUST hover over a citation in at least one non-Markdown file.
- **FR-013**: Reference completion, once feature 002 provides it, MUST be offered in comments and strings of these files, and nowhere else in them.
- **FR-014**: The benchmarks MUST report initial indexing time including these files, and p50 and p95 for definition, references and hover requested from them.
- **FR-015**: The initial index of the workspace MUST NOT hold up requests: while it runs, the server MUST answer every request from what is indexed so far, including all open documents, and MUST publish complete diagnostics once it finishes.
- **FR-016**: Open documents MUST take precedence over files on disk:
  - an open document MUST be indexed from its editor text as soon as it is opened or changed, ahead of any background reading of files on disk;
  - while a document is open, a change to its file on disk MUST NOT replace the editor text, until the document is closed;
  - background reading of files on disk MUST NOT delay answers to requests.

### Key Entities *(include if feature involves data)*

- **Code file**: A file of a listed type under a workspace that has a `specs/` root. It cites entities and defines none.
- **Citation region**: A comment or string literal in a code file, or the literal part of a template string, where references are recognized.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For every listed type, a fixture file with a reference in a comment, in a string and in an identifier yields exactly the first two as references.
- **SC-002**: On the corpus repositories, a hand-checked sample of citations in code comments and strings is found with at least 99% recall, and no reference is reported outside a comment or string.
- **SC-003**: Initial indexing of the largest corpus repository, code included, finishes in under 2 seconds on the CI runner. Definition, references and hover keep the p95 budget of 001:SC-002. While that index runs, hover on an open file is answered within the same budget.
- **SC-004**: Both editors' end-to-end tests hover over a citation in a non-Markdown file and pass.
- **SC-005**: All tests of features 001 and 002 pass unchanged, and the corpus snapshot of Markdown references does not change.

## Assumptions

- **Recognition through bundled tree-sitter grammars.** This is the user's decision. Binary size is not a concern; one binary that behaves the same everywhere is preferred over loading grammars at runtime or borrowing the editor's.
- **Where references count is part of the grammar contract.** Under constitution principle I, it is documented next to 001's grammars before it is implemented.
- **Qualified ids are the normal form in code.** A code file outside a feature has no home feature, so a bare id resolves only while a single feature defines it.
- **Out of scope for now**:
  - interpolated expressions in template strings;
  - Go build constraints, struct tags and module files;
  - file types not listed;
  - definitions outside Markdown.
- **Language list.** Confirmed by the user on 2026-12-20. SQL is listed as one type, although dialects differ.
