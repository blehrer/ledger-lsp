# Feature Specification: ledger-lsp for Agents

**Feature Branch**: `claude/spec-004-agent-queries-179775429413649`

**Created**: 2026-12-20

**Status**: Draft

## Clarifications

### Session 2026-12-20

- Q: Which hook runs the check after spec edits? → A: The agent harness's own hook after file edits (Claude Code's), not SpecKit's extension hooks; those are a follow-up.

**Input**: User description: "ledger-lsp for agents. Agents don't open documents over LSP, so give them the server's lookups another way and measure whether it helps. P1: CLI query subcommands over the same index as the server (definition, references, hover, list of a feature's ids, completion), plain text and JSON, run from the repo root. P2: a check hook after spec edits that runs `ledger-lsp check --strict` on the edited feature (a SpecKit extension hook after specify/plan/tasks/converge, and/or a Claude Code hook after edits under specs/), so broken or ambiguous references surface while the agent works. P3: a benchmark of agent tasks framed as real work (for example implementing a spec or analyzing coverage), with a task set written and frozen before spec 003 is implemented, code-lookup tasks included, and three arms: ripgrep only (ripgrep pinned via mise), the server as built before 003 (Markdown only), and the server with 003; measure tokens read, tool calls, time and answer correctness. Out of scope for now: an MCP server and MCP resources, hover showing a definition's whole entry, reporting the enclosing definition of a reference, and before_analyze coverage tables (record as follow-ups). Only P1 and P2 are built first (the thin slice), so the server is used while 003 is built."

## User Scenarios & Testing *(mandatory)*

The users are coding agents working in a SpecKit repository, and the people
who direct them. An agent reads and writes files and runs commands; it does
not open documents in an editor, so the language server's answers never reach
it today. It finds what a reference means by searching text and reading whole
files.

### User Story 1 - Ask what a reference means from the command line (Priority: P1)

An agent working on a feature meets a reference such as `001:FR-003` or a
bare id of its own feature. It runs one command from the repository root and
gets back what an editor user gets from the server: where the reference is
defined and that definition's text, every place that cites it, the ids a
feature defines, or the ids a partly typed reference could complete to. The
answer is short plain text by default, or structured output for a program to
parse.

**Why this priority**: Every other story builds on it. It puts the server's
index in the agent's hands with no editor, and it is what we use ourselves
while building spec 003.

**Independent Test**: In a repository with two features, run each query
against known references and compare the answers with what the language
server returns for the same reference at the same place.

**Acceptance Scenarios**:

1. **Given** a repository whose feature 001 defines a requirement, **When** the agent asks for the definition of `001:FR-003`, **Then** it gets the file, line and text of that definition.
2. **Given** a bare id and the feature the agent is working in, **When** the agent asks for its definition, **Then** the id is resolved inside that feature, as the server resolves it in that feature's documents.
3. **Given** an id cited in several files, **When** the agent asks for its references, **Then** it gets every citing file and line, the same set the server's references answer holds.
4. **Given** a feature, **When** the agent asks for that feature's ids, **Then** it gets each defined id with its kind and the first line of its definition, in id order.
5. **Given** a partly typed reference, **When** the agent asks what it could complete to, **Then** it gets the same items, in the same order, that the server's completion offers there.
6. **Given** any query, **When** the agent asks for structured output, **Then** it gets the same answer as machine-readable data with a documented shape.
7. **Given** a reference that resolves to nothing, or to more than one definition, **When** the agent asks for it, **Then** the answer says so and the command reports failure or ambiguity through its exit status.

---

### User Story 2 - See broken references right after editing a spec (Priority: P2)

An agent edits a spec, plan or task list. Right after the edit it is told of
any reference in that feature that resolves to nothing or to more than one
definition, without having to remember to run a check.

**Why this priority**: Broken references today surface only when CI runs or
someone runs the check. Telling the agent at once, while the edit is fresh,
is the cheapest win, but it needs nothing from story 1, so it ranks second.

**Independent Test**: Install the hook, have an agent edit a feature's spec
to cite an id that does not exist, and confirm the agent is shown the
diagnostic for that line before its next step; edit it back and confirm it
is told the feature is clean or told nothing.

**Acceptance Scenarios**:

1. **Given** the hook is installed, **When** an agent edits a file under `specs/` so that a reference resolves to nothing, **Then** the agent is shown that diagnostic, with file and line, in the same turn.
2. **Given** the hook is installed, **When** an agent edits a file outside `specs/`, **Then** nothing is checked and nothing is shown.
3. **Given** an edit that leaves the feature clean, **When** the hook runs, **Then** it adds nothing to the agent's context beyond, at most, one line.
4. **Given** the ledger-lsp binary is missing, **When** the hook runs, **Then** the edit stands, nothing is added to the agent's context, and the harness reports the hook's failure to the person (research R6).

---

### User Story 3 - Measure whether the server helps agents (Priority: P3)

A maintainer wants to know whether agents do real work better or cheaper with
the server's lookups than with text search alone, and whether references in
code (spec 003) add to that. They run the same fixed set of agent tasks under
several arms and compare what each arm cost and how correct its answers were.

**Why this priority**: It is the evidence for the whole direction, but it is
only worth running once stories 1 and 2 exist, and its last arm waits for
spec 003.

**Independent Test**: Run the task set under the bare arm and the
pre-003 server arms, and confirm each run yields the measures below for every
task, and that each answer can be graded against the task's answer key.

**Acceptance Scenarios**:

1. **Given** the task set, **When** a maintainer runs the benchmark for one arm, **Then** each task yields tokens read, tool calls, wall time and the agent's answer.
2. **Given** a finished run, **When** its answers are graded, **Then** each answer is scored against the answer key written with the task, before any arm was run.
3. **Given** the task set was frozen before spec 003's implementation began, **When** someone changes a task later, **Then** the change makes a new version of the set, and results from different versions are not compared.
4. **Given** the arms, **When** results are reported, **Then** they name the tool versions each arm ran (the agent harness, the ledger-lsp versions) and the repository revision.

### Edge Cases

- A bare id asked for with no feature given and none to infer: the answer says a feature is needed, and lists the features that define the id.
- A reference to a feature that does not exist, or a namespace that names two features: the answer says which, as the server's diagnostic does.
- A query run outside a SpecKit repository (no `specs/` found): a clear error and a failing exit status.
- An edit that breaks a reference in another feature (a definition removed that others cite): the hook checks the edited feature, so the others' broken citations show up at the next check of those features or in CI.
- An edit to a file directly under `specs/`, such as `specs/README.md`: it belongs to no feature, so the hook shows that file's own diagnostics.
- A name search that matches very many definitions (a single letter, a whole large feature): the best 200 are answered, exact matches first.
- Several edits in quick succession: each runs the check; none may make the agent wait noticeably (SC-008).
- A benchmark task whose answer depends on code: under the arms without spec 003 the agent must still be able to answer with text search; the task is not dropped from those arms.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: ledger-lsp MUST answer, from the command line, the definition, references and hover text of a reference, the ids a feature defines, and the completions of a partly typed reference.
- **FR-002**: Each query MUST give the same answer the language server gives for the same reference in the same feature, built from the same index and resolution rules.
- **FR-003**: A query MUST accept a reference as written in a document (qualified or bare) and, for a bare id, the feature to resolve it in, given by name or number or inferred from a path inside that feature.
- **FR-004**: Each query MUST print short plain text by default and, on request, structured data whose shape is documented.
- **FR-005**: A query MUST report through its exit status whether it found an answer, found nothing, or found an ambiguity.
- **FR-006**: Queries MUST run from the repository root, or any directory inside it, without a running server or editor.
- **FR-007**: A query MUST answer within SC-002's budget on the corpus, measured by the project's benchmark.
- **FR-008**: The project MUST provide a hook in the agent harness that, after an agent edits a file under `specs/` (by any command or none), runs the strict check on that file's feature and shows the agent the diagnostics it finds.
- **FR-009**: The hook MUST show nothing, or at most one line, when the edited feature is clean, and MUST not block or undo the edit in any case.
- **FR-010**: The hook MUST be installable in this repository and documented so another SpecKit repository can install it.
- **FR-011**: The project MUST provide a set of agent tasks framed as real work (for example implementing part of a spec, or analyzing a feature's coverage), each with an answer key, including tasks that need lookups in code.
- **FR-012**: The task set MUST be frozen, with a recorded revision, before spec 003's implementation begins; later changes make a new version of the set.
- **FR-013**: The benchmark MUST run the task set under these arms: the agent harness as shipped, the same with a ledger-lsp release without spec 003 and a rule to always use it, once through its commands and once through the harness's own language server support, and the same with ledger-lsp with spec 003.
- **FR-014**: For each task and arm the benchmark MUST record tokens read, tool calls, wall time and the agent's answer, and every answer MUST be graded against its answer key, by a person or by an agent whose grades a person spot-checks.
- **FR-015**: Benchmark results MUST name each arm's tool versions, the model and agent harness, and the repository revision.
- **FR-016**: The server MUST answer a workspace symbol search for an id or entity name, alone or qualified by a feature, with the matching definitions in every feature, so an agent or editor that has only the name needs no position first.

### Key Entities

- **Query**: one request from the command line: a kind (definition, references, hover, ids, completion), a reference or prefix, an optional feature, and an output format.
- **Answer**: what a query returns: locations with text, a list of ids, or completion items, plus a status (found, nothing, ambiguous).
- **Check hook**: a hook that runs after an agent's edit and passes the strict check's diagnostics for the edited feature back to the agent.
- **Benchmark task**: a prompt framed as real work, its repository and revision, and its answer key.
- **Task set**: the frozen collection of benchmark tasks, with a version and the revision it was frozen at.
- **Arm**: what an agent is given for a run: the harness as shipped, or that plus a given ledger-lsp version and a rule to use it.
- **Run result**: for one task and arm, the tokens read, tool calls, wall time, answer and grade.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For every reference sampled from the corpus, each query's answer matches the server's answer for the same reference and feature, with no differences.
- **SC-002**: Queries answer within 300 ms at the 95th percentile on the largest corpus repository, process start and indexing included (research R3).
- **SC-003**: Every broken reference an agent's edit introduces in the edited feature is shown to the agent before its next step, in 100% of trials in the hook's test.
- **SC-004**: The hook adds no more than one line to the agent's context after an edit that leaves the feature clean.
- **SC-005**: The task set holds at least 12 tasks, at least a third of them needing lookups in code, and is frozen before spec 003's first implementation commit.
- **SC-006**: Each benchmark arm completes every task in the set, and every answer receives a grade.
- **SC-007**: The benchmark reports, per arm, the median tokens read and tool calls per task and the share of answers graded correct, so the arms can be compared directly.
- **SC-008**: The hook answers within 300 ms at the 95th percentile on every corpus repository, process start and indexing included, measured by the project's benchmark.

## Assumptions

- Only stories 1 and 2 are built first (the thin slice), so the server is used while spec 003 is built; story 3's task set is written and frozen next, and its runs follow spec 003.
- "Hover text" for a query is the server's hover text as it is now (a definition's first line); showing a definition's whole entry is a follow-up.
- The agent harness for the benchmark is Claude Code run without an editor; the model is named with the results, and every arm uses the same one.
- The pre-003 arms use the ledger-lsp release that contains stories 1 and 2, so it can be installed again later by version.
- Text search is whatever the pinned agent harness ships; the benchmark neither adds nor removes a search tool.
- Grading is done against the answer keys by a person, or by an agent with a person checking its close calls and a sample of the rest; it is never part of the fast checks.
- The edit check is the agent harness's own hook after file edits, which sees every edit under `specs/` whichever command made it. SpecKit's extension hooks, which work with any agent SpecKit supports but run only after its commands, are a follow-up for when another agent needs it.
- Out of scope, kept as follow-ups: an MCP server and MCP resources, hover showing a definition's whole entry, reporting the definition that encloses a reference, coverage tables handed to analyze, and recently used ids.
