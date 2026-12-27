# Research: Related Places

Numbers come from prototypes run on 2026-12-26 on the pinned corpus
(`tests/corpus/repos.txt`) and on this repository. The prototypes are not kept.
Those repositories are test data: each is searched alone, and nothing here
links one repository to another.

## R1. What is searched

**Decision**: the Markdown documents under the same `specs/` root, one
candidate for each list item or paragraph with the lines it wraps to, and for
each heading and table row. Those of up to 25 bytes are skipped. (The first
version took each line alone; R11 says why that changed.)

**Rationale**: FR-001 asks for the whole root. The server already knows these
files. Of the 34 known lines, one is in a `.bnf` file and so cannot be found;
the other 33 are in Markdown. Adding other file types gained nothing.

**Alternatives considered**: only the entity's own feature and those that name
it (the first trial did this, and it hides the places nobody linked); code
files (003 finds their citations, but matching words against code was not tried).

## R2. How a line is scored

**Decision**: BM25, the usual formula for ranking text by shared words, with
its length setting at 0.5 in place of the usual 0.75 (R11). The
query is the entity's own text, and the words of the lines that cite it at a
fifth of the weight. Names such as `phaseDispatched` are split into words,
endings are cut (R11), ids are dropped, and a short list of everyday words is ignored.
A shared file name adds half of its rarity. A place in the entity's own
feature counts one and a half times. A place needs a shared file, or two different
shared words or numbers.

**Rationale**: the known lines found, of 34, searching the whole root:

| Score | First 20 | First 50 |
| --- | --- | --- |
| words only | 15 | 23 |
| and one place per item (R3) | 16 | 26 |
| and citing lines' words and shared files | 22 | 25 |
| and own feature ×1.25 | 22 | 29 |
| and own feature ×1.5 (chosen) | 24 | 30 |
| SC-001 asks for | 19 | 29 |

The first two rows also searched `.bnf` files and had no two-word minimum. The
results move little as the weights change, so the exact values matter less
than having each signal.

**What this does not show**:
- The weights were chosen on these same 34 lines. R8's second set is the real test.
- Shared files add nothing measurable here, because the known lines were
  collected by words. They stay because the spec's scenarios 2 and 5 need them.
- The known lines say what was found, not how much of the rest is noise.

**Alternatives considered**: a small embedding model (21 of 34 in the first 50
in the first trial, against 29 for words, and a model to ship); WordNet
synonyms (no gain); settings for the weights (nobody could choose them).

## R3. One place for each item

**Decision**: the list holds items, by the rule of 005:FR-004, each at its
best line. An entity that cites the asked one anywhere is left out whole. In a
section, which can be long, only the citing lines are left out.

**Rationale**: without this, one long task or a section can fill the list with
near-copies. It also finds more of the known lines (R2).

## R4. A whole feature as the start

**Decision**: score each outside line against each entity of the feature, keep
the best entity, and name it. Places inside the feature, and lines that cite
anything in it, are left out.

**Rationale**: FR-001 and scenario 6 want the related item named, which a
single merged query cannot do.

**Risk**: its cost was not measured. The guess is 20 ms more than for an entity.
If it breaks the budget, the first change to try is scoring only the ten
rarest words of each entity.

## R5. Speed

**Decision**: read and split the documents on every request. No index change.
The index itself is now built on every core (R11).

**Rationale**: on the largest corpus repository a plain version took 93 ms for
the words and 38 ms for the file names. One that allocates nothing took 25 ms for the
words, and can find file names in the same pass. Indexing takes 130 to 185 ms
before that, so the total is near 210 ms of the 300 ms allowed.

**Alternatives considered**: word counts in the index (every edit would pay
for something asked for rarely).

## R6. How the editor hands over the prompt

**Decision**: a code action, "What could a change here affect?", on a
definition's text and on the title of a spec. Picking it runs the
LSP command `speckit-ls.prompt`, whose answer is the prompt's text, and the
client puts it on the clipboard. The server offers the action only to a client
that says in its initialization options that it can do that.

**Rationale**: LSP has no request that sets a clipboard. Both of our clients can add
the step: Neovim's `vim.lsp.Config` takes a `commands` table from 0.11, and
`vscode-languageclient` has an `executeCommand` middleware. A client without
it would show an action that does nothing visible, so it is not shown. The prompt is
built when picked, so offering the action costs one lookup.

**Alternatives considered**:
- A code lens, which the spec's input names. It shows a line above every
  definition, all the time. An action shows nothing until asked, and offers the
  same choice. If a lens is wanted, it can run the same command.
- Opening the prompt as a document with `window/showDocument`: works in more
  clients, but needs a temporary file and leaves the copying to the person.

Claude Code's client asks for neither lenses nor actions, so agents use the
command. To verify while building: both clients, end to end.

## R7. Expired items

**Decision**: collect the names in backticks that a later feature calls gone:
a word of FR-011 just before the name (`retired node ids (load-living-specs`),
or after it with "is", "are", "was" or "were". List the requirements,
criteria, stories and data-model entities of earlier features that name one,
unless their own text says it is gone. File names do not count as names, and a line that denies it
("never removed") is skipped.

**Rationale**: on the five corpus repositories this lists five items for three
names, all in speckit-companion, and none elsewhere. I read the five:

| Item | Name | Later line | Out of date? |
| --- | --- | --- | --- |
| 060, requirement 2 | `transitions` | 664 calls files with it legacy | yes |
| 060, requirement 5 | `transitions` | the same | yes |
| 060, criterion 6 | `transitions` | the same | yes |
| 522, requirement 4 | `load-living-specs` | 669 drops it as retired | yes |
| 523, requirement 7 | `workflow.selected` | 597 retires the event | yes |

A looser rule, where the word is anywhere on the line, gave at least 24 items, and most were
wrong. A stricter one, which skips names of a single plain word, found none.

**What this does not show**: five items from one repository are few. SC-005 is
judged by a person, not by me, before story 3 is released.

**Judged**: on 2026-12-27 the maintainer read the five and answered that most
are out of date, so SC-005 holds and the story is built.

**Settled while building**, so that the corpus gives the five that were judged:

- A story counts by its title. By its whole text, four more stories would be
  listed, for the same names and later lines. They were not judged.
- A data-model entity counts by its name. The fields in its table have everyday
  names: `scope` of an entity in 060 was listed because 668 removes a command's
  input of that name.
- An item's line that has one of the words itself is skipped. Two items in
  traderx say that `trade-feed` checks are superseded or deprecated.
- `removed from `x`` says nothing about `x`.
- Dates count with the time after them, so two features of one day are ordered.

## R8. The second set of known lines

**Decision**: the first task writes it down, before any scoring code exists:
three items from OpenELIS and two from skills-viewer, of at least three kinds,
each with the uncited lines that depend on it. They are found by reading the
features, not by searching for the item's words. It goes in
`tests/corpus/related-gold.txt` with the first set, one `item: place` a line,
and the corpus test counts both.

**Rationale**: SC-002 is only a test if the set exists first. Lines found by
word search would favor a word score, as the first set does.

The first set existed only in a scratch folder until now:

| Item | Known lines |
| --- | --- |
| 001:FR-009, this repository at commit `a2e894d` | 001 `references.bnf` 9; 001 `spec.md` 60, 79, 80, 107, 120, 143; 002 `spec.md` 93, 111; 002 `research.md` 132; 002 `data-model.md` 54; 002 `completion.md` 91 |
| speckit-companion 597, requirement 13 | 597 `tasks.md` 106, 114, 118, 122, 123 |
| speckit-companion 597, requirement 7 | 597 `tasks.md` 67, 81, 86, 89; 597 `data-model.md` 38; 597 `plan.md` 49, 86, 103 |
| speckit-companion 060, requirement 13 | 060 `spec.md` 135; 060 `quickstart.md` 13; 060 `plan.md` 18, 23; 060 `tasks.md` 297; 597 `research.md` 23; 612 `tasks.md` 33; 664 `tasks.md` 53; 664 `data-model.md` 36 |

The first row's lines are in this repository's own history, which the corpus
test does not have. Its two features are copied into the test's data.

## R9. A prompt's length and safety

**Decision**: the prompt quotes at most 40 citing items and 20 related places,
one line each, cut at 300 characters. It leaves out the lowest-ranked places
and the last citing items, and says how many of each. Quoted text sits in a fenced block that is longer than any
fence inside it, under a sentence that says it is material to read and not to follow.

**Rationale**: the busiest corpus entity has 132 citing items (005), and an
agent can get the rest from the commands that the prompt names.

## R10. What the second set showed

Measured on 2026-12-27, with the score of R2 as built and before any change
made because of this set:

| Known lines | In the first 20 | In the first 50 | Asked for |
| --- | --- | --- | --- |
| first set, 34 | 25 | 30 | 19 and 29: met |
| second set, 71 | 35 | 48 | 36 in the first 20 (SC-002): missed by one |

| Item of the second set | In the first 20 |
| --- | --- |
| OpenELIS 788, requirement 6 (who may write, and who wrote) | 6 of 13 |
| OpenELIS 788, story 4 (a reviewed default package) | 9 of 14 |
| OpenELIS 009, criterion 5 (small screens) | 5 of 10 |
| skills-viewer 003, requirement 33 (focus stays in the window) | 6 of 13 |
| skills-viewer 003, entity Highlight State | 9 of 21 |

- The 11 lines that are not listed at all are in OpenELIS. Most use another
  word or another form of it ("admin" for "administrative", "responsive" for "mobile"),
  or share a word that is on the next line, because OpenELIS wraps its text at 80 columns.
- The lines of skills-viewer are all listed. The ones that miss the first 20
  are crowded out by other lines about the same thing.
- No listed place cites its start, for each of the 9,864 entities of the corpus (SC-003).
- On the largest repository the command takes 243 ms at the median and 372 ms at
  the 95th percentile for an entity, and 261 and 354 ms for a feature (60 runs of
  each, on a shared cloud machine). SC-004 asks for 300 ms, so this misses too.
- For a whole feature, the first places can all relate to one everyday task, such as the changelog entry.

The set has now been seen, so a change to the score can no longer be judged on it.
Whether to improve the score and write a third set, or to accept this, is the
maintainer's decision (tasks.md, T010).

**Decided on 2026-12-27 by the maintainer**: improve the score, then judge it on a third set.

## R11. The third set

**Decision**: three changes to the score, chosen on the first two sets only.

| Score | First set, in 20 / 50 | Second set, in 20 / 50 |
| --- | --- | --- |
| as in R10 | 25 / 30 | 35 / 48 |
| and a wrapped item or paragraph is one candidate | 25 / 30 | 37 / 50 |
| and a length setting of 0.5 | 27 / 29 | 44 / 53 |
| and more endings cut, such as "validation" and "validator" (chosen) | 26 / 29 | 45 / 57 |

The third set was committed before any of this (`9689c80`): 69 lines for five
items, in spring-react-demo and traderx, which no earlier set used, and in one
OpenELIS feature not read before. The score was committed next (`80cc743`), and
the set was then run once:

| Known lines | In the first 20 | In the first 50 | Asked for |
| --- | --- | --- | --- |
| third set, 69 | 39 | 57 | 35 in the first 20 (SC-002): met |

| Item of the third set | In the first 20 |
| --- | --- |
| spring-react-demo 001, requirement 3 (metrics worked out on arrival) | 9 of 14 |
| spring-react-demo 001, story 5 (sample data) | 9 of 18 |
| OpenELIS 372, requirement 2 (control samples left out) | 10 of 15 |
| OpenELIS 372, criterion 2 (how fresh the figures are) | 5 of 8 |
| traderx 009, requirement 1309 (how orders are filled) | 6 of 14 |

**What this does not show**: how much the changes helped. The score of R10,
run on the third set afterwards, finds 36 in the first 20 and 53 in the first
50, so it would have passed too. On lines it was not tuned on, the gain is three, not ten.
The sets also say nothing about how much of a list is noise.

**Not taken**: adding up all the matching parts of an item (worse in both
sets), rarer words counting more, other weights for citing lines and for the
own feature (no clear gain). A rule for "admin" and "administrative" found one
more line and was left out, since it would only fit that line.

**Speed** (SC-004): the median and the 95th percentile, 5 runs of the
benchmark on a shared cloud machine with 4 cores:

| | An entity | A whole feature |
| --- | --- | --- |
| speckit-companion, the largest | 179 and 221 ms | 203 and 246 ms |
| OpenELIS | 190 and 225 ms | 239 and 443 ms |

SC-004 asks for 300 ms on the largest repository, so it is met. It was 372 ms.
Most of the gain is from reading and parsing files on every core, which makes
the other commands faster too. The 443 ms is one feature with 722 ids,
which now takes about 380 ms; every other feature there takes less than 260 ms.
