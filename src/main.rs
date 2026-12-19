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
            let roots: Vec<PathBuf> = args[1..].iter().map(PathBuf::from).collect();
            let roots = if roots.is_empty() {
                vec![PathBuf::from(".")]
            } else {
                roots
            };
            ledger_lsp::check::run(&roots)
        }
        Some("--help" | "-h") => {
            println!(
                "usage: ledger-lsp            language server on stdio\n       ledger-lsp check [DIR]...  print diagnostics, exit 1 on errors"
            );
            ExitCode::SUCCESS
        }
        _ => {
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("tokio runtime")
                .block_on(ledger_lsp::server::run_stdio());
            ExitCode::SUCCESS
        }
    }
}
