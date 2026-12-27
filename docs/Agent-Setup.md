# Agent Setup

Coding agents read files and run commands; they do not open documents in an
editor, so the language server's answers never reach them. speckit-ls gives
them the same answers two ways: query commands they can run, and a hook that
shows them broken references right after they edit a spec
([spec 004](../specs/004-agent-queries/spec.md)).

Install the binary as in [Editor Setup](Editor-Setup.md) and put it on `PATH`.

## Queries

Run from the repository root or any directory inside it. The root is the
nearest directory above that holds `specs/`, which can be
[a link to another repository](Editor-Setup.md#specs-in-a-repository-of-their-own).

```text
speckit-ls def      REF    [--in FEATURE] [--json]   where REF is defined, with the line
speckit-ls refs     REF    [--in FEATURE] [--json]   every place that cites it, the definition included
speckit-ls hover    REF    [--in FEATURE] [--json]   the editor's hover text
speckit-ls complete PREFIX [--in FEATURE] [--json]   what a partly typed reference completes to
speckit-ls ids      FEATURE               [--json]   every id the feature defines, in id order
speckit-ls walk     REF|FEATURE [--cites] [--steps N] [--limit N] [--in FEATURE] [--json]
                                                     what cites it, what cites that, and so on
speckit-ls related  REF|FEATURE [--limit N] [--prompt] [--in FEATURE] [--json]
                                                     what may depend on it and does not cite it
speckit-ls related  --expired [--limit N] [--in FEATURE] [--json]
                                                     what names something a later feature calls gone
```

- `REF` is written as in a document: `001:FR-003`, `002-sharing:Album`, or a
  bare `FR-003`, `US1`, `User Story 2`, `Album`.
- A bare id needs a feature: `--in 004`, `--in 004-agent-queries`,
  `--in specs/004-agent-queries/plan.md`, or run it from inside that
  feature's directory. Without one, the answer lists the features that define
  the id.
- Each answer is what the server answers for a document in that feature
  holding the reference, so it is what an editor user sees.
- `refs` also lists citations in TypeScript comments and strings anywhere in
  the project. There a bare `FR-003` cites every feature that defines it, so
  it is listed for each of them; a qualified `001:FR-003` only for its own.

- For `def`, `refs` and `hover`, `REF` can also be
  [the path of a contract](Reference-Syntax.md#contracts): from the working
  directory, or as a document of the `--in` feature would write it.
  `refs contracts/api.yaml` lists every plan, task and code comment that names
  the file, however it writes the path. If nothing does, it says so with exit 0.

Text output is one line per location, `path:line:col: line text`, with
paths relative to the root, like `speckit-ls check`:

```console
$ speckit-ls def 001:FR-003
specs/001-ledger-lsp/spec.md:117:5: - **FR-003**: The server MUST resolve a local reference ...
$ speckit-ls ids 004 | head -2
FR-001	Fr	specs/004-agent-queries/spec.md:114:5: - **FR-001**: speckit-ls MUST answer ...
FR-002	Fr	specs/004-agent-queries/spec.md:115:5: - **FR-002**: Each query MUST give ...
```

`complete` prints `LABEL<tab>FEATURE<tab>FIRST LINE` per item, in the order
the editor shows them. `--json` prints one object:

```json
{ "status": "found", "items": [ { "path": "specs/001-ledger-lsp/spec.md", "line": 117, "column": 5, "text": "..." } ] }
```

`items` also holds `id` and `kind` for `ids`, `label` and `feature` for
`complete`; `hover` holds the hover text; `note` explains an answer of
nothing. The full shape is in the [contract](../specs/004-agent-queries/contracts/cli.md).

| Exit | Meaning |
| --- | --- |
| 0 | found |
| 1 | nothing found (the note says why) |
| 3 | ambiguous: defined more than once, or a namespace that names two features |
| 2 | usage error, or no `specs/` above the working directory |

### Before a change: `walk`

`refs` lists places. `walk` lists the items that hold them, a requirement, a
task, a heading or a code file, and goes on from each to what cites it:

```console
$ speckit-ls walk 001:FR-001 --steps 2 | grep invoices
1	002:FR-001 An invoice MUST list the payments of 001:FR-001	001:FR-001	specs/002-invoices/spec.md:5:52
2	002:T001 Build the list for FR-001	002:FR-001	specs/002-invoices/tasks.md:3:31
```

Each line has the step, the item, what it was reached from, and where the
citation is. `--cites` goes the other way, to what the item cites. A feature's
number or name starts from all of it and lists only what is outside it; expect
nothing where features do not cite each other with a namespace. The command
says when it leaves something out. An empty walk means that nothing *cites*
the item, not that nothing depends on it. The shapes are in the
[contract](../specs/005-citation-walk/contracts/walk.md).

### What nobody cited: `related`

Much of what a change reaches never cites it. `related` lists the items that
share words, numbers or file names with an item and do not cite it, best first,
with the reason:

```console
$ speckit-ls related 003:FR-002 --limit 2 | cut -f1,2
suggestions: these share words or files with 003:FR-002 and do not cite it
003 data-model.md, Language	shares: Java, Script, SQL, XML, Terraform
003 spec.md, Feature Specification: Entity References in Code and Config Files	shares: Kotlin, Java, YAML, template, Script
2 of 670 items shown (--limit)
```

These are suggestions to read and judge, not citations: on lines we knew to
depend on an item, a little over half were in the first 20, and other places on
the list are unrelated. A feature's number or name starts from all of it and
says which of its items each place relates to. The shapes are in the
[contract](../specs/006-related-places/contracts/related.md).

`--prompt` prints a question to hand to an assistant instead: the item, what
cites it (code too), the suggestions, and what to work out about a change to
it. speckit-ls asks no model itself. In an editor,
[a code action](Editor-Setup.md#ask-what-a-change-could-affect) copies the same text.

![related places of a requirement and of a feature](media/related-demo.gif)

### What may be out of date: `related --expired`

Feature 1 requires a field, and feature 3 calls that field legacy. Nobody goes
back to feature 1, so an agent reading it builds the wrong thing.
`related --expired` lists such statements with the later line:

```console
$ speckit-ls related --expired --in 060
suggestions: a later feature calls something these name gone
060:FR-005 `transitions` MUST be an append-only array ...	`transitions`	specs/060-.../spec.md:150:16: ...	specs/664-.../data-model.md:39:18: - Legacy files (`transitions`, `active`) ...
```

It looks for a name in backticks right after or before one of the words legacy,
deprecated, retired, superseded or removed, in a feature with a higher number.
It checks requirements and success criteria by their text, stories by their
title and data-model entities by their name. Tasks are left out, because they
record work that was done. So is a line that says itself that the name is gone.

The list is short and misses a lot: on five real repositories it has five
items, all in one of them. They are suggestions for a person to judge, and
`check` never reports them.

![requirements that name what a later feature calls legacy](media/expired-demo.gif)

Each command indexes the repository and exits: about 110 ms on a
760-file `specs/`, measured in [Benchmark Method](Benchmark-Method.md).
`related` also reads every document again, and takes about 180 ms there.

## The edit hook (Claude Code)

`speckit-ls hook` reads a Claude Code `PostToolUse` event on stdin. When the
edited file is under `specs/`, it runs the strict check
(`speckit-ls check --strict`) and hands the diagnostics of that file's
feature back to the agent as added context. For a file directly under
`specs/`, such as `specs/README.md`, it hands back that file's own. A clean
result, or a file outside `specs/`, adds nothing. It never blocks the edit and always exits 0.

Add it to the repository's `.claude/settings.json`:

```json
{
  "hooks": {
    "PostToolUse": [
      {
        "matcher": "Edit|Write",
        "hooks": [{ "type": "command", "command": "speckit-ls hook", "timeout": 10 }]
      }
    ]
  }
}
```

After an edit that cites a requirement the feature does not define, the
agent sees:

```text
speckit-ls check --strict: 1 diagnostic in specs/004-agent-queries
specs/004-agent-queries/plan.md:12:5: undefined FR-404 is not defined in 004-agent-queries
```

Claude Code loads hooks when a session starts, and only in a folder it
trusts: start the session after adding the hook, and accept the folder-trust
prompt, or the hook is skipped without a message.

If `speckit-ls` is not on `PATH`, the hook command fails: the edit stands,
the agent is told nothing, and Claude Code reports the failed hook to you.

A broken citation in another feature (say, a definition the edit removed that
another feature cites) shows up when that feature is next edited, or in
`speckit-ls check` in CI.

This repository runs its own release build instead
(`"${CLAUDE_PROJECT_DIR}"/target/release/speckit-ls hook`), so agents check
specs with the version being built; run `cargo build --release` before
starting the session.
