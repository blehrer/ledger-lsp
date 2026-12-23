//! Compiles the vendored Go-template grammar (vendor/tree-sitter-gotmpl).

fn main() {
    let src = "vendor/tree-sitter-gotmpl/src";
    println!("cargo::rerun-if-changed={src}");
    cc::Build::new()
        .include(src)
        .file(format!("{src}/parser.c"))
        .warnings(false)
        .compile("tree-sitter-gotmpl");
}
