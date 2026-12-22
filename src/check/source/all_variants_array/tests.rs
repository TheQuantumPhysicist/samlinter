use super::super::render;
use super::check;
use crate::config::Config;
use crate::workspace::{Enums, TestCode};
use ra_ap_syntax::{AstNode, Edition};
use rstest::rstest;

/// The enum index for these tests: `Color` with three variants, `Pair` with two, and
/// `Mixed` whose `Wobble` variant carries data.
fn enums() -> Enums {
    Enums::of(vec![
        (
            "Color".to_owned(),
            vec![
                ("Red".to_owned(), true),
                ("Green".to_owned(), true),
                ("Blue".to_owned(), true),
            ],
        ),
        (
            "Pair".to_owned(),
            vec![("One".to_owned(), true), ("Two".to_owned(), true)],
        ),
        (
            "Mixed".to_owned(),
            vec![
                ("Top".to_owned(), true),
                ("Bottom".to_owned(), true),
                ("Wobble".to_owned(), false),
            ],
        ),
    ])
}

fn arrays(text: &str) -> Vec<String> {
    render(text, |file| {
        check(file.syntax(), &enums(), TestCode::NotTest)
    })
}

/// The `Config` the full check runs with, every switch on.
fn config() -> Config {
    Config {
        forbidden_words: Vec::new(),
        forbidden_patterns: Vec::new(),
        banned_files: Vec::new(),
        ban_nextest_slow_timeout: false,
        ban_enum_peel: true,
        ban_hand_rolled_match: true,
        ban_boolean_state_pairs: true,
        ban_all_variants_array: true,
        subscriber_crates: Vec::new(),
    }
}

/// An array naming every variant of an indexed enum flags at the `[`, whatever the
/// order, with or without the leading `&`, in a `let` or an item.
#[rstest]
#[case::in_a_let_with_the_reference_form(
    "fn f() {\n    let all = &[Color::Red, Color::Green, Color::Blue];\n}\n",
    &["2:16 all_variants_array"]
)]
#[case::bare_array_in_any_order(
    "fn f() {\n    let all = [Color::Blue, Color::Red, Color::Green];\n}\n",
    &["2:15 all_variants_array"]
)]
#[case::a_const_item(
    "const ALL: [Color; 3] = [Color::Red, Color::Green, Color::Blue];\n",
    &["1:25 all_variants_array"]
)]
fn flags_an_array_naming_every_variant(#[case] text: &str, #[case] expected: &[&str]) {
    assert_eq!(arrays(text), expected);
}

/// The near misses: a partial list, a duplicated variant, an enum outside the index, a
/// head segment that names no enum, a pathless or non-path element, a mixed enum pair,
/// and the repeat form's count expression.
#[rstest]
#[case::a_partial_list(
    "fn f() {\n    let all = &[Color::Red, Color::Green];\n}\n",
    &[]
)]
#[case::a_duplicated_variant_is_not_the_set(
    "fn f() {\n    let all = &[Color::Red, Color::Green, Color::Red];\n}\n",
    &[]
)]
#[case::an_enum_outside_the_index(
    "fn f() {\n    let all = &[Unknown::Red, Unknown::Green, Unknown::Blue];\n}\n",
    &[]
)]
#[case::a_head_segment_that_names_no_enum(
    "fn f() {\n    let all = &[c::Color::Red, c::Color::Green, c::Color::Blue];\n}\n",
    &[]
)]
#[case::a_bare_variant_is_never_guessed_into_an_enum(
    "fn f() {\n    let all = [Red, Green, Blue];\n}\n",
    &[]
)]
#[case::a_non_path_element_makes_the_list(
    "fn f() {\n    let all = &[Color::Red, Color::Green, paint()];\n}\n",
    &[]
)]
#[case::a_pathless_element_makes_the_list(
    "fn f() {\n    let all = &[Color::Red, Color::Green, Some(x)];\n}\n",
    &[]
)]
#[case::two_enums_in_one_array(
    "fn f() {\n    let all = &[Color::Red, Pair::One, Color::Green];\n}\n",
    &[]
)]
#[case::the_repeat_form_carries_its_count(
    "fn f() {\n    let all = [Color::Red; 3];\n}\n",
    &[]
)]
fn stays_silent_on_near_misses(#[case] text: &str, #[case] expected: &[&str]) {
    assert_eq!(arrays(text), expected);
}

/// The two-variant `Duo` names every variant of a small enum: the hand list is the same
/// second list whatever the count.
#[test]
fn a_two_variant_enum_flags_too() {
    assert_eq!(
        arrays("fn f() {\n    let all = &[Pair::One, Pair::Two];\n}\n"),
        ["2:16 all_variants_array"]
    );
}

/// An enum with a data-carrying variant stays silent, even when the hand list names
/// every variant: strum's `EnumIter` fills a data variant's fields with
/// `Default::default()`, so the replacement would not reproduce the listed values.
#[test]
fn an_enum_with_a_data_variant_stays_silent() {
    assert_eq!(
        arrays("fn f() {\n    let all = &[Mixed::Top, Mixed::Bottom, Mixed::Wobble];\n}\n"),
        Vec::<String>::new()
    );
}

/// Silent inside test code, like every rule sharing `outside_test_code`.
#[test]
fn silent_in_test_code() {
    let text = "const ALL: [Color; 3] = [Color::Red, Color::Green, Color::Blue];\n";
    assert_eq!(
        render(text, |file| check(file.syntax(), &enums(), TestCode::Test)),
        Vec::<String>::new()
    );
}

/// The full pipeline runs the rule when its `ban-*` switch is on, over the index the
/// workspace assembled.
#[test]
fn all_variants_array_runs_on_the_pipeline() {
    let file = super::super::super::text_file(
        "src/lib.rs",
        "const ALL: [Color; 3] = [Color::Red, Color::Green, Color::Blue];\n",
    );
    let findings = super::super::check(
        &file,
        Edition::Edition2024,
        &config(),
        super::super::Installs::Allowed,
        super::super::FileKind::ModRs,
        TestCode::NotTest,
        &enums(),
    );
    assert_eq!(
        findings
            .iter()
            .map(|finding| finding.rule.name())
            .collect::<Vec<_>>(),
        ["all_variants_array"]
    );
}
