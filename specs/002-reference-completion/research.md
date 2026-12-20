# Research: Reference Completion

Decisions behind [plan.md](./plan.md). Each one names the requirement it serves.

## R1. Recognition stays as it is

**Decision**: Feature 001's grammar and parser do not change. The completion
handler reads the text before the cursor with its own prefix rules
([contracts/completion.md](./contracts/completion.md)), so `001:` then `FR-` is
read as a namespace plus an id prefix there, while the parser keeps reading it
as a reference to a data-model entity named "FR".

**Rationale**: The `undefined` warning on `001:` then `FR-` is one case of a
general one: every half-typed reference (a namespace and the first letters of
an entity name, or `FR-` before its digits
reach a defined id) is undefined until it is finished, as in any language
server. Changing the grammar for that case alone would not remove the
others. It would also change recognition, which by the constitution is a
grammar change, a corpus snapshot change and possibly a `feat!:`, for a
warning that disappears when the reference is finished or completed. Keeping
the parser unchanged meets SC-005 (001's tests pass unchanged) by
construction.

**Alternatives considered**: An `id-context`-style rule that a qualified
`entity-name` followed by `-` is not a reference. Rejected for the reasons
above. Suppressing diagnostics near the cursor: the server does not know where
the cursor is when it publishes diagnostics.

## R2. When completion answers (FR-001, SC-003)

**Decision**: The server answers only when the token ending at the cursor
matches a production of the prefix grammar in
[contracts/completion.md](./contracts/completion.md). Ids start with their
kind letters in capitals (`FR`, `NFR`, `SC`, `US`, `CHK`) or `T` and a digit.
A bare namespace must be at least two characters and the start of a feature
directory name in the document's `specs/` root. Lower-case words, single
capitals and numbers that start no feature name get no items.

**Rationale**: Ids are upper case and prose is mostly lower case, so the kind
letters are a cheap and reliable test. Numbers are the risk: `10 ms` or `2026`
in prose would offer namespaces if any digit started one. Requiring a match
against real directory names and two characters keeps prose quiet. SC-003
measures it on the corpus, and the two-character floor is the one value to
tune if it fails.

**Alternatives considered**: Use the request's `triggerKind` and answer bare
numbers only on manual invocation. Rejected: VS Code sends `Invoked` for
as-you-type suggestions too, so the two cannot be told apart.

## R3. The server filters; clients don't (FR-002, FR-003, FR-010)

**Decision**: The server applies the matching rules (R4). The list is marked
`isIncomplete: true`, and every item's `filterText` is the text its range
covers at request time. Each item carries a `textEdit` over that range.

**Rationale**: A bottom-up item for `FR-003` in feature 001 inserts
`001:FR-003` over the typed `FR-003`. A client that filtered on the inserted
text would drop it, since `001:` is not what was typed. Value matching (`FR-1`
matches `FR-001`) is not a prefix match either. With the typed text as
`filterText`, the client keeps every item the server sent. `isIncomplete`
makes the client ask again on the next keystroke, so narrowing stays the
server's job. The latency budget (SC-002) allows a request per keystroke.

**Alternatives considered**: Return full lists and let clients filter on
`filterText` set to the inserted text. Rejected: it breaks bottom-up items and
value matching.

**Risk**: How Neovim's built-in completion re-filters between requests has
changed across 0.11, 0.12 and 0.13. The Neovim e2e test runs on all three
(FR-010); if one version drops items while typing, the plan is revisited
then, not guessed now.

## R4. Matching ids (FR-002, spec assumptions)

**Decision**: Each feature has a *spelling* per kind of id: the digit width
most of its definitions and its own citations use, and for stories whether
`US` is followed by a dash. A feature that shows none keeps the canonical
spelling (`Key::display`: three digits, stories unpadded).

A typed id prefix matches an entity of the same kind:
- when the typed digits do not start with `0`, by 001's value rule: they are
  a prefix of the entity's number without leading zeros. Typing `FR-` and
  `1` offers the requirements numbered 1, 10 to 19, and 100 and up;
- when they start with `0`, as a padded spelling: the entity's number,
  padded to the typed digits' width or to the feature's width (three digits
  when it shows none), starts with them. Typing `FR-` and `00` offers
  requirements 1 to 9, `FR-` and `001` offers requirement 1 only, not 10 to
  19, and `FR-` and `013` reaches requirement 1301 in a feature that writes
  five digits. Stories follow the same rule.

Inserted ids use the feature's spelling (one digit in openelis' features
that write them so, five in traderX's, `US-` with a dash where stories are
cited that way), unless that spelling would not name the entity, as a story
number of four digits would not; then the canonical spelling.

**Rationale**: The value rule (an id with fewer zeros cites the same entity)
is 001's and keeps short typing working. Read as a value, typed zeros said
nothing, so a whole padded id offered every number it was a prefix of:
`FR-` and `001` also offered 10 to 19. Ids in the corpus are written one,
three, four or five digits wide, and a fixed width would break the wider
ones, so the width comes from the feature. Inserting in the feature's
spelling keeps a reference reading like the ones around it.

**Alternatives considered**: Dropping the value rule whenever the typed
digits start with `0`. Rejected: in a five-digit feature, `FR-` and `013`
would no longer reach requirement 1301. Keeping the value rule for zeros and
only rewording the requirements. Rejected: the extra items stay.

## R5. Insert forms (FR-005, FR-006)

**Decision**: An item for entity *e* in feature *F*, offered in document *d*:

1. If *d* is in *F*, insert the bare id.
2. Otherwise insert `<number>:<id>` when *F*'s number is unique in the root,
   else `<directory name>:<id>`, provided that namespace matches the
   `namespace` production and resolves to *F* alone.
3. If no namespace names *F* alone, offer no item for *e*. A directory without
   a number (`amr`), or a shared number whose full name has capitals, can't be
   named by 001's grammar.

Data-model entities and documents at the top of `specs/` always take form 2.
The story phrase (`User Story 1`) is never inserted; stories insert as `US1`.

**Rationale**: FR-006 forbids inserting a reference that does not resolve to
the chosen entity, so an entity that can't be named is better left out than
offered wrongly. At the top of `specs/` a bare id resolves only while one
feature defines it, and it breaks as soon as another feature adds the same
id. A qualified form keeps resolving.

**Note**: A feature that defines the same id twice still gets one item,
marked as duplicated (spec edge case). Its insert resolves with the
`ambiguous` definition diagnostic, which FR-006 does not exclude.

## R6. Story markers (FR-007)

**Decision**: When the cursor is inside `[`…`]` after a task id on a
`tasks.md` task line, the handler offers only the document's feature's
stories, as `US<n>`, and replaces only the id inside the brackets.

## R7. Editors (FR-010)

**Decision**:
- **Trigger characters**: the server registers `:`, `-` and the digits
  `0`–`9`.
- **VS Code**: needs no change. vscode-languageclient registers the provider
  from the server's capabilities. VS Code turns quick suggestions off for
  Markdown by default, but trigger characters still open the list, which is
  why the server registers them. The extension does not change the user's
  Markdown settings.
- **Neovim**: `editors/nvim/lsp/ledger_lsp.lua` gains an `on_attach` that
  calls `vim.lsp.completion.enable(true, client.id, bufnr, { autotrigger = true })`,
  available from 0.11. `docs/Editor-Setup.md`'s config-only snippet gets the
  same line.

**Rationale**: Neovim's autotrigger fires on the server's trigger characters
only, so `FR-`, `001:` and the digits of `T01` open the list there too.
Overriding `on_attach` remains the way to opt out, for people who use a
completion plugin instead.

**Alternatives considered**: A `LspAttach` autocommand in
`plugin/ledger_lsp.lua`. Rejected: the docs lead with a config-only setup that
never loads the plugin file.

## R8. Item contents (FR-004)

**Decision**:
- `label`: the inserted text.
- `labelDetails.description`: the feature name, for clients that declare
  `labelDetailsSupport`; others get the name at the start of `detail`, since
  they ignore `labelDetails`.
- `detail`: the definition's first line.
- `documentation`: the hover Markdown for that definition.
- `kind`: `Reference`, or `Module` for namespaces.
- `sortText`: puts the current feature first, then ids by canonical order,
  then features by name (R10).

**Rationale**: The same `describe` function produces the documentation and
the hover text, so the two cannot drift. If SC-002 fails on large features,
documentation moves to `completionItem/resolve`.

**Outcome**: It did. On speckit-companion, typing `T00` matches 1,096
items, and inline documentation made the answer 900 KB, 40% of it
documentation; p95 was 14 ms. With documentation on resolve, and `sortText`
as a rank rather than the composite key, the answer is about 590 KB.

## R9. Measuring (FR-011, SC-001, SC-002, SC-003)

**Decision**:
- **Benchmark**: `benches/lsp.rs` gains a `completion` operation, timed at the
  end of each sampled reference's id with the id's last character removed.
- **SC-001 and SC-003**: `tests/corpus.rs` gains a round-trip test and a prose
  test. They are described in [quickstart.md](./quickstart.md).

## R10. A cap of 200 items, ids first (FR-012, SC-002)

**Decision**: An answer holds at most 200 items. They are ordered current
feature first, then by id, then by feature name, and the first 200 are kept.

**Rationale**: With documentation on resolve, p95 on speckit-companion was
still 10.1 to 12.2 ms over five runs, because a short prefix matches up to
1,935 items there. The answer's size grows with the number of features, so
a larger budget would fail again on a larger repository; a cap bounds it
(3.6 ms p95 in a trial). Replaying every resolving reference in the corpus
one character at a time, a 200-item cap cuts 61% of answers on
speckit-companion, 30% on openelis and skills-viewer, 15% on traderX and none
on spring-react-demo, and on speckit-companion it keeps cutting until the id
is complete. Ordered feature by feature, a cut list would hold every match of
the first twenty or so features and none of the rest; ordered by id, it
shows each feature's closest ids, so at `FR-` and `00` every one of
speckit-companion's 146 features appears.

**Alternatives considered**: A completion budget of its own (20 ms), keeping
every item. Rejected: it grows with the repository, and editors re-filter
and redraw the whole list on each keystroke. A shorter `detail`. Rejected: it
stays near the budget and makes every item worse.

