# Implementation Plan: Entity References in Code and Config Files

**Branch**: `claude/spec-003-code-refs-179773062520318` (spec directory `003-code-references`) | **Date**: 2026-12-22, rebased on 0.4.0 on 2026-12-23 | **Spec**: [spec.md](./spec.md)

## Summary

Comments and strings in 21 source and config file types become places where
001's references count. Each file is parsed with a bundled tree-sitter
grammar, and every byte outside its comment and string regions is masked to
a space. 001's own reference scanner then runs on the masked text, so the
recognized forms are 001's by construction (research R6). Code files cite
entities and define none, so definition, references, hover, diagnostics,
completion and `check` work on them through the existing `Workspace` with
no second resolver.

Two server changes come first:
- The move from the unmaintained `tower-lsp` 0.20 to `tower-lsp-server` 0.23,
  which the maintainer chose (R1).
- A first scan on a blocking thread with the existing `adopt` swap
  (FR-015, FR-016), and a panic guard with lock recovery (R2, R3).

A byte prefilter skips files that can't hold a reference, which brings the
largest corpus repository from 11.2 s to 1.2 s of parsing (R8). See
[research.md](./research.md) for the decisions,
[contracts/code-regions.md](./contracts/code-regions.md) for where
references count, and [contracts/server.md](./contracts/server.md) for
behavior while indexing.

## Technical Context

**Language/Version**: Rust stable (edition 2024). mise pins 1.97, and
`tree-sitter` 0.27 needs 1.90.

**Primary Dependencies**:
- `tower-lsp-server` 0.23, which replaces `tower-lsp` 0.20 (R1).
- `tree-sitter` 0.27 and 20 grammar crates on `tree-sitter-language` 0.1
  (R4), plus the Go-template grammar vendored at a pinned commit and built
  with `cc` (R5).
- The existing `ignore`, `regex`, `aho-corasick`, `tokio` and `serde_json`.

**Storage**: N/A: an in-memory index, as in 001. Only files that pass the
prefilter are stored (R8, R10).

**Testing**:
- `tests/lsp.rs`: stdio e2e for every story, on `tests/fixtures/code/` (one
  fixture per language, SC-001) and malformed files.
- `tests/check.rs`: `check` on code citations (FR-008).
- `tests/corpus.rs`: whole-checkout corpus, a code snapshot, and the gold
  set (SC-002). The Markdown snapshot stays unchanged (SC-005).
- `editors/nvim/test`, `editors/vscode/src/test`: hover in non-Markdown files
  (SC-004).
- Unit tests only for the panic guard and lock recovery, which the LSP
  surface can't reach (R3).
- `benches/lsp.rs`: index time with code, operations from code, and hover
  while indexing (FR-014).

**Target Platform**: Linux, macOS and Windows, as in 001. Building now needs
a C compiler, which the native release runners have (R4).

**Project Type**: CLI language server

**Performance Goals**:
- SC-003: initial index of openelis, code included, under 2 s on the CI
  runner. Measured at 1.2 s of parsing on 4 cores in a container, single
  threaded (R8).
- Definition, references and hover from code within 001:SC-002 (10 ms p95),
  including during indexing.
- Diagnostics after an edit within 50 ms p95 (R9).

**Constraints**:
- One binary with no runtime grammar loading (FR-011).
- References take exactly 001's forms, with no new syntax (FR-001).
- Editor text wins over the disk while a document is open (FR-016).
- Spec 003 implementation starts after spec 004's task set is tagged
  `agent-tasks-v1`. The tag is on `0e468aa` (2026-12-22).

**Scale/Scope**: The largest corpus repository has 9,821 files of listed
types (112 MB). 489 of them can hold a reference (7.8 MB). The 21 types map
to 20 grammar crates plus a vendored Go-template grammar for Helm (R5).

## Constitution Check

| Principle | How this plan meets it |
| --- | --- |
| I. Grammar is the contract | Where references count is a new grammar file, `contracts/grammar/code.bnf` (from [contracts/code-regions.md](./contracts/code-regions.md)). It goes in with `src/code.rs` and its `// grammar:` markers in one commit, and `grammar_rules` reads both files. The reference forms stay 001's productions, unchanged. |
| II. Prove it on real specs | The corpus is fetched whole, so its code is tested. Code references get their own snapshot, and a hand-checked gold set gates SC-002. The Markdown snapshot is byte-for-byte unchanged (SC-005). |
| III. Test behavior | Every story is tested over stdio and in both editors. The only unit tests are for the panic guard, which the LSP surface can't reach without a real bug (R3). |
| IV. Measured latency | `bench` adds index time with code, operations from code citations, and hover while indexing, published as before with machine and corpus revision. |
| V. Simplicity | One masking step reuses 001's scanner. Helm uses the standard tree-sitter injection (included ranges) instead of a second masking mechanism (R5). No reverse index, debounce, `arc-swap`, `DashMap` or parallel walk until a measurement asks (R10). |
| Delivery Constraints | **Amendment**: "`tower-lsp`" becomes "`tower-lsp-server`" in the migration commit, and the constitution goes from 1.6.0 to 1.7.0, with the reason in the commit (R1). It is still a single static binary. |
| Task Conventions | No new task. `fetch:corpus`, `test:corpus` and `bench` change behavior, not names. |
| Secrets and CI Permissions | No new secret or permission. The corpus job caches a larger `.corpus/`. |
| Documentation Conventions | Neovim docs and tests keep `${NVIM_APPNAME:-nvim}` and `NVIM_APPNAME=nvim.ledger-lsp`. |

**Gate**: passes, with the Delivery Constraints amendment made in the
migration commit.

**Re-check after Phase 1**: The contracts add no syntax, setting or new
LSP method. The only new dependencies are R1's framework and R4's grammars,
both covered above. Every scenario in [quickstart.md](./quickstart.md) has
an automated test. The gate still passes. Helm follows the maintainer's
choice of a vendored Go-template grammar (R5), so every type is recognized
by a bundled tree-sitter grammar, as the spec assumes.

## Project Structure

### Documentation (this feature)

```text
specs/003-code-references/
├── spec.md
├── planning-notes.md        # inputs, decided in research.md
├── plan.md                  # this file
├── research.md              # R1–R13
├── data-model.md            # Language, Code File, Citation Region, server state
├── quickstart.md            # validation scenarios
├── contracts/
│   ├── code-regions.md      # file types, region kinds, EBNF for code.bnf
│   └── server.md            # behavior while indexing and on failure
├── checklists/
│   └── requirements.md
└── tasks.md                 # /speckit-tasks
```

### Source Code (repository root)

```text
Cargo.toml                   # tower-lsp-server, tree-sitter, grammar crates, cc (build)
build.rs                     # new: compiles vendor/tree-sitter-gotmpl (R5)
vendor/tree-sitter-gotmpl/   # new: parser.c, parser.h, LICENSE, README (pinned commit)
src/
├── lib.rs                   # re-exports ls_types once for every module
├── server.rs                # migration; Arc state; background scan; guard; watchers for code
├── code.rs                  # new: Language table, region walk, masking, Helm injection, prefilter
├── syntax.rs                # scan_refs takes the masked line and the original line
├── workspace.rs             # classify code files and their roots; parse-then-swap; defs-changed flag
├── check.rs, query.rs       # import path only
└── main.rs                  # unchanged
specs/001-ledger-lsp/contracts/grammar/
├── code.bnf                 # new (from contracts/code-regions.md)
└── README.md                # row for code.bnf
.specify/memory/constitution.md  # Delivery Constraints amendment (1.7.0)
tests/
├── fixtures/code/           # new: one file per language, plus malformed/
├── lsp.rs                   # stories 1–3, indexing, failure
├── check.rs                 # FR-008
├── corpus.rs                # code snapshot, gold set
├── corpus/code-gold.txt     # new: SC-002
└── common/client.rs         # import path
scripts/corpus.sh            # whole checkouts
benches/lsp.rs               # FR-014 rows
editors/nvim/lsp/ledger_lsp.lua    # filetypes, root_dir for code
editors/nvim/test/e2e.lua          # hover in a .py fixture; no attach without specs/
editors/vscode/src/extension.ts    # pattern selectors, watcher
editors/vscode/src/test/           # hover in .ts, attach to .kt
docs/Reference-Syntax.md, docs/Editor-Setup.md, docs/LSP-Capabilities.md, README.md
```

**Structure Decision**: One new module, `src/code.rs`, holds everything
specific to languages: the file-type table, the region walk, masking, the
Helm injection and the prefilter. `workspace.rs` asks it for a masked text and a
language, and otherwise treats code files like Markdown files with no
definitions.

**Commit order** (for `/speckit-tasks`):
1. Migration to `tower-lsp-server` and the constitution amendment, with no
   behavior change.
2. Background scan and panic guard, with their tests. This is FR-015 and
   FR-016 for Markdown already.
3. `code.bnf` with `src/code.rs` for one language, end to end.
4. The remaining languages, fixture by fixture.
5. Editors, corpus, benchmark and docs.

## Complexity Tracking

No violations. The Delivery Constraints change is an amendment, made in the
migration commit (R1).
