//! `--generate-config`: write a starter `samlinter.toml` for a project that has none.

use anyhow::{Context, Result, bail};
use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::Path;

/// The starter config: every key present, the word lists empty to fill in, the rule
/// switches on. Neutral by design: a project's words, patterns and banned files are
/// its own choices, so the comments teach and the lists start empty.
const TEMPLATE: &str = r"# samlinter reads this file from the workspace root.
# - Every key but forbidden-patterns and exclude is required; an unknown key is a
#   warning and is ignored, so a typo announces itself on every run without failing it.
# - A finding fails the run; there are no severities.
# - Exemptions live at the violation, never here.
# - Run `samlinter --config-help <key>` for examples and details on any key below.

# - Words or phrases banned in comments (Rust, Cargo.toml, this file) and README files.
# - Case-sensitive whole words: NOTES does not match KEYNOTES. Proper nouns and file
#   names go here, in their exact case.
forbidden-words = []

# - Case-insensitive whole words: any casing fires, a sentence start included.
#   Spellings that must stay American go here.
forbidden-words-insensitive = []

# - Optional: regexes banned in the same places as the word lists, each match a finding.
# - Word boundaries are the pattern's own job (\b), case-insensitivity too ((?i)).
# forbidden-patterns = []

# - File names that must not exist in the project; plain names, not paths.
banned-files = []

# - Crates that install a log subscriber, for the library_subscriber rule.
subscriber-crates = []

# - Rule switches: whether each rule runs.
# - A slow test is a finding to investigate and fix or split, never a wait to extend.
ban-nextest-slow-timeout = true

# - An if let with no else block, or a match with a wildcard arm, that peels cases off
#   an enum of three or more variants declared in the workspace, is a finding.
ban-enum-peel = true

# - A chain of two or more if-lets where every scrutinee's source text is identical is
#   a finding at the chain head: a match the compiler cannot check for exhaustiveness.
ban-hand-rolled-match = true

# - A struct with two or more fields, every one named is_* or has_* and typed bool, is
#   a finding: the legal states belong in one enum's variants.
ban-boolean-state-pairs = true

# - Optional: files and directories every rule is silenced for, generated code only.
# exclude = []
";

/// Writes the starter config to `path`, refusing to overwrite an existing file.
/// Returns the confirmation line for stdout (main's `print` writes it).
pub fn run(path: &Path) -> Result<String> {
    let mut file = match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(file) => file,
        // One atomic open, not a check then a write: a file created in between is
        // refused, never overwritten.
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            bail!("{} exists; delete it before generating", path.display())
        }
        Err(error) => {
            return Err(error).with_context(|| format!("cannot write {}", path.display()));
        }
    };
    file.write_all(TEMPLATE.as_bytes())
        .with_context(|| format!("cannot write {}", path.display()))?;
    Ok(format!("wrote {}\n", path.display()))
}

#[cfg(test)]
mod tests;
