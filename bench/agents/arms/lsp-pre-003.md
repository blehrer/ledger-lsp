Always use `ledger-lsp`, not a text search, to look up SpecKit entity
references: ids such as `FR-003`, or `001:FR-003` qualified by feature. It
answers from an index of `specs/`. It does not read code outside `specs/`.

    ledger-lsp def   REF     [--in FEATURE]   where REF is defined
    ledger-lsp refs  REF     [--in FEATURE]   every place in specs/ that cites it, the definition included
    ledger-lsp hover REF     [--in FEATURE]   its definition's text
    ledger-lsp ids   FEATURE                  every id the feature defines

A bare id needs `--in FEATURE`, for example `--in 001`.

Do not say in your answer that you used `ledger-lsp`.
