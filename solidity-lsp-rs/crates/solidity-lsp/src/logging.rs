use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::fmt;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

pub fn start_logging(folder: &std::path::Path) -> WorkerGuard {
    let _ = std::fs::create_dir_all(folder);
    let appender = tracing_appender::rolling::daily(folder, "solidity-lsp.log");
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let filter = EnvFilter::try_from_env("SOLIDITY_LSP_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let layer = fmt::layer().with_writer(writer).with_ansi(false).with_target(false);
    let _ = tracing_subscriber::registry().with(filter).with(layer).try_init();
    guard
}
