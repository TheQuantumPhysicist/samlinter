use super::super::{Installs, hits, render};
use super::check;
use crate::config::Config;
use crate::workspace::{Enums, TestCode};
use ra_ap_syntax::{AstNode, Edition};
use rstest::rstest;

/// The enum index for these tests: `Color` with three variants, `Duo` with two.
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
            "Duo".to_owned(),
            vec![("One".to_owned(), true), ("Two".to_owned(), true)],
        ),
    ])
}

fn peels(text: &str) -> Vec<String> {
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

/// An `if let` naming an indexed enum with three or more variants, with no else block,
/// flags at the `if`, the branch it peels off. The head segment names the enum: the index
/// holds enum names, so `c::Color::Red` finds nothing and stays silent.
#[rstest]
#[case::if_let_on_a_three_variant_enum(
    "fn f(c: Color) {\n    if let Color::Red = c {\n        paint();\n    }\n}\n",
    &["2:5 enum_peel"]
)]
#[case::a_match_with_a_wildcard_arm_and_an_unhandled_variant(
    "fn f(c: Color) {\n    match c {\n        Color::Red => paint(),\n        _ => rust(),\n    }\n}\n",
    &["2:5 enum_peel"]
)]
#[case::an_or_pattern_counts_as_its_named_variants(
    "fn f(c: Color) {\n    match c {\n        Color::Red | Color::Green => paint(),\n        _ => rust(),\n    }\n}\n",
    &["2:5 enum_peel"]
)]
fn flags_peeled_cases(#[case] text: &str, #[case] expected: &[&str]) {
    assert_eq!(peels(text), expected);
}

/// The near misses: an enum the index does not hold, two variants, a pathless pattern, a
/// bare `Color`, an else block, a `while`'s chain (the rule names `if let`), a chain one
/// else covers, a wildcard inside an or-pattern, and a match whose arms handle every
/// variant.
#[rstest]
#[case::an_enum_outside_the_index(
    "fn f(c: Unknown) {\n    if let Unknown::Red = c {\n        paint();\n    }\n}\n",
    &[]
)]
#[case::a_two_variant_enum(
    "fn f(c: Duo) {\n    if let Duo::One = c {\n        paint();\n    }\n}\n",
    &[]
)]
#[case::a_head_segment_that_names_no_enum(
    "fn f(c: c::Color) {\n    if let c::Color::Red = c {\n        paint();\n    }\n}\n",
    &[]
)]
#[case::a_pathless_pattern(
    "fn f(c: Option<Color>) {\n    if let Some(x) = c {\n        paint(x);\n    }\n}\n",
    &[]
)]
#[case::a_bare_color_is_never_guessed_into_an_enum(
    "fn f(c: Color) {\n    if let Color = c {\n        paint();\n    }\n}\n",
    &[]
)]
#[case::an_else_block_covers_the_rest(
    "fn f(c: Color) {\n    if let Color::Red = c {\n        paint();\n    } else {\n        rust();\n    }\n}\n",
    &[]
)]
#[case::an_else_block_after_every_if_let(
    "fn f(c: Color, d: Color) {\n    if let Color::Red = c {\n        paint();\n    } else if let Color::Red = d {\n        paint();\n    } else {\n        rust();\n    }\n}\n",
    &[]
)]
#[case::every_variant_handled_with_the_wildcard_alongside(
    "fn f(c: Color) {\n    match c {\n        Color::Red => paint(),\n        Color::Green => mix(),\n        Color::Blue => rust(),\n        _ => {}\n    }\n}\n",
    &[]
)]
#[case::every_variant_handled_by_one_or_pattern(
    "fn f(c: Color) {\n    match c {\n        Color::Red | Color::Green | Color::Blue => paint(),\n        _ => rust(),\n    }\n}\n",
    &[]
)]
#[case::a_wildcard_arm_without_an_enum_arm_is_no_trigger(
    "fn f(c: Color) {\n    match c {\n        _ => rust(),\n    }\n}\n",
    &[]
)]
#[case::a_guarded_wildcard_is_no_trigger(
    "fn f(c: Color, d: bool) {\n    match c {\n        Color::Red => paint(),\n        _ if d => rust(),\n    }\n}\n",
    &[]
)]
#[case::a_wildcard_inside_an_or_pattern_is_no_wildcard_arm(
    "fn f(c: Color) {\n    match c {\n        Color::Red | _ => paint(),\n    }\n}\n",
    &[]
)]
#[case::a_while_chain_has_no_if(
    "fn f(c: Color, d: Color) {\n    while let Color::Red = c && let Color::Green = d {\n        paint();\n    }\n}\n",
    &[]
)]
#[case::an_else_block_covers_a_whole_chain(
    "fn f(c: Color, d: Color) {\n    if let Color::Red = c && let Color::Green = d {\n        paint();\n    } else {\n        rust();\n    }\n}\n",
    &[]
)]
#[case::a_match_without_a_wildcard_arm_is_not_flagged(
    "fn f(c: Color) {\n    match c {\n        Color::Red => paint(),\n        other => rust(other),\n    }\n}\n",
    &[]
)]
fn near_misses_stay_silent(#[case] text: &str, #[case] expected: &[&str]) {
    assert_eq!(peels(text), expected);
}

/// An else-if-let peels its own branch: it has no else of its own, so it flags at its `if`.
#[rstest]
#[case::an_else_if_peels_its_own_branch(
    "fn f(c: Color, d: Color) {\n    if let Color::Red = c {\n        paint();\n    } else if let Color::Red = d {\n        paint();\n    }\n}\n",
    &["4:12 enum_peel"]
)]
fn an_else_if_peels_its_own_branch(#[case] text: &str, #[case] expected: &[&str]) {
    assert_eq!(peels(text), expected);
}

/// A let-chain's condition is a `&&` of `let`s: every link peels at its own `let` token,
/// and the chain `if` itself is no single-let peel.
#[rstest]
#[case::a_let_chain_peels_at_every_link(
    "fn f(c: Color, d: Color) {\n    if let Color::Red = c && let Color::Green = d {\n        paint();\n    }\n}\n",
    &["2:8 enum_peel", "2:30 enum_peel"]
)]
fn a_let_chain_peels_at_every_link(#[case] text: &str, #[case] expected: &[&str]) {
    assert_eq!(peels(text), expected);
}

/// Test code is the carve-out, like `json_macro` and `discarded_result`.
#[rstest]
#[case::cfg_test_module(
    "#[cfg(test)]\nmod tests {\n    fn a(c: Color) {\n        if let Color::Red = c {\n            paint();\n        }\n    }\n}\n",
    &[]
)]
#[case::test_function(
    "#[test]\nfn t() {\n    let c = color();\n    if let Color::Red = c {\n        paint();\n    }\n}\n",
    &[]
)]
fn silent_inside_test_code(#[case] text: &str, #[case] expected: &[&str]) {
    assert_eq!(peels(text), expected);
}

/// A file the walk reached as test code is silent whole-file.
#[test]
fn silent_in_a_test_reached_file() {
    assert_eq!(
        render(
            "fn f(c: Color) {\n    if let Color::Red = c {\n        paint();\n    }\n}\n",
            |file| check(file.syntax(), &enums(), TestCode::Test)
        ),
        Vec::<String>::new()
    );
}

#[test]
fn the_message_names_the_enum() {
    let messages: Vec<String> = hits(
        "fn f(c: Color) {\n    if let Color::Red = c {\n        paint();\n    }\n}\n",
        |file| check(file.syntax(), &enums(), TestCode::NotTest),
    )
    .into_iter()
    .map(|hit| hit.message)
    .collect();
    assert_eq!(
        messages,
        ["`if let` peels one case of `Color` off: match every variant exhaustively instead"]
    );
}

#[test]
fn the_match_message_names_the_enum() {
    let messages: Vec<String> = hits(
        "fn f(c: Color) {\n    match c {\n        Color::Red => paint(),\n        _ => rust(),\n    }\n}\n",
        |file| check(file.syntax(), &enums(), TestCode::NotTest),
    )
    .into_iter()
    .map(|hit| hit.message)
    .collect();
    assert_eq!(
        messages,
        [
            "a wildcard arm stands in for unhandled variants of `Color`: match every variant exhaustively instead"
        ]
    );
}

#[test]
fn an_index_without_the_enum_stays_silent() {
    let empty = Enums::default();
    assert_eq!(
        render(
            "fn f(c: Color) {\n    if let Color::Red = c {\n        paint();\n    }\n}\n",
            |file| check(file.syntax(), &empty, TestCode::NotTest)
        ),
        Vec::<String>::new()
    );
}

/// A single justified peel is exempted with an expect on the function holding it.
#[test]
fn exempted_with_an_expect_on_the_function() {
    let file = super::super::super::text_file(
        "src/lib.rs",
        "#[cfg_attr(samlinter, expect(enum_peel, reason = \"why\"))]\nfn f(c: Color) {\n    if let Color::Red = c {\n        paint();\n    }\n}\n",
    );
    let findings = super::super::check(
        &file,
        Edition::Edition2024,
        &config(),
        Installs::Allowed,
        super::super::FileKind::ModRs,
        TestCode::NotTest,
        &enums(),
    );
    assert_eq!(findings, Vec::new());
}
