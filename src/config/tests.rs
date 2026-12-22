use super::{
    BannedFile, Case, ExcludeEntry, File, ForbiddenPattern, KEYS, Settings, Word, banned_files,
    forbidden_words, words,
};
use rstest::rstest;
use std::fs;
use std::path::Path;

#[test]
fn parses_every_required_key() {
    let config = Settings::parse(
        "forbidden-words = [\"NOTES.md\", \"it is worth noting\"]\nforbidden-words-insensitive = [\"behaviour\"]\nbanned-files = [\"rust-toolchain\"]\nban-nextest-slow-timeout = true\nban-enum-peel = true\nban-hand-rolled-match = true\nban-boolean-state-pairs = true\nban-all-variants-array = true\nsubscriber-crates = [\"tracing-subscriber\"]\n",
    )
    .unwrap().0.config;
    assert_eq!(
        config.forbidden_words,
        forbidden_words(&["NOTES.md", "it is worth noting"], &["behaviour"])
    );
    assert_eq!(config.banned_files, banned_files(&["rust-toolchain"]));
    assert!(config.ban_nextest_slow_timeout);
    assert!(config.ban_enum_peel);
    assert!(config.ban_hand_rolled_match);
    assert!(config.ban_boolean_state_pairs);
    assert!(config.ban_all_variants_array);
    assert_eq!(config.subscriber_crates, words(&["tracing-subscriber"]));
}

#[test]
fn accepts_empty_lists() {
    let settings = Settings::parse(
        "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\n",
    )
    .unwrap().0;
    assert_eq!(settings.config.forbidden_words, Vec::new());
    assert_eq!(settings.config.banned_files, Vec::new());
    assert_eq!(settings.config.subscriber_crates, Vec::new());
    assert_eq!(settings.exclude, Vec::new());
}

#[test]
fn an_unknown_key_warns_and_is_ignored() {
    let (settings, unknown) = Settings::parse(
        "forbidden-words = [\"NOTES.md\"]\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\nzulu-thing = 1\nalpha-thing = 2\n",
    )
    .unwrap();
    assert_eq!(
        unknown,
        ["alpha-thing".to_string(), "zulu-thing".to_string()]
    );
    assert_eq!(
        settings.config.forbidden_words,
        forbidden_words(&["NOTES.md"], &[])
    );
}

/// The key set `KEYS` pins is exactly what `File` deserializes: a config carrying every
/// known key parses with no unknown-key warnings, so a key added to `File` without
/// extending `KEYS` fails here.
#[test]
fn a_fully_populated_config_warns_no_unknown_keys() {
    let text = "forbidden-words = []\nforbidden-words-insensitive = []\nforbidden-patterns = [\"CORE-\\\\d+\"]\nbanned-files = []\nban-nextest-slow-timeout = true\nban-enum-peel = true\nban-hand-rolled-match = true\nban-boolean-state-pairs = true\nban-all-variants-array = true\nsubscriber-crates = []\nexclude = []\n";
    let (_, unknown) = Settings::parse(text).unwrap();
    assert_eq!(unknown, Vec::<String>::new());
}

/// The parse test above catches a field added to `File` without extending `KEYS`;
/// this catches the opposite drift: `KEYS` extended with no matching `File` field.
/// Serializing a fully populated `File` emits exactly `KEYS`, no key more and none
/// missing, or a config key the type dropped would be silently swallowed.
#[test]
fn a_serialized_file_emits_exactly_the_known_keys() {
    let file = File {
        forbidden_words: words(&["NOTES.md"]),
        forbidden_words_insensitive: words(&["behaviour"]),
        forbidden_patterns: words(&["CORE-\\d+"]),
        banned_files: banned_files(&["rust-toolchain"]),
        ban_nextest_slow_timeout: true,
        ban_enum_peel: true,
        ban_hand_rolled_match: true,
        ban_boolean_state_pairs: true,
        ban_all_variants_array: false,
        subscriber_crates: words(&["tracing-subscriber"]),
        exclude: vec![ExcludeEntry::try_from("src/generated".to_owned()).unwrap()],
    };
    let document = toml_edit::ser::to_document(&file).unwrap();
    let mut emitted: Vec<&str> = document.as_table().iter().map(|(key, _)| key).collect();
    emitted.sort_unstable();
    let mut known: Vec<&str> = KEYS.to_vec();
    known.sort_unstable();
    assert_eq!(emitted, known);
}

/// `config_help` documents exactly the keys the config contract knows: a key on one
/// side without the other fails here, so a new key cannot ship undocumented.
#[test]
fn config_help_names_exactly_the_config_keys() {
    let mut helped: Vec<&str> = crate::config_help::KEYS
        .iter()
        .map(|(name, _, _)| *name)
        .collect();
    helped.sort_unstable();
    let mut known = KEYS.to_vec();
    known.sort_unstable();
    assert_eq!(helped, known);
}

#[test]
fn parses_nextest_slow_timeout_off() {
    let config = Settings::parse(
        "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = false\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\n",
    )
    .unwrap().0.config;
    assert!(!config.ban_nextest_slow_timeout);
}

#[test]
fn parses_the_anti_smear_rules_off() {
    let config = Settings::parse(
        "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\n",
    )
    .unwrap().0.config;
    assert!(!config.ban_enum_peel);
    assert!(!config.ban_hand_rolled_match);
    assert!(!config.ban_boolean_state_pairs);
    assert!(!config.ban_all_variants_array);
}

#[test]
fn parses_forbidden_patterns() {
    let config = Settings::parse(
        "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\nforbidden-patterns = [\"CORE-\\\\d+\", \">>>\"]\n",
    )
    .unwrap().0.config;
    let patterns: Vec<&str> = config
        .forbidden_patterns
        .iter()
        .map(ForbiddenPattern::as_str)
        .collect();
    assert_eq!(patterns, ["CORE-\\d+", ">>>"]);
}

#[test]
fn forbidden_patterns_are_optional() {
    let config = Settings::parse(
        "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\n",
    )
    .unwrap().0.config;
    assert_eq!(config.forbidden_patterns, Vec::new());
}

/// A pattern that cannot match, or matches everywhere, is a config error, not a silent
/// no-op: a typo in a regex must not disable the rule it was written for.
#[rstest]
#[case::invalid_regex("(core", "`forbidden-patterns` entry `(core` is not a valid regex: ")]
#[case::matches_the_empty_string("a*", "`forbidden-patterns` entry `a*` matches the empty string")]
fn rejects_patterns_that_cannot_match_a_span(#[case] pattern: &str, #[case] expected: &str) {
    let error = Settings::parse(&format!(
        "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\nforbidden-patterns = [\"{pattern}\"]\n",
    ))
    .unwrap_err()
    .to_string();
    assert!(
        error.starts_with(expected),
        "expected prefix `{expected}`, got `{error}`"
    );
}

#[test]
fn parses_exclude() {
    let settings = Settings::parse(
        "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\nexclude = [\"src/generated\", \"build.rs\"]\n",
    )
    .unwrap().0;
    let entries: Vec<&str> = settings.exclude.iter().map(ExcludeEntry::as_str).collect();
    assert_eq!(entries, ["src/generated", "build.rs"]);
}

/// An entry is one plain file name, no directory, no `..`, checked when the file parses.
#[rstest]
#[case::plain("rust-toolchain.toml", Ok("rust-toolchain.toml"))]
#[case::empty("", Err(BAD_ENTRY))]
#[case::padded(" x", Err(BAD_ENTRY))]
#[case::directory("a/b", Err("`banned-files` entry `a/b` is not a plain file name"))]
#[case::dot(".", Err("`banned-files` entry `.` is not a plain file name"))]
#[case::parent("..", Err("`banned-files` entry `..` is not a plain file name"))]
fn banned_files_are_plain_names(#[case] entry: &str, #[case] expected: Result<&str, &str>) {
    let parsed = BannedFile::try_from(entry.to_owned());
    assert_eq!(
        parsed
            .as_ref()
            .map(BannedFile::as_str)
            .map_err(String::as_str),
        expected
    );
}

/// An entry is a relative path that stays at or below the root, checked when the file parses.
#[rstest]
#[case::relative("src/generated", Ok("src/generated"))]
#[case::dot_dot_staying_below("src/../build.rs", Ok("src/../build.rs"))]
#[case::the_root(".", Ok("."))]
#[case::empty("", Err(BAD_ENTRY))]
#[case::padded(" src", Err(BAD_ENTRY))]
#[case::absolute(
    "/src",
    Err("`exclude` entry `/src` is absolute; write it relative to the workspace root")
)]
#[case::above_the_root("..", Err("`exclude` entry `..` climbs above the workspace root"))]
#[case::out_and_back(
    "src/../../ws/src",
    Err("`exclude` entry `src/../../ws/src` climbs above the workspace root")
)]
fn exclude_entries_stay_below_the_root(#[case] entry: &str, #[case] expected: Result<&str, &str>) {
    let parsed = ExcludeEntry::try_from(entry.to_owned());
    assert_eq!(
        parsed
            .as_ref()
            .map(ExcludeEntry::as_str)
            .map_err(String::as_str),
        expected
    );
}

#[rstest]
#[case::word("NOTES.md", Ok("NOTES.md"))]
#[case::phrase("it is worth noting", Ok("it is worth noting"))]
#[case::empty("", Err(BAD_ENTRY))]
#[case::only_whitespace(" ", Err(BAD_ENTRY))]
#[case::leading_whitespace(" AI", Err(BAD_ENTRY))]
#[case::trailing_newline("AI\n", Err(BAD_ENTRY))]
fn words_are_non_empty_and_trimmed(#[case] entry: &str, #[case] expected: Result<&str, &str>) {
    assert_eq!(
        Word::try_from(entry.to_owned())
            .as_ref()
            .map(Word::as_str)
            .map_err(|error| *error),
        expected
    );
}

const BAD_ENTRY: &str = "entries must be non-empty, without surrounding whitespace";

#[rstest]
#[case::missing_banned_files(
    "forbidden-words = []\nforbidden-words-insensitive = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\n",
    "TOML parse error at line 1, column 1\n  |\n1 | forbidden-words = []\n  | ^\nmissing field `banned-files`\n"
)]
#[case::missing_all_variants_array(
    "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nsubscriber-crates = []\n",
    "TOML parse error at line 1, column 1\n  |\n1 | forbidden-words = []\n  | ^\nmissing field `ban-all-variants-array`\n"
)]
#[case::missing_subscriber_crates(
    "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\n",
    "TOML parse error at line 1, column 1\n  |\n1 | forbidden-words = []\n  | ^\nmissing field `subscriber-crates`\n"
)]
#[case::missing_nextest_slow_timeout(
    "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nsubscriber-crates = []\n",
    "TOML parse error at line 1, column 1\n  |\n1 | forbidden-words = []\n  | ^\nmissing field `ban-nextest-slow-timeout`\n"
)]
#[case::missing_boolean_state_pairs(
    "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nsubscriber-crates = []\n",
    "TOML parse error at line 1, column 1\n  |\n1 | forbidden-words = []\n  | ^\nmissing field `ban-boolean-state-pairs`\n"
)]
#[case::missing_hand_rolled_match(
    "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\n",
    "TOML parse error at line 1, column 1\n  |\n1 | forbidden-words = []\n  | ^\nmissing field `ban-hand-rolled-match`\n"
)]
#[case::missing_enum_peel(
    "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = true\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\n",
    "TOML parse error at line 1, column 1\n  |\n1 | forbidden-words = []\n  | ^\nmissing field `ban-enum-peel`\n"
)]
#[case::missing_forbidden_words_insensitive(
    "forbidden-words = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\n",
    "TOML parse error at line 1, column 1\n  |\n1 | forbidden-words = []\n  | ^\nmissing field `forbidden-words-insensitive`\n"
)]
#[case::missing_forbidden_words(
    "forbidden-words-insensitive = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\n",
    "TOML parse error at line 1, column 1\n  |\n1 | forbidden-words-insensitive = []\n  | ^\nmissing field `forbidden-words`\n"
)]
#[case::wrong_type(
    "forbidden-words = \"AI\"\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\n",
    "TOML parse error at line 1, column 19\n  |\n1 | forbidden-words = \"AI\"\n  |                   ^^^^\ninvalid type: string \"AI\", expected a sequence\n"
)]
#[case::not_toml(
    "forbidden-words = [\n",
    "TOML parse error at line 1, column 20\n  |\n1 | forbidden-words = [\n  |                    ^\nunclosed array, expected `]`\n"
)]
fn rejects_invalid_config(#[case] text: &str, #[case] expected: &str) {
    assert_eq!(Settings::parse(text).unwrap_err().to_string(), expected);
}

/// The error quotes the line of the key and states the problem.
#[rstest]
#[case::empty_word(
    "forbidden-words = [\"\"]\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\n",
    "TOML parse error at line 1, column 19\n  |\n1 | forbidden-words = [\"\"]\n  |                   ^^^^\nentries must be non-empty, without surrounding whitespace\n"
)]
#[case::padded_word(
    "forbidden-words = [\" AI\"]\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\n",
    "TOML parse error at line 1, column 19\n  |\n1 | forbidden-words = [\" AI\"]\n  |                   ^^^^^^^\nentries must be non-empty, without surrounding whitespace\n"
)]
#[case::empty_subscriber(
    "forbidden-words = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = [\"\"]\n",
    "TOML parse error at line 7, column 21\n  |\n7 | subscriber-crates = [\"\"]\n  |                     ^^^^\nentries must be non-empty, without surrounding whitespace\n"
)]
#[case::empty_exclude(
    "forbidden-words = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\nexclude = [\"\"]\n",
    "TOML parse error at line 8, column 11\n  |\n8 | exclude = [\"\"]\n  |           ^^^^\nentries must be non-empty, without surrounding whitespace\n"
)]
#[case::padded_subscriber(
    "forbidden-words = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = [\"tracing-subscriber \"]\n",
    "TOML parse error at line 7, column 21\n  |\n7 | subscriber-crates = [\"tracing-subscriber \"]\n  |                     ^^^^^^^^^^^^^^^^^^^^^^^\nentries must be non-empty, without surrounding whitespace\n"
)]
fn rejects_empty_or_padded_entries(#[case] text: &str, #[case] expected: &str) {
    assert_eq!(Settings::parse(text).unwrap_err().to_string(), expected);
}

/// The word classes this workspace's code rules enforce, spelled exactly as they must match,
/// with the case class each is ruled to carry.
#[rstest]
#[case::document_names_a_reader_cannot_open(Case::Exact, &[
    "RULES.md", "CODEMAP.md", "AGENTS.md", "HANDOFF.md", "TRACKS.md", "INVARIANTS.md",
    "DESIGN.md", "CLAUDE.md",
])]
#[case::the_tools_used_to_write_the_code(Case::Exact, &[
    "Claude", "Anthropic", "OpenAI", "ChatGPT", "GPT", "Copilot", "AI", "LLM", "LLMs",
])]
#[case::spellings_that_must_stay_american(Case::Insensitive, &[
    "behaviour", "behavioural", "initialise", "initialised", "initialising",
    "colour", "colourful", "favour", "favourable", "labour", "honour",
    "analyse", "analysed", "analysing", "optimise", "optimised", "optimising",
    "licence", "defence", "offence", "centre", "metre", "grey", "catalogue",
])]
fn the_seed_list_carries_the_enforced_word_classes(#[case] case: Case, #[case] enforced: &[&str]) {
    let owned = repo_forbidden_words();
    for word in enforced {
        let classes: Vec<Case> = owned
            .iter()
            .filter(|(entry, _)| entry == word)
            .map(|(_, class)| *class)
            .collect();
        assert_eq!(
            classes,
            vec![case],
            "`{word}` is listed under the wrong case class"
        );
    }
}

/// The forbidden words parsed from this repo's own samlinter.toml, with their case classes.
fn repo_forbidden_words() -> Vec<(String, Case)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("samlinter.toml");
    let text = fs::read_to_string(path).unwrap();
    Settings::parse(&text)
        .unwrap()
        .0
        .config
        .forbidden_words
        .iter()
        .map(|word| (word.as_str().to_owned(), word.case()))
        .collect()
}

/// - The forms the seed list deliberately omits: a future addition must restart the
///   policy conversation, not slip in.
/// - Possessives need no entry (the matcher already reaches the listed word inside one)
///   and `cancelled` needs none (the doubled-l spelling is valid American too).
#[test]
fn the_seed_list_omits_the_ruled_out_forms() {
    let owned = repo_forbidden_words();
    for word in ["cancelled", "cancelling"] {
        assert!(
            !owned.iter().any(|(entry, _)| entry == word),
            "`{word}` entered the list"
        );
    }
    let possessives: Vec<&(String, Case)> = owned
        .iter()
        .filter(|(entry, _)| entry.ends_with("'s") || entry.ends_with("s'"))
        .collect();
    assert_eq!(possessives, Vec::<&(String, Case)>::new());
}
