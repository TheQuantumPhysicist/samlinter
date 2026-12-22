use super::{Enums, Variant};

#[test]
fn variants_hold_what_the_walk_indexed() {
    let enums = Enums::of(vec![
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
            vec![("Top".to_owned(), true), ("Wobble".to_owned(), false)],
        ),
    ]);
    assert_eq!(
        enums.variants("Color").map(std::collections::BTreeSet::len),
        Some(3)
    );
    assert_eq!(
        enums.variants("Pair").map(std::collections::BTreeSet::len),
        Some(2)
    );
    assert_eq!(
        enums
            .variants("Color")
            .map(|names| names.contains(&Variant {
                name: "Red".to_owned(),
                unit: true
            })),
        Some(true)
    );
    assert_eq!(
        enums.variants("Mixed").map(|names| names
            .iter()
            .all(|variant| variant.unit == (variant.name != "Wobble"))),
        Some(true)
    );
}

#[test]
fn an_unindexed_name_finds_nothing() {
    let enums = Enums::default();
    assert_eq!(enums.variants("Color"), None);
}

#[test]
fn collect_merges_and_the_last_variants_win() {
    let mut enums = Enums::of(vec![(
        "Color".to_owned(),
        vec![
            ("Red".to_owned(), true),
            ("Green".to_owned(), true),
            ("Blue".to_owned(), true),
        ],
    )]);
    enums.collect(Enums::of(vec![
        (
            "Pair".to_owned(),
            vec![("One".to_owned(), true), ("Two".to_owned(), true)],
        ),
        (
            "Color".to_owned(),
            vec![("Red".to_owned(), true), ("Green".to_owned(), true)],
        ),
    ]));
    assert_eq!(
        enums.variants("Color").map(std::collections::BTreeSet::len),
        Some(2)
    );
    assert_eq!(
        enums.variants("Pair").map(std::collections::BTreeSet::len),
        Some(2)
    );
}
