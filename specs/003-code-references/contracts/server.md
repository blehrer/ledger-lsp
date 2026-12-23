# Contract: Server Behavior While Indexing, and on Failure

What a client sees over LSP once spec 003 lands, on top of 001's and 002's
capabilities. It covers FR-015 and FR-016 and the panic guard (research R2
and R3). Capabilities, methods and position encoding don't change.

## Startup

1. `initialize` answers as today, with the same capabilities.
2. `initialized` returns at once. If the client supports dynamic
   registration, the server then registers `workspace/didChangeWatchedFiles`
   for `**/*.md` and for every pattern in the
   [File types](./code-regions.md#file-types) table, and starts the
   initial index in the background.
3. When the index is complete, the server sends `window/logMessage` (Info)
   `ledger-lsp indexed <N> files`, then publishes diagnostics for every
   indexed file that has any. `tests/common/client.rs` and the benchmark
   already wait for this message.

## While the initial index runs

| Client sends | Server does |
| --- | --- |
| `didOpen`, `didChange` | Indexes the editor text at once (FR-016). Publishes no diagnostics yet. |
| `didClose` | Reads the file from disk and indexes that, and the swap reads it again. |
| `didChangeWatchedFiles` | Ignores open documents. Other paths are re-read when the index is swapped in. |
| `definition`, `references`, `hover`, `completion` | Answers at once from what is indexed so far: every open document, nothing from disk yet (FR-015). Within 001:SC-002's p95 (SC-003). |

Once the index is swapped in, open documents keep their editor text, files
changed or closed during indexing are read again from disk, and complete
diagnostics are published (FR-015).

## Open documents and the disk (FR-016)

- While a document is open, a watched-file change to its path is ignored.
- On `didClose`, the file is read from disk again, or dropped if it no
  longer exists.

## Diagnostics after an edit

If the edit changed the file's definitions, the whole `specs/` root is
re-checked. Otherwise only the edited file is (research R9). As today, only
sets that differ from the last ones published are sent.

## Failure

- A request whose handler panics gets an error response with code `-32603`
  (InternalError) and the message `ledger-lsp internal error in <method>`.
  The server sends a `window/logMessage` (Error) with the panic message.
  Later requests are answered normally.
- A notification whose handler panics is logged the same way. The index
  keeps the file's previous entry.
- A file whose parse panics during the initial index is logged and left
  out. The index still completes.
- A file that is not valid in its language is still indexed, from the
  comments and strings its grammar recovers (spec edge case).
