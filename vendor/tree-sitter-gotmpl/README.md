# tree-sitter-gotmpl

The Go-template grammar that reads Helm templates, copied from
[ngalaiko/tree-sitter-go-template](https://github.com/ngalaiko/tree-sitter-go-template)
at commit `06b2fd2ac32a7be71cdcf925eeeb868a68e2acde` (MIT, see `LICENSE`). It
is vendored because no crate of it exists and its own Rust bindings pin an old
tree-sitter (spec 003, research R5). `build.rs` compiles it.

`src/parser.c` is generated. Don't edit it. To update:

1. Check out the new commit upstream.
2. Copy `src/parser.c`, `src/tree_sitter/parser.h` and `LICENSE` here. If
   upstream has gained a `src/scanner.c`, copy it too and compile it in
   `build.rs`.
3. Check that `LANGUAGE_VERSION` in `parser.c` is one the `tree-sitter`
   crate supports (13 to 15 for 0.27).
4. Change the commit above, and run `mise run check`.
