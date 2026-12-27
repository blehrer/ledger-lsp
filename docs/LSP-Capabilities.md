# LSP Capabilities

What the Language Server Protocol lets a server offer, which of those
speckit-ls declares, and which might be worth a feature spec. This is a
research note, written from protocol version 3.17. Check the
[specification](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/)
before relying on a detail.

## How the negotiation works

1. The editor starts the server and sends `initialize` with its **client
   capabilities**: what it can display and handle. Examples: Markdown in
   hovers, snippets in completion, registering file watchers later.
2. The server answers with its **server capabilities**: which requests it
   handles, and options for them, such as the characters that open the
   completion list.
3. Each side uses only what both support. A server can turn a feature on later
   with `client/registerCapability`; speckit-ls does this for file watching.

## What speckit-ls declares

| Capability | speckit-ls |
| --- | --- |
| `textDocumentSync` | Full text on every change |
| `definitionProvider` | Yes |
| `referencesProvider` | Yes |
| `hoverProvider` | Yes, Markdown |
| `callHierarchyProvider` | Yes: what cites the item at the cursor (incoming calls) and what it cites (outgoing calls), step by step ([spec 005](../specs/005-citation-walk/spec.md)), through contract files too ([spec 008](../specs/008-citable-contracts/spec.md)) |
| `workspaceSymbolProvider` | Yes: definitions in every feature, by id (`FR-003`, `001:FR-003`), by any part of an entity's name, or by feature (`001`); at most 200 ([spec 004](../specs/004-agent-queries/spec.md), FR-016) |
| `codeActionProvider`, `executeCommandProvider` | Only for a client that sends `copyPrompt` in its initialization options: "What could a change here affect?" copies a prompt ([spec 006](../specs/006-related-places/spec.md)) |
| Diagnostics | Pushed with `textDocument/publishDiagnostics`, which needs no capability |
| `workspace/didChangeWatchedFiles` | Registered after `initialized`, when the client supports it, for Markdown and for `contracts/` folders |
| `completionProvider` | Yes: references, triggered by `:`, `-` and digits; documentation on `completionItem/resolve` ([spec 002](../specs/002-reference-completion/spec.md)) |

## The other server capabilities

### Navigation

| Capability | What it does | For speckit-ls |
| --- | --- | --- |
| `documentSymbolProvider` | The outline of the open file | A spec's requirements, criteria and stories in the outline view |
| `documentHighlightProvider` | Highlights the other uses of the symbol under the cursor in the same file | Cheap, since references already finds them |
| `documentLinkProvider` | Makes ranges clickable | A namespace could link to its feature's `spec.md` |
| `typeHierarchyProvider` | Parent and child types | Could show a story and its tasks |
| `declarationProvider`, `typeDefinitionProvider`, `implementationProvider` | Variants of go-to-definition for programming languages | No fit |

### Inline information

| Capability | What it does | For speckit-ls |
| --- | --- | --- |
| `codeLensProvider` | A clickable line above a range | "Used in 3 places" above a definition |
| `inlayHintProvider` | Faint text inside a line | A reference's title after it |
| `semanticTokensProvider` | Highlighting chosen by the server | Color references by whether they resolve |
| `signatureHelpProvider`, `inlineValueProvider`, `colorProvider`, `monikerProvider` | Function arguments, debugger values, color pickers, cross-index ids | No fit |

### Editing

| Capability | What it does | For speckit-ls |
| --- | --- | --- |
| `renameProvider` | Renames a symbol and every reference to it | Rename an entity across features; the riskiest to get right |
| More code actions | Quick fixes and refactors | Rewrite an `ambiguous` reference with the full directory name |
| `documentFormattingProvider`, `documentRangeFormattingProvider`, `documentOnTypeFormattingProvider` | Formatting | Not ours; Markdown formatters do it |
| `foldingRangeProvider` | Foldable regions | Editors already fold Markdown headings |
| `selectionRangeProvider`, `linkedEditingRangeProvider` | Expand selection; edit several ranges together | No fit |

### Plumbing

| Capability | What it does | For speckit-ls |
| --- | --- | --- |
| `positionEncoding` | How columns are counted | UTF-16, the default every client supports |
| `diagnosticProvider` | Pull diagnostics: the editor asks for them | Not needed while push works |
| `workspace.workspaceFolders` | Folders added to or removed from a multi-root workspace | Would let roots change without a restart |
| `workspace.fileOperations` | Files created, renamed or deleted from the editor | Needed if rename should move files |
| `notebookDocumentSync` | Jupyter-style notebooks | No fit |

Progress reporting (`window/workDoneProgress`) is a client capability rather
than a server one. With it the server could show "indexing specs" during the
first scan.

## While indexing, and on failure

- The first scan runs in the background. Requests are answered at once from
  the open documents, and diagnostics are published when the scan is done.
- A handler that panics fails only its own request, with error `-32603`
  (InternalError), and logs the panic message to the client. A file whose
  parse panics during the scan is logged and left out.

## Client capabilities that matter here

| Client capability | Why it matters |
| --- | --- |
| `textDocument.hover.contentFormat` | Hover text is Markdown. Both supported editors render it. |
| `textDocument.completion.completionItem.labelDetailsSupport` | Completion puts the feature name in `labelDetails`; for a client without it, `detail` starts with the name instead. |
| `textDocument.completion.completionItem.snippetSupport` | Unused: completion inserts plain text. |
| `workspace.didChangeWatchedFiles.dynamicRegistration` | Checked before file watchers are registered. |

## Candidates for a spec

1. Document symbols: an outline per file.
2. Code actions: a quick fix for `ambiguous` references.
3. Inlay hints or code lenses: titles inline, or how often an entity is used.
4. Rename across features: the largest and riskiest.

## Implementation ideas for later

Techniques that Rust language servers often use. None pays for itself in
speckit-ls yet; each is noted with the change that would make it worth it.

| Idea | What it is | Worth it when |
| --- | --- | --- |
| Rope for document text (for example the `ropey` crate) | Text stored as a balanced tree of chunks: cheap edits in the middle of a file, and fast conversion between byte offsets, lines and UTF-16 columns | The server moves from full to incremental `textDocumentSync`, or indexes large non-Markdown files (spec 003) |
| `DashMap` for shared tables | A concurrent hash map split into shards, so requests read and write without one global lock | Benchmarks show requests waiting on the `RwLock<State>` in `src/server.rs`, for example when long scans overlap with editing |
