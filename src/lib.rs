//! Language server for SpecKit entity references.

pub mod check;
pub mod code;
pub mod prompt;
pub mod query;
pub mod related;
pub mod server;
pub mod syntax;
pub mod text;
pub mod walk;
pub mod workspace;

/// The LSP types, named once so a change of framework touches one line.
pub use tower_lsp_server::ls_types as lsp;
