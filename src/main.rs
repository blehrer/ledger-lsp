use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version" | "-V") => {
            println!("speckit-ls {}", env!("CARGO_PKG_VERSION"));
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
            speckit_ls::check::run(&roots, strict)
        }
        Some(cmd @ ("def" | "refs" | "hover" | "complete" | "ids" | "walk" | "related" | "hook")) => {
            speckit_ls::query::run(cmd, &args[1..])
        }
        Some("--help" | "-h") => {
            println!(
                "usage: speckit-ls            language server on stdio\n       speckit-ls check [--strict] [DIR]...\n                             print diagnostics, exit 1 on errors (and on warnings with --strict)\n       speckit-ls def|refs|hover REF|CONTRACT [--in FEATURE] [--json]\n       speckit-ls complete PREFIX [--in FEATURE] [--json]\n       speckit-ls ids FEATURE [--json]\n       speckit-ls walk REF|FEATURE [--cites] [--steps N] [--limit N] [--in FEATURE] [--json]\n                             what cites it, or with --cites what it cites, step by step\n       speckit-ls related REF|FEATURE [--limit N] [--prompt] [--in FEATURE] [--json]\n                             what may depend on it and does not cite it, best first (suggestions)\n                             --prompt: a question for an assistant, with the item and what cites it\n                             answer as the server does; exit 0 found, 1 nothing, 3 ambiguous, 2 usage\n       speckit-ls related --expired [--limit N] [--in FEATURE] [--json]\n                             what names something a later feature calls gone (suggestions)\n       speckit-ls hook       Claude Code PostToolUse hook: strict check of the edited feature"
            );
            ExitCode::SUCCESS
        }
        _ => {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("tokio runtime");
            runtime.block_on(speckit_ls::server::run_stdio());
            // An editor that quits during the first scan doesn't wait for it.
            runtime.shutdown_background();
            ExitCode::SUCCESS
        }
    }
}
