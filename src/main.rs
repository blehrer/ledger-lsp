use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version" | "-V") => {
            println!("ledger-lsp {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("check") => {
            let strict = args[1..].iter().any(|a| a == "--strict");
            let roots: Vec<PathBuf> = args[1..]
                .iter()
                .filter(|a| *a != "--strict")
                .map(PathBuf::from)
                .collect();
            let roots = if roots.is_empty() {
                vec![PathBuf::from(".")]
            } else {
                roots
            };
            ledger_lsp::check::run(&roots, strict)
        }
        Some(cmd @ ("def" | "refs" | "hover" | "complete" | "ids" | "walk" | "related" | "hook")) => {
            ledger_lsp::query::run(cmd, &args[1..])
        }
        Some("--help" | "-h") => {
            println!(
                "usage: ledger-lsp            language server on stdio\n       ledger-lsp check [--strict] [DIR]...\n                             print diagnostics, exit 1 on errors (and on warnings with --strict)\n       ledger-lsp def|refs|hover REF|CONTRACT [--in FEATURE] [--json]\n       ledger-lsp complete PREFIX [--in FEATURE] [--json]\n       ledger-lsp ids FEATURE [--json]\n       ledger-lsp walk REF|FEATURE [--cites] [--steps N] [--limit N] [--in FEATURE] [--json]\n                             what cites it, or with --cites what it cites, step by step\n       ledger-lsp related REF|FEATURE [--limit N] [--prompt] [--in FEATURE] [--json]\n                             what may depend on it and does not cite it, best first (suggestions)\n                             --prompt: a question for an assistant, with the item and what cites it\n                             answer as the server does; exit 0 found, 1 nothing, 3 ambiguous, 2 usage\n       ledger-lsp related --expired [--limit N] [--in FEATURE] [--json]\n                             what names something a later feature calls gone (suggestions)\n       ledger-lsp hook       Claude Code PostToolUse hook: strict check of the edited feature"
            );
            ExitCode::SUCCESS
        }
        _ => {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("tokio runtime");
            runtime.block_on(ledger_lsp::server::run_stdio());
            // An editor that quits during the first scan doesn't wait for it.
            runtime.shutdown_background();
            ExitCode::SUCCESS
        }
    }
}
