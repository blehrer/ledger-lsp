fn main() {
    if std::env::args().any(|a| a == "--version" || a == "-V") {
        println!("ledger-lsp {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime")
        .block_on(ledger_lsp::server::run_stdio());
}
