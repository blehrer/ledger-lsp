# Corpus Eval

Every change runs against pinned clones of public Spec Kit repositories
(`tests/corpus/repos.txt`, `mise run test:corpus`):

| Repository | Files under `specs/` | Why it is here |
| --- | ---: | --- |
| finos/traderX | 272 | NFR-heavy specs, colon keys in contracts |
| DIGI-UW/OpenELIS-Global-2 | 199 | unnumbered features (`OGC-68-...`), bold-paragraph definitions, dotted ids |
| alfredoperez/speckit-companion | 761 | largest; `*.spec.md` file names |
| SpillwaveSolutions/skills_viewer | 123 | three features numbered `001`, custom checkbox states |
| mnriem/spec-kit-spring-react-demo | 7 | a clean, template-shaped project |

## Checks

All checks are deterministic. There is no model judge.

- **Snapshots.** Every diagnostic and the count of definitions and references
  per kind, per repository, are committed in `tests/corpus/snapshots/`. Any
  change in what the server recognizes shows up as a diff in review.
  `mise run accept:corpus` updates them once the diff is understood.
- **Gold checks.** Hand-verified facts about specific lines of those
  repositories (for example, skills_viewer's `001` matches exactly three
  features, and `T045` on line 120 of its tasks.md is defined despite its `[~]`
  checkbox).
- **Invariant (SC-001).** Every task's parent story either resolves or carries
  an `undefined-parent` diagnostic.

## How the grammar got here

The first run reported 1,738 `ambiguous` on OpenELIS and 996 `undefined` on
speckit-companion. Sampling each code showed false positives with distinct
causes: unnumbered feature directories, `*.spec.md`, headings and bold
paragraphs as definitions, `[~]` checkboxes, compound ids like `US-021-001`,
and keys like `cdm:position:22214:IBM`. Each became a grammar rule and a gold
check. What remains has been sampled and is real: for example, OpenELIS's `amr`
spec cites `FR-01.1` through `FR-15.3`, which no file in that feature defines.
