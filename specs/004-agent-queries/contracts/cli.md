# Contract: Query Subcommands and the Edit Hook

Research R1 to R6 explain the choices; this is what callers can rely on.

## Commands

```text
ledger-lsp def      REF    [--in FEATURE] [--json]
ledger-lsp refs     REF    [--in FEATURE] [--json]
ledger-lsp hover    REF    [--in FEATURE] [--json]
ledger-lsp complete PREFIX [--in FEATURE] [--json]
ledger-lsp ids      FEATURE               [--json]
ledger-lsp hook                           (reads a Claude Code hook event on stdin)
```

- `REF` is one of 001's `reference` productions as a document writes it:
  qualified (`001:FR-003`, `001:Feature`) or bare (`FR-003`, `US1`).
  A `REF` that is not a whole `reference` is a usage error.
- `PREFIX` is a token that 002's `reference-prefix` accepts
  (specs/002-reference-completion/contracts/completion.md).
- `FEATURE` is a namespace as a reference writes it (`004`,
  `004-agent-queries`) or a path inside a feature (R4). With no `--in`, the
  working directory's feature is used if it is inside one.
- The root is the nearest ancestor of the working directory holding
  `specs/` (R4).

## Answers

Each query answers what the server answers for an unsaved document in
`FEATURE` holding `REF`, with the cursor on it (R2):

| Command | Server request | Answer |
| --- | --- | --- |
| `def` | `textDocument/definition` | the definition's locations, each with its first line |
| `refs` | `textDocument/references`, declaration included | every citing location, in Markdown and in the code files of spec 003, with its line's text |
| `hover` | `textDocument/hover` | the hover text, as Markdown |
| `complete` | `textDocument/completion` | items in `sortText` order: label, then the feature and the definition's first line |
| `ids` | none | each id `FEATURE` defines, in id order, with its kind, its definition's first line and location |

The unsaved document's own location never appears in an answer.

A bare `REF` with no feature to resolve it in answers nothing, and the text
lists the features that define it, so the caller can retry with `--in`.

## Text output

One line per location, as `ledger-lsp check` prints:

```text
specs/001-ledger-lsp/spec.md:117:5: - **FR-003**: The server MUST resolve ...
```

Paths are relative to the root; line and column count from 1, at the start
of the id; the text is the whole line, trimmed. `hover`
prints its text as is. `complete` prints one item per line:
`LABEL\tFEATURE\tFIRST LINE`. `ids` prints `ID\tKIND\tpath:line:col: FIRST LINE`.

## JSON output (`--json`)

```json
{
  "status": "found | nothing | ambiguous",
  "items": [
    { "path": "specs/001-ledger-lsp/spec.md", "line": 88, "column": 3,
      "text": "...", "id": "FR-003", "kind": "Fr", "feature": "001-ledger-lsp",
      "label": "001:FR-003" }
  ],
  "hover": "...",
  "note": "..."
}
```

`items` holds the fields that apply to the command (`label` for `complete`,
`id` and `kind` for `ids`); `hover` only for `hover`; `note` only when the
text output has a note, as in the bare-id case above.

## Exit status

| Status | Meaning |
| --- | --- |
| 0 | found |
| 1 | nothing found |
| 3 | ambiguous: the reference resolves to more than one definition |
| 2 | usage error, or no `specs/` above the working directory |

A `--in` that names no feature, or a namespace that names two, is a usage
error. For `ids`, the feature is the answer: one it does not find is
nothing found, and a namespace that names two is ambiguous.

## The edit hook

Registered in `.claude/settings.json`:

```json
{ "hooks": { "PostToolUse": [ { "matcher": "Edit|Write",
  "hooks": [ { "type": "command", "command": "ledger-lsp hook", "timeout": 10 } ] } ] } }
```

- Input: the event's JSON on stdin; only `tool_input.file_path` is read.
- A path not under a `specs/` directory: no output.
- Otherwise the strict check runs on the root, and the diagnostics in the
  edited feature's files are kept; for a file directly under `specs/`,
  such as `specs/README.md`, that file's. None: no output. Some: stdout is
  `{"hookSpecificOutput":{"hookEventName":"PostToolUse","additionalContext":"<lines>"}}`
  where `<lines>` are those diagnostics in `check`'s line form, under one
  line naming the feature or the file.
- Exit status is always 0, including on unreadable input (R6).
