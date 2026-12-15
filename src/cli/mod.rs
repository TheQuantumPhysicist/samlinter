use anyhow::{Result, bail};
use std::ffi::OsString;
use std::path::PathBuf;

pub const HELP: &str = "\
samlinter: syntax gate for Rust workspace conventions

Usage:
  samlinter [--manifest-path <Cargo.toml>] [--directory <DIR>]
  samlinter --help | -h
  samlinter --version | -V
  samlinter --config-help [<key>]
  samlinter --generate-config [<path>]
  samlinter --validate-config [<path>]

--config-help lists every samlinter.toml key with a summary and a complete example;
--config-help <key> prints examples and details for that one key. An unknown key is
an error naming the list.
--generate-config writes a starter samlinter.toml with every key present and the word
lists empty to fill in; the default path is samlinter.toml in the current directory,
a path argument names another file. An existing file is never overwritten.
--validate-config checks one samlinter.toml and exits: 0 valid (unknown keys warned
about on stderr and ignored), 2 invalid or unreadable. The default path is
samlinter.toml in the current directory, a path argument names another file.
In a run, an unknown key in samlinter.toml is a warning on stderr, never an error:
the key is ignored and the run proceeds.

Needs cargo on PATH and samlinter.toml at the workspace root. Prints findings
grouped by rule, one per line as path:line:column: rule: message; whole-file
findings omit line:column.
Paths are relative to the workspace root, absolute outside it.
Every file (sources, manifests, READMEs, samlinter.toml) shows by its path, . and
.. resolved; binary_readme names where the missing README belongs. Symlinks are
not followed: a symlink samlinter reads or enters, other than the workspace root
and its parents, stops the run (exit 2).
Each group ends with why the rule exists, how to fix it, and which fixes only
hide the problem. The finding count goes to stderr.
--directory DIR runs as if the working directory were DIR, for this run only: a relative
--manifest-path resolves under DIR, and with no --manifest-path the workspace is found
from DIR. The shell's working directory never changes.
Exit status: 0 clean, 1 findings, 2 error.
";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Check {
        manifest_path: Option<PathBuf>,
        directory: Option<PathBuf>,
    },
    Help,
    /// - The key argument must be UTF-8: it is matched against the key list, not a path.
    ConfigHelp(Option<String>),
    /// - The path argument stays `OsString`: it is a path, UTF-8 or not. Default
    ///   `samlinter.toml` in the current directory.
    GenerateConfig(Option<PathBuf>),
    /// - Same path argument rules as `GenerateConfig`. Needs no workspace and no cargo:
    ///   the file is validated alone.
    ValidateConfig(Option<PathBuf>),
    Version,
}

/// - Arguments stay `OsString`: a path need not be UTF-8.
/// - Flags are matched as UTF-8 words; the path is taken from the same position unchanged.
pub fn parse(arguments: impl Iterator<Item = OsString>) -> Result<Command> {
    let arguments: Vec<OsString> = arguments.collect();
    let words: Vec<(Option<&str>, &OsString)> = arguments
        .iter()
        .map(|argument| (argument.to_str(), argument))
        .collect();
    match words.as_slice() {
        [] => Ok(Command::Check {
            manifest_path: None,
            directory: None,
        }),
        [(Some("--manifest-path"), _), (_, path)] => Ok(Command::Check {
            manifest_path: Some(PathBuf::from(path)),
            directory: None,
        }),
        [(Some("--directory"), _), (_, directory)] => Ok(Command::Check {
            manifest_path: None,
            directory: Some(PathBuf::from(directory)),
        }),
        [
            (Some("--manifest-path"), _),
            (_, path),
            (Some("--directory"), _),
            (_, directory),
        ]
        | [
            (Some("--directory"), _),
            (_, directory),
            (Some("--manifest-path"), _),
            (_, path),
        ] => Ok(Command::Check {
            manifest_path: Some(PathBuf::from(path)),
            directory: Some(PathBuf::from(directory)),
        }),
        [(Some("--help" | "-h"), _)] => Ok(Command::Help),
        [(Some("--config-help"), _)] => Ok(Command::ConfigHelp(None)),
        [(Some("--config-help"), _), (Some(key), _)] => {
            Ok(Command::ConfigHelp(Some(key.to_string())))
        }
        [(Some("--generate-config"), _)] => Ok(Command::GenerateConfig(None)),
        [(Some("--generate-config"), _), (_, path)] => {
            Ok(Command::GenerateConfig(Some(PathBuf::from(path))))
        }
        [(Some("--validate-config"), _)] => Ok(Command::ValidateConfig(None)),
        [(Some("--validate-config"), _), (_, path)] => {
            Ok(Command::ValidateConfig(Some(PathBuf::from(path))))
        }
        [(Some("--version" | "-V"), _)] => Ok(Command::Version),
        // Arguments are open-ended user input: every other list is a usage error.
        _ => bail!("unexpected arguments {arguments:?}; run `samlinter --help`"),
    }
}

#[cfg(test)]
mod tests;
