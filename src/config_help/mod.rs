//! `--config-help`: the `samlinter.toml` reference the binary carries with it.
//!
//! The text is hand-written, like `cli::HELP`; tests pin the key list so a new
//! config key cannot ship without an entry here.

/// - Every key, in config order: name, one-line summary, per-key detail with examples.
/// - `pub` so the config tests can pin this list against the config contract itself.
pub const KEYS: &[(&str, &str, &str)] = &[
    (
        "forbidden-words",
        "spellings banned in comments and READMEs, case-sensitively",
        r#"forbidden-words: banned in comments and README files, matched
case-sensitively as whole words: an entry fires only on text of its own case.
Proper nouns and file names go here. Entries are non-empty, no surrounding
whitespace; a phrase matches across any whitespace run, line breaks included.

  # a file name that must be spelled TUI.md, and a phrase to keep out of comments
  forbidden-words = ["NOTES.md", "it is worth noting"]

  # fires: "// It is worth noting that ..." (the insensitive list is the one that
  # fires on casing changes; this list needs its own case)
"#,
    ),
    (
        "forbidden-words-insensitive",
        "spellings banned in comments and READMEs, any casing",
        r#"forbidden-words-insensitive: banned like
forbidden-words, matched case-insensitively: any casing of an entry fires, a
sentence start included. Spellings that must stay American go here.

  # British spellings, banned whatever the casing
  forbidden-words-insensitive = ["organise", "learnt"]

  # fires on "Organise", "ORGANISE", "organised" (whole word: "organiser" too,
  # it is one word); "organize" never fires
"#,
    ),
    (
        "forbidden-patterns",
        "regexes banned in the same places (optional key)",
        r#"forbidden-patterns (optional): regexes banned in the same places as
forbidden-words, each match a finding. A regex matches wherever it
matches: word boundaries are the pattern's own job (\b), case-insensitivity is
too ((?i)). A pattern that is not a valid regex, or matches the empty string,
is a config error.

  # ticket ids, upper-case only, and case-insensitive legacy names
  forbidden-patterns = ["CORE-\\d+", "(?i)old_\\w+_api"]

  # fires: "// see CORE-123 for the design"
"#,
    ),
    (
        "banned-files",
        "file names that must not exist in the project",
        r#"banned-files: file names that must not exist in the project
(rule banned_file). The workspace root or any package directory holding one is
a finding, at the file. Entries are plain file names; a directory as an entry
is a config error.

  # rustup toolchain override files break every cargo call for anyone else
  banned-files = ["rust-toolchain", "rust-toolchain.toml"]

  # fires when ./rust-toolchain or ./crate/rust-toolchain.toml exists; a
  # finding names the directory that holds the file
"#,
    ),
    (
        "subscriber-crates",
        "crates that install a log subscriber, for library_subscriber",
        r#"subscriber-crates: crates that install a log subscriber
(rule library_subscriber). A package without a binary target that lists one as
a regular dependency gets its library code checked for install calls; the
dependency alone is no finding. As on crates.io, - and _ in a name match each
other.

  subscriber-crates = ["tracing-subscriber"]

  # fires in a library crate that depends on tracing-subscriber and calls
  # tracing_subscriber::fmt::init() or ::set_global_default(...); a main.rs
  # doing the same is fine, binaries are meant to install subscribers
"#,
    ),
    (
        "ban-nextest-slow-timeout",
        "whether the rule nextest_slow_timeout runs",
        r#"ban-nextest-slow-timeout: whether the rule
nextest_slow_timeout runs. When true, a slow-timeout key at any depth of
.config/nextest.toml at the workspace root, the only place nextest reads its
config, is a whole-file finding. The file absent, or present without the key,
is fine; an unreadable or unparsable one is an error, so a file samlinter
cannot inspect cannot be shown to carry none.

  # bad: a slow test waits the timeout out instead of being fixed or split
  [profile.ci]
  slow-timeout = { period = "60s" }

  # good: no slow-timeout key anywhere in .config/nextest.toml; the slow test
  # is investigated, fixed or split, and the design question goes to the owner
"#,
    ),
    (
        "ban-enum-peel",
        "whether the rule enum_peel runs",
        r"ban-enum-peel: whether the rule enum_peel runs. When true,
an if let with no else block, or a match with a wildcard arm (_, no guard)
whose other arms name an enum of three or more variants declared in the
workspace and leave at least one unhandled, is a finding at the peeled site.
samlinter indexes every enum the module walk parses, by name; an enum under
exclude is not indexed, and a pattern naming nothing in the index is never
guessed into one.

  enum State { Idle, Waiting, Done }

  # bad: the Waiting case is silently dropped
  if let State::Idle = state { reset(); }

  # bad: a wildcard arm absorbs every variant the arms above miss
  match state { State::Idle => reset(), _ => {} }

  # good: one exhaustive match; the compiler checks every variant
  match state { State::Idle => reset(), State::Waiting => poll(), State::Done => finish() }
",
    ),
    (
        "ban-hand-rolled-match",
        "whether the rule hand_rolled_match runs",
        r"ban-hand-rolled-match: whether the rule
hand_rolled_match runs. When true, a chain of two or more if-lets where every
scrutinee's source text is identical is a finding at the chain head: a match
hand-rolled out of control flow the compiler cannot check for exhaustiveness.

  # bad: the same scrutinee peeled twice; a variant falls off the end
  if let State::Idle = state { reset(); }
  else if let State::Waiting = state { poll(); }

  # good: the same cases as one match, variants checked by the compiler
  match state { State::Idle => reset(), State::Waiting => poll(), State::Done => finish() }
",
    ),
    (
        "ban-boolean-state-pairs",
        "whether the rule boolean_state_pairs runs",
        r"ban-boolean-state-pairs: whether the rule
boolean_state_pairs runs. When true, a struct with two or more fields, every
one named is_* or has_* and typed bool, is a finding at the struct keyword:
state carried as boolean pairs instead of a variant, where every combination
is representable and none is checked.

  # bad: four combinations, three of them nonsense states
  struct Connection { is_open: bool, is_tls: bool }

  # good: one variant per state; impossible combinations unrepresentable
  enum Connection { Closed, Plain, Tls }
",
    ),
    (
        "ban-all-variants-array",
        "whether the rule all_variants_array runs",
        r#"ban-all-variants-array: whether the rule
all_variants_array runs. When true, an array every one of whose elements is a
Color::Red-style path naming a variant of an indexed enum, with no element
left over, is a finding at the array: the enum's variant list written a
second time by hand, one entry behind when a variant is added.

  # bad: the hand list drifts when a variant joins the enum
  const ALL: &[Color] = &[Color::Red, Color::Green, Color::Blue];

  # good, track the enum: strum yields every variant, present and future
  #[derive(strum::EnumIter)]
  enum Color { Red, Green, Blue }

  let all: Vec<Color> = Color::iter().collect();

  # good, keep the deliberate list: every variant needs its own specification,
  # so the site is exempted with a reason
  #[cfg_attr(samlinter, expect(all_variants_array, reason = "palette, not iteration"))]
  const ALL: &[Color] = &[Color::Red, Color::Green, Color::Blue];
"#,
    ),
    (
        "exclude",
        "paths every rule is silenced for, for generated code (optional key)",
        r#"exclude (optional, default empty): files and directories every
rule is silenced for; it is for generated code, never for silencing a finding
in code people write. Each entry is a path relative to the workspace root,
written with /, naming a file or a directory; a directory covers everything
below it, . the whole root. No globs. An entry that is absolute, climbs above
the root with .., names nothing, or passes through a symlink is an error
(exit 2) naming the entry. A covered Rust file is never read, its mod
declarations are not followed; a covered Cargo.toml, README.md or
samlinter.toml is still read, only its findings are dropped.

  exclude = ["src/generated", "build/bindings.rs"]
"#,
    ),
];

/// The full help: every key with a summary, then a worked example.
pub fn overview() -> String {
    let mut text = String::from(
        "samlinter reads samlinter.toml at the workspace root. Every key but\n\
         forbidden-patterns and exclude is required; an unknown key is a warning and\n\
         is ignored.\n\n\
         Keys:\n",
    );
    for (name, summary, _) in KEYS {
        text.push_str("  ");
        text.push_str(name);
        text.push_str(": ");
        text.push_str(summary);
        text.push('\n');
    }
    text.push_str(
        "\nRun `samlinter --config-help <key>` for examples and details on one key.\n\n\
         A complete file:\n\n\
         forbidden-words = [\"NOTES.md\", \"it is worth noting\"]\n\
         forbidden-words-insensitive = [\"organise\", \"learnt\"]\n\
         forbidden-patterns = [\"CORE-\\\\d+\"]\n\
         banned-files = [\"rust-toolchain\", \"rust-toolchain.toml\"]\n\
         subscriber-crates = [\"tracing-subscriber\"]\n\
         ban-nextest-slow-timeout = true\n\
         ban-enum-peel = true\n\
         ban-hand-rolled-match = true\n\
         ban-boolean-state-pairs = true\n\
         ban-all-variants-array = true\n\
         exclude = [\"src/generated\", \"build/bindings.rs\"]\n",
    );
    text
}

/// The help for one key, or an error naming a valid key.
pub fn detail(key: &str) -> anyhow::Result<String> {
    KEYS.iter()
        .find(|(name, _, _)| *name == key)
        .map(|(_, _, text)| text.to_string())
        .ok_or_else(|| {
            anyhow::anyhow!(
                "unknown config key `{key}`; run `samlinter --config-help` for the list"
            )
        })
}

#[cfg(test)]
mod tests;
