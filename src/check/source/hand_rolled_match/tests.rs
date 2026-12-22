use super::super::{Installs, hits, render};
use super::check;
use crate::config::Config;
use crate::workspace::{Enums, TestCode};
use ra_ap_syntax::{AstNode, Edition};
use rstest::rstest;

fn chains(text: &str) -> Vec<String> {
    render(text, |file| check(file.syntax(), TestCode::NotTest))
}

/// The `Config` the full check runs with, `ban-hand-rolled-match` on.
fn config() -> Config {
    Config {
        forbidden_words: Vec::new(),
        forbidden_patterns: Vec::new(),
        banned_files: Vec::new(),
        ban_nextest_slow_timeout: false,
        ban_enum_peel: false,
        ban_hand_rolled_match: true,
        ban_boolean_state_pairs: false,
        ban_all_variants_array: false,
        subscriber_crates: Vec::new(),
    }
}

/// Two or more if-lets on one identical scrutinee, however the chain ends, flag once at
/// the chain head.
#[rstest]
#[case::two_if_lets_on_one_scrutinee(
    "fn f(c: Color) {\n    if let Color::Red = c {\n        paint();\n    } else if let Color::Green = c {\n        rust();\n    }\n}\n",
    &["2:5 hand_rolled_match"]
)]
#[case::three_if_lets_report_one_finding_at_the_head(
    "fn f(c: Color) {\n    if let Color::Red = c {\n        paint();\n    } else if let Color::Green = c {\n        rust();\n    } else if let Color::Blue = c {\n        mix();\n    }\n}\n",
    &["2:5 hand_rolled_match"]
)]
#[case::a_final_else_block_ends_the_chain(
    "fn f(c: Color) {\n    if let Color::Red = c {\n        paint();\n    } else if let Color::Green = c {\n        rust();\n    } else {\n        mix();\n    }\n}\n",
    &["2:5 hand_rolled_match"]
)]
#[case::a_plain_else_if_condition_ends_the_walk(
    "fn f(c: Color, d: bool) {\n    if let Color::Red = c {\n        paint();\n    } else if let Color::Green = c {\n        rust();\n    } else if d {\n        mix();\n    }\n}\n",
    &["2:5 hand_rolled_match"]
)]
fn flags_a_chain_on_one_scrutinee(#[case] text: &str, #[case] expected: &[&str]) {
    assert_eq!(chains(text), expected);
}

/// A chain nested inside a then-block is no link of the outer chain: it starts and flags
/// at its own head.
#[rstest]
#[case::a_two_link_chain_nested_in_a_then_block_flags_at_its_own_head(
    "fn f(c: Color) {\n    if let Color::Red = c {\n        if let Color::Red = c {\n            paint();\n        } else if let Color::Red = c {\n            rust();\n        }\n    }\n}\n",
    &["3:9 hand_rolled_match"]
)]
fn a_two_link_chain_nested_in_a_then_block_flags_at_its_own_head(
    #[case] text: &str,
    #[case] expected: &[&str],
) {
    assert_eq!(chains(text), expected);
}

/// The near misses: a single if-let, different scrutinee texts, a chain nested in a then
/// branch, and scrutinees that differ by their spelling alone.
#[rstest]
#[case::one_if_let_is_no_chain(
    "fn f(c: Color) {\n    if let Color::Red = c {\n        paint();\n    }\n}\n",
    &[]
)]
#[case::different_scrutinee_texts(
    "fn f(c: Color, d: Color) {\n    if let Color::Red = c {\n        paint();\n    } else if let Color::Red = d {\n        rust();\n    }\n}\n",
    &[]
)]
#[case::a_plain_if_condition_is_no_if_let(
    "fn f(c: Color) {\n    if c.is_red() {\n        paint();\n    } else if c.is_blue() {\n        rust();\n    }\n}\n",
    &[]
)]
#[case::nested_if_lets_are_no_chain(
    "fn f(c: Color) {\n    if let Color::Red = c {\n        if let Color::Red = c {\n            paint();\n        }\n    }\n}\n",
    &[]
)]
#[case::a_plain_if_between_the_if_lets_breaks_the_chain(
    "fn f(c: Color, d: bool) {\n    if let Color::Red = c {\n        paint();\n    } else if d {\n        rust();\n    } else if let Color::Red = c {\n        mix();\n    }\n}\n",
    &[]
)]
fn near_misses_stay_silent(#[case] text: &str, #[case] expected: &[&str]) {
    assert_eq!(chains(text), expected);
}

/// Test code is the carve-out, like `json_macro` and `discarded_result`.
#[rstest]
#[case::cfg_test_module(
    "#[cfg(test)]\nmod tests {\n    fn f(c: Color) {\n        if let Color::Red = c {\n            paint();\n        } else if let Color::Red = c {\n            rust();\n        }\n    }\n}\n",
    &[]
)]
#[case::test_function(
    "#[test]\nfn t() {\n    let c = color();\n    if let Color::Red = c {\n        paint();\n    } else if let Color::Red = c {\n        rust();\n    }\n}\n",
    &[]
)]
fn silent_inside_test_code(#[case] text: &str, #[case] expected: &[&str]) {
    assert_eq!(chains(text), expected);
}

/// A file the walk reached as test code is silent whole-file.
#[test]
fn silent_in_a_test_reached_file() {
    assert_eq!(
        render(
            "fn f(c: Color) {\n    if let Color::Red = c {\n        paint();\n    } else if let Color::Red = c {\n        rust();\n    }\n}\n",
            |file| check(file.syntax(), TestCode::Test)
        ),
        Vec::<String>::new()
    );
}

#[test]
fn the_message_names_the_smell() {
    let messages: Vec<String> = hits(
        "fn f(c: Color) {\n    if let Color::Red = c {\n        paint();\n    } else if let Color::Red = c {\n        rust();\n    }\n}\n",
        |file| check(file.syntax(), TestCode::NotTest),
    )
    .into_iter()
    .map(|hit| hit.message)
    .collect();
    assert_eq!(
        messages,
        [
            "an if-let chain on one identical scrutinee hand-rolls a match: match on it exhaustively instead"
        ]
    );
}

/// A single justified chain is exempted with an expect on the function holding it.
#[test]
fn exempted_with_an_expect_on_the_function() {
    let file = super::super::super::text_file(
        "src/lib.rs",
        "#[cfg_attr(samlinter, expect(hand_rolled_match, reason = \"why\"))]\nfn f(c: Color) {\n    if let Color::Red = c {\n        paint();\n    } else if let Color::Red = c {\n        rust();\n    }\n}\n",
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
