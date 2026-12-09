//! The log on a desktop: `env_logger`, to the terminal, a file or nowhere.

use log::{LevelFilter, Log, Metadata, Record};

/// `env_logger` as [`platform_logger`] builds it, at the same level.
fn builder() -> env_logger::Builder {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
}

/// `env_logger` at `info` (or `RUST_LOG`), to [`LOG_FILE`](super::LOG_FILE)
/// with `to_file` when the file can be created, else to the terminal.
pub(super) fn platform_logger(to_file: bool) -> (Box<dyn Log>, LevelFilter) {
    let mut builder = builder();
    if to_file {
        if let Some(file) = super::log_path().and_then(|path| std::fs::File::create(path).ok()) {
            builder.target(env_logger::Target::Pipe(Box::new(file)));
        }
    }
    let logger = builder.build();
    let level = logger.filter();
    (Box::new(logger), level)
}

/// `env_logger`'s filter — `info`, or `RUST_LOG` — writing nothing: what it
/// lets through only reaches the ring the logger tees into.
pub(super) fn silent_logger() -> (Box<dyn Log>, LevelFilter) {
    let filter = builder().build();
    let level = filter.filter();
    (Box::new(Silent(filter)), level)
}

/// A logger that decides as `env_logger` does and writes nowhere.
struct Silent(env_logger::Logger);

impl Log for Silent {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        self.0.enabled(metadata)
    }

    fn log(&self, _record: &Record<'_>) {}

    fn flush(&self) {}
}
