use super::Enums;

#[test]
fn variants_counts_what_the_walk_indexed() {
    let enums = Enums::of(vec![("Color".to_owned(), 3), ("Pair".to_owned(), 2)]);
    assert_eq!(enums.variants("Color"), Some(3));
    assert_eq!(enums.variants("Pair"), Some(2));
}

#[test]
fn an_unindexed_name_finds_nothing() {
    let enums = Enums::default();
    assert_eq!(enums.variants("Color"), None);
}

#[test]
fn collect_merges_and_the_last_count_wins() {
    let mut enums = Enums::of(vec![("Color".to_owned(), 3)]);
    enums.collect(Enums::of(vec![
        ("Pair".to_owned(), 2),
        ("Color".to_owned(), 4),
    ]));
    assert_eq!(enums.variants("Color"), Some(4));
    assert_eq!(enums.variants("Pair"), Some(2));
}
