use lsp_server::Connection;

fn log_folder() -> std::path::PathBuf {
    sol_solc::default_cache_folder().join("logs")
}

fn main() {
    if std::env::args().any(|item| item == "--version" || item == "-V") {
        println!("solidity-lsp {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let _guard = solidity_lsp::logging::start_logging(&log_folder());
    tracing::info!("solidity-lsp {} starting", env!("CARGO_PKG_VERSION"));
    let (connection, io_threads) = Connection::stdio();
    let spawned = std::thread::Builder::new()
        .name("solidity-lsp-main".into())
        .stack_size(64 << 20)
        .spawn(move || solidity_lsp::run(connection));
    let handle = match spawned {
        Ok(handle) => handle,
        Err(error) => {
            tracing::error!("cannot start main thread: {}", error);
            std::process::exit(1);
        }
    };
    let result = handle.join();
    let _ = io_threads.join();
    match result {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
            tracing::error!("server error: {}", error);
            std::process::exit(1);
        }
        Err(_) => {
            tracing::error!("server thread panicked");
            std::process::exit(1);
        }
    }
}
