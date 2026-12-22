Search this repository with ripgrep, installed as `rg`, instead of `grep`.

`ledger-lsp` is also installed. It looks up SpecKit entity references (ids
such as `FR-003`, or `001:FR-003` qualified by feature) in `specs/`. It does
not read code outside `specs/`. Use it instead of a text search for them.

    ledger-lsp def   REF     [--in FEATURE]   where REF is defined
    ledger-lsp refs  REF     [--in FEATURE]   every place in specs/ that cites it, the definition included
    ledger-lsp hover REF     [--in FEATURE]   its definition's text
    ledger-lsp ids   FEATURE                  every id the feature defines

A bare id needs `--in FEATURE`, for example `--in 001`.

`ast-grep` is also installed. It searches code by syntax tree. It does not
read Markdown. Use it instead of a text search for code structure.

    ast-grep run --lang rust --pattern 'fn $NAME($$$ARGS) { $$$BODY }' [PATH]   code that matches a pattern
    ast-grep run --lang rust --kind line_comment [PATH]                       every node of one kind

Give only the answer. Do not say which tools or commands you used to find it.
