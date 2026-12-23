# Planning Notes: Entity References in Code and Config Files

Inputs for `/speckit-plan`. They are not requirements: the plan's research
decides each one. Sources:
- a review of the server's handlers and of tower-lsp 0.20's source, on 2026-12-20;
- a generic LSP architecture answer from another agent, which the user shared for comment. Only the parts that fit ledger-lsp are kept.

## What the server does today

- **Handlers never pause.** tower-lsp runs every request handler, and reads
  every incoming message, on one task. Cancellation only acts while a handler
  waits on something, and ours never do. Definition, references and hover
  finish in under 1 ms, so that is harmless.
- **The first scan blocks everything.** It runs inside `initialized`, reading
  files from disk without pausing, so no request is answered until it ends
  (about 85 ms on the largest corpus repository today). FR-015 and FR-016
  exist because code files make this scan much larger.
- **A panic stops the server.** A panic in any handler stops the shared task,
  and the state lock's `.unwrap()` would fail every later request. The panic
  guard is listed in `docs/LSP-Capabilities.md` under "Implementation ideas
  for later".

## Ideas to evaluate

1. **A reverse index from each entity to its references.** Find-references
   scans every reference in the root today (p95 at most 0.6 ms). Code files
   multiply the references. Code lenses that count uses per definition would
   repeat the scan once per definition. A map from (feature, key) to the
   references citing it makes both cheap. It is updated when a file's
   references change.
2. **Debounced, targeted diagnostics.** Every edit recomputes diagnostics for
   every file in the root (about 4 ms today). Two options:
   - wait about 150 ms after the last change before recomputing;
   - re-check only the files whose references point at entities whose
     definitions changed, found through the reverse index.
3. **Swap in a finished index in one step.** The first scan builds a complete
   index in the background while requests read the current one (open
   documents only), then replaces it at once, for example with the
   `arc-swap` crate. The existing `State::adopt` already merges a finished
   scan with edits made meanwhile. This is one way to meet FR-015.
4. **Keep only references for code files.** The index holds every file's full
   text. Spec files need it; code files only need their references, with
   positions already converted to LSP coordinates at parse time. Open
   documents keep their text either way.
5. **The LSP framework.** Versions as published on crates.io on 2026-12-20:

   | Crate | Latest release | Notes |
   | --- | --- | --- |
   | `tower-lsp` (used now) | 0.20.0, 2023-08-11 | No release since |
   | `tower-lsp-server` | 0.23.0, 2025-12-07 (0.24.0-rc.1 on 2026-09-11) | Maintained community fork of `tower-lsp`; a small migration. **Chosen** on 2026-12-22 (research R1) |
   | `lsp-server` | 0.10.0, 2026-10-08 | rust-analyzer's message loop |

   `lsp-server` lets the server decide what runs on background threads and
   which requests go first, which is what FR-015 and FR-016 ask for. It
   means rewriting `src/server.rs`. `tower-lsp-server` keeps today's model,
   so the scan would move to a blocking thread.

## Considered and set aside

- **`pulldown-cmark` for Markdown.** It would replace 001's island grammar,
  which the constitution makes the contract. The fence fix covered the case
  that came up.
- **The rope and `DashMap`.** They are in `docs/LSP-Capabilities.md`, with the
  conditions that would make them worth it.
- **A file watcher in the server** (`notify-debouncer-mini`). The editor
  already watches files and batches changes. The one gap: an editor that
  can't register file watchers gets no disk updates. A server-side watcher as
  a fallback would close it, but this is minor.
- **Completion triggers for wikilink syntax** (`[`, `#`, `@`). They don't fit
  SpecKit ids; feature 002 chose its triggers.
