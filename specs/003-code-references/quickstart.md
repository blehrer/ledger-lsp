# Quickstart: Entity References in Code and Config Files

Validation scenarios for spec 003. Commands run from the repository root
after `cargo build --release`, with `L=target/release/ledger-lsp`. Region
rules are in [contracts/code-regions.md](./contracts/code-regions.md), and
behavior while indexing is in [contracts/server.md](./contracts/server.md).

## 0. Migration (research R1)

Before any recognition change: `cargo tree -i tower-lsp` finds nothing,
`cargo tree -i tower-lsp-server` shows 0.23, and `mise run check` passes
with every test of 001, 002 and 004 unchanged (SC-005).

## Story 1: trace a requirement into the code

Fixture: `tests/fixtures/specs/` with one source file for each language under
`tests/fixtures/code/`. Each file has `001:FR-001` in a comment, the same id
in a string, and the same text in code outside both (SC-001).

1. Find references on the definition of FR-001 in
   `tests/fixtures/specs/001-photo-albums/spec.md`: the list has two
   locations in each code fixture (comment and string) and none at the
   code occurrence.
2. Template strings (TypeScript, Python, Kotlin, Groovy, C#, Terraform, Bash,
   Helm): an id inside an interpolation is not listed, and the literal text
   on either side of it is (FR-003).

Automated in `tests/lsp.rs`, over stdio.

## Story 2: navigate from code to the spec

1. Hover on `001:FR-001` in a code fixture: the text equals the hover on the
   same reference in Markdown (FR-005).
2. From a file outside `specs/`, definition on bare `FR-002` (only feature
   001 defines it) lands on that definition. On bare `FR-001` (several
   features define it), it offers every definition, and the file shows
   `ambiguous` as a hint.
3. A JSON file in `specs/001-photo-albums/contracts/` resolves a bare id in
   feature 001 (FR-004).

## Story 3: stale citations

1. A comment citing an id that feature 001 doesn't define shows `undefined`.
   A comment citing a feature that doesn't exist shows `undefined-parent`
   (FR-007).
2. `$L check tests/fixtures` reports both with file, line and code, and
   exits 1 (FR-008).

## Story 4: editors

1. `mise run test:nvim`: Neovim (with `NVIM_APPNAME=nvim.ledger-lsp`)
   attaches to a `.py` fixture under the fixture root, hovers on a comment
   citation, and asserts the text. It does not attach to a `.py` file in a
   temporary directory with no `specs/`.
2. `mise run test:vscode`: the same hover in a `.ts` fixture, and a `.kt`
   fixture attaches with no Kotlin extension installed (pattern selector).

## Indexing (FR-014, FR-015, FR-016, SC-003)

1. Start the server on `.corpus/openelis` (`mise run fetch:corpus` now
   fetches whole checkouts). Send `didOpen` for a code file and `hover` on a
   citation in it before `ledger-lsp indexed` arrives: the hover is answered
   and lists the requirement. It is answered again with the same text after
   indexing.
2. While indexing, change an open document's file on disk and send the
   watched-file event: the hover still reflects the editor text. Close the
   document: it reflects the disk.
3. `mise run bench` reports the initial index including code (under 2 s on
   the CI runner for openelis), the "hover while indexing" row, and
   definition, references and hover from code citations, each under
   001:SC-002's 10 ms p95.

## Corpus (SC-002, SC-005)

`mise run test:corpus`:
- The Markdown snapshots are unchanged.
- `tests/corpus/snapshots/<repo>.code.txt` is reviewed like the Markdown
  snapshot before `mise run accept:corpus`.
- The gold set `tests/corpus/code-gold.txt` is found with at least 99%
  recall, and none of its negatives are reported.

## Failure (research R3)

- `cargo test guard`: a panicking handler body gives `-32603`, and the lock
  still serves reads afterwards.
- A fixture directory of truncated and invalid files, one per language,
  indexes to completion. Their recoverable comments still yield references.
