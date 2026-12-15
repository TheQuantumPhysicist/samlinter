//! `--validate-config`: check a `samlinter.toml` without a workspace or cargo.

use crate::workspace::Warning;
use anyhow::{Context, Result};
use std::path::Path;

/// Validates `path` as a `samlinter.toml`.
///
/// Returns the stdout line and the unknown-key warnings, the same
/// `Warning::UnknownConfigKey`s a run prints. A parse error is an `Err` naming the file,
/// which the caller prints as its normal error path.
pub fn run(path: &Path) -> Result<(String, Vec<Warning>)> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    let (_, unknown_keys) = crate::config::Settings::parse(&text)
        .with_context(|| format!("invalid {}", path.display()))?;
    let warnings = Warning::unknown_config_keys(path, unknown_keys);
    Ok((format!("{} is valid\n", path.display()), warnings))
}

#[cfg(test)]
mod tests;
