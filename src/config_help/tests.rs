use super::{KEYS, detail, overview};
use rstest::rstest;

#[test]
fn every_key_is_listed_with_a_summary() {
    let text = overview();
    for (name, summary, _) in KEYS {
        assert!(
            text.contains(&format!("  {name}: {summary}")),
            "{name} missing"
        );
    }
}

#[test]
fn overview_shows_a_complete_example_and_points_at_the_per_key_help() {
    let text = overview();
    assert!(text.contains("samlinter --config-help <key>"));
    assert!(text.contains("ban-enum-peel = true"));
    assert!(text.contains("exclude = [\"src/generated\", \"build/bindings.rs\"]"));
}

#[test]
fn the_key_list_matches_the_config_contract() {
    let names: Vec<&str> = KEYS.iter().map(|(name, _, _)| *name).collect();
    assert_eq!(
        names,
        [
            "forbidden-words",
            "forbidden-words-insensitive",
            "forbidden-patterns",
            "banned-files",
            "subscriber-crates",
            "ban-nextest-slow-timeout",
            "ban-enum-peel",
            "ban-hand-rolled-match",
            "ban-boolean-state-pairs",
            "exclude",
        ]
    );
}

#[rstest]
#[case("forbidden-words")]
#[case("forbidden-words-insensitive")]
#[case("forbidden-patterns")]
#[case("banned-files")]
#[case("subscriber-crates")]
#[case("ban-nextest-slow-timeout")]
#[case("ban-enum-peel")]
#[case("ban-hand-rolled-match")]
#[case("ban-boolean-state-pairs")]
#[case("exclude")]
fn every_key_has_a_detail_with_examples(#[case] key: &str) {
    let text = detail(key).expect("the key is valid");
    assert!(text.contains(key), "{key}: the detail never names itself");
    assert!(text.contains("  "), "{key}: no example line");
    // A `# good:` comment promises an example line under it: no detail may end on
    // the `# good:` comment line itself. A good case with no code to show (an
    // absent key) continues its comment block in prose, which still passes.
    if let Some(good) = text
        .lines()
        .collect::<Vec<&str>>()
        .iter()
        .rposition(|line| line.trim_start().starts_with("# good:"))
    {
        assert!(
            text.lines()
                .skip(good + 1)
                .any(|line| !line.trim().is_empty()),
            "{key}: the detail ends on its `# good:` comment; the example it promises is missing"
        );
    }
}

#[test]
fn an_unknown_key_names_a_valid_key_and_the_list() {
    let error = detail("ban-slow-timeout").expect_err("the key does not exist");
    assert_eq!(
        error.to_string(),
        "unknown config key `ban-slow-timeout`; run `samlinter --config-help` for the list"
    );
}
