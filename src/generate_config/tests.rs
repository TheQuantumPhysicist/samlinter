use super::{TEMPLATE, run};
use crate::config::Settings;
use crate::test_nonce::nonce;
use std::fs;
use std::path::PathBuf;

/// The eleven keys, pinned here independently: the template must name every one.
const KEYS: &[&str] = &[
    "forbidden-words",
    "forbidden-words-insensitive",
    "forbidden-patterns",
    "banned-files",
    "subscriber-crates",
    "ban-nextest-slow-timeout",
    "ban-enum-peel",
    "ban-hand-rolled-match",
    "ban-boolean-state-pairs",
    "ban-all-variants-array",
    "exclude",
];

/// A scratch path with this test's prefix; the nonce separates concurrent runs.
fn scratch() -> PathBuf {
    std::env::temp_dir().join(format!("samlinter-generate-test-{}", nonce()))
}

#[test]
fn the_template_parses_as_a_valid_config() {
    Settings::parse(TEMPLATE).expect("the generated config must parse");
}

#[test]
fn the_template_names_every_documented_key() {
    for name in KEYS {
        assert!(
            TEMPLATE.contains(&format!("\n{name} = "))
                || TEMPLATE.contains(&format!("# {name} = ")),
            "{name} missing from the template"
        );
    }
}

#[test]
fn the_optional_keys_are_commented_out() {
    assert!(TEMPLATE.contains("\n# forbidden-patterns = []"));
    assert!(TEMPLATE.contains("\n# exclude = []"));
}

#[test]
fn writes_the_template_and_confirms() {
    let path = scratch();
    let message = run(&path).expect("the scratch file does not exist");
    assert_eq!(message, format!("wrote {}\n", path.display()));
    assert_eq!(fs::read_to_string(&path).unwrap(), TEMPLATE);
    fs::remove_file(&path).unwrap();
}

#[test]
fn refuses_to_overwrite_an_existing_file() {
    let path = scratch();
    fs::write(&path, "keep me").unwrap();
    let error = run(&path).expect_err("the file exists");
    assert_eq!(
        error.to_string(),
        format!("{} exists; delete it before generating", path.display())
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "keep me");
    fs::remove_file(&path).unwrap();
}

#[test]
fn errors_when_the_directory_does_not_exist() {
    let path = scratch().join("no-such-dir").join("samlinter.toml");
    let error = run(&path).expect_err("the directory does not exist");
    assert_eq!(
        error.to_string(),
        format!("cannot write {}", path.display())
    );
}