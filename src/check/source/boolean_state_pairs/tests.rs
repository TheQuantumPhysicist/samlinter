use super::super::{Installs, hits, render};
use super::check;
use crate::config::Config;
use crate::workspace::{Enums, TestCode};
use ra_ap_syntax::{AstNode, Edition};
use rstest::rstest;

fn structs(text: &str) -> Vec<String> {
    render(text, |file| check(file.syntax(), TestCode::NotTest))
}

/// The `Config` the full check runs with, `ban-boolean-state-pairs` on.
fn config() -> Config {
    Config {
        forbidden_words: Vec::new(),
        forbidden_patterns: Vec::new(),
        banned_files: Vec::new(),
        ban_nextest_slow_timeout: false,
        ban_enum_peel: false,
        ban_hand_rolled_match: false,
        ban_boolean_state_pairs: true,
        ban_all_variants_array: true,
        subscriber_crates: Vec::new(),
    }
}

/// A struct of two or more `is_*`/`has_*` bools flags once, at the `struct` keyword.
#[rstest]
#[case::two_is_fields(
    "struct Connection {\n    is_open: bool,\n    is_tls: bool,\n}\n",
    &["1:1 boolean_state_pairs"]
)]
#[case::is_and_has_fields(
    "struct Connection {\n    is_open: bool,\n    has_owner: bool,\n}\n",
    &["1:1 boolean_state_pairs"]
)]
#[case::three_fields_report_one_finding(
    "struct Connection {\n    is_open: bool,\n    is_tls: bool,\n    has_owner: bool,\n}\n",
    &["1:1 boolean_state_pairs"]
)]
fn flags_a_struct_of_boolean_fields(#[case] text: &str, #[case] expected: &[&str]) {
    assert_eq!(structs(text), expected);
}

/// The near misses: one boolean field, a field of another type, a field without the
/// `is_`/`has_` prefix, a flag typed as something else, the nameless shapes, and a union
/// (no struct item, `bool_flags` never fires).
#[rstest]
#[case::one_boolean_field(
    "struct Connection {\n    is_open: bool,\n}\n",
    &[]
)]
#[case::a_field_of_another_type(
    "struct Connection {\n    is_open: bool,\n    owner: String,\n}\n",
    &[]
)]
#[case::a_field_without_the_prefix(
    "struct Connection {\n    open: bool,\n    tls: bool,\n}\n",
    &[]
)]
#[case::a_raw_identifier_name_is_not_unrawed(
    "struct Connection {\n    r#is_open: bool,\n    r#is_tls: bool,\n}\n",
    &[]
)]
#[case::a_flag_of_another_type(
    "struct Connection {\n    is_open: bool,\n    has_owner: String,\n}\n",
    &[]
)]
#[case::a_tuple_struct_names_no_fields(
    "struct Connection(bool, bool);\n",
    &[]
)]
#[case::an_enum_is_no_struct(
    "enum Connection {\n    Open,\n    Closed,\n}\n",
    &[]
)]
#[case::a_union_is_no_struct(
    "union Connection {\n    is_open: bool,\n    is_tls: bool,\n}\n",
    &[]
)]
fn near_misses_stay_silent(#[case] text: &str, #[case] expected: &[&str]) {
    assert_eq!(structs(text), expected);
}

/// Test code is the carve-out, like `json_macro` and `discarded_result`.
#[rstest]
#[case::cfg_test_module(
    "#[cfg(test)]\nmod tests {\n    struct Connection {\n        is_open: bool,\n        is_tls: bool,\n    }\n}\n",
    &[]
)]
fn silent_inside_test_code(#[case] text: &str, #[case] expected: &[&str]) {
    assert_eq!(structs(text), expected);
}

/// A file the walk reached as test code is silent whole-file.
#[test]
fn silent_in_a_test_reached_file() {
    assert_eq!(
        render(
            "struct Connection {\n    is_open: bool,\n    is_tls: bool,\n}\n",
            |file| check(file.syntax(), TestCode::Test)
        ),
        Vec::<String>::new()
    );
}

#[test]
fn the_message_names_the_smell() {
    let messages: Vec<String> = hits(
        "struct Connection {\n    is_open: bool,\n    is_tls: bool,\n}\n",
        |file| check(file.syntax(), TestCode::NotTest),
    )
    .into_iter()
    .map(|hit| hit.message)
    .collect();
    assert_eq!(
        messages,
        [
            "boolean fields split one state across several bits: model the legal states as one enum instead"
        ]
    );
}

/// A single justified struct is exempted with an expect on the struct itself.
#[test]
fn exempted_with_an_expect_on_the_struct() {
    let file = super::super::super::text_file(
        "src/lib.rs",
        "#[cfg_attr(samlinter, expect(boolean_state_pairs, reason = \"why\"))]\nstruct Connection {\n    is_open: bool,\n    is_tls: bool,\n}\n",
    );
    let findings = super::super::check(
        &file,
        Edition::Edition2024,
        &config(),
        Installs::Allowed,
        super::super::FileKind::ModRs,
        TestCode::NotTest,
        &Enums::default(),
    );
    assert_eq!(findings, Vec::new());
}
