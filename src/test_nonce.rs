/// - A unique suffix for scratch paths in tests: nextest runs each test in its own
///   process, so the pid separates concurrent runs, and the clock separates paths
///   within one process.
/// - Shared by the unit tests and, through `#[path]`, by `tests/cli.rs`.
pub fn nonce() -> String {
    format!(
        "{}-{:x}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )
}
