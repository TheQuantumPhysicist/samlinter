use super::run;
use crate::test_nonce::nonce;
use crate::workspace::Warning;
use std::fs;
use std::path::PathBuf;

/// A minimal valid config, independent of `generate_config`'s private template.
const VALID: &str = "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\n";

/// A scratch path with this test's prefix; the nonce separates concurrent runs.
fn scratch() -> PathBuf {
    std::env::temp_dir().join(format!("samlinter-validate-test-{}", nonce()))
}

#[test]
fn a_valid_config_is_valid() {
    let path = scratch();
    fs::write(&path, VALID).unwrap();
    let (text, warnings) = run(&path).expect("the generated template is valid");
    assert_eq!(text, format!("{} is valid\n", path.display()));
    assert_eq!(warnings, Vec::<Warning>::new());
    fs::remove_file(&path).unwrap();
}

#[test]
fn an_unknown_key_is_a_warning_not_an_error() {
    let path = scratch();
    let text = format!("{VALID}\nseverity = \"warn\"\n");
    fs::write(&path, &text).unwrap();
    let (stdout, warnings) = run(&path).expect("an unknown key does not fail validation");
    assert_eq!(stdout, format!("{} is valid\n", path.display()));
    assert_eq!(
        warnings.iter().map(ToString::to_string).collect::<Vec<_>>(),
        vec![format!(
            "{}: unknown key `severity`; it is ignored",
            path.display()
        )]
    );
    fs::remove_file(&path).unwrap();
}

#[test]
fn a_missing_required_key_is_an_error() {
    let path = scratch();
    fs::write(&path, "forbidden-words = []\n").unwrap();
    let error = run(&path).expect_err("required keys are still required");
    assert!(format!("{error:#}").contains("missing field `forbidden-words-insensitive`"));
    fs::remove_file(&path).unwrap();
}

#[test]
fn an_absent_file_is_an_error() {
    let path = scratch();
    let error = run(&path).expect_err("the file does not exist");
    assert!(
        error
            .to_string()
            .starts_with(&format!("cannot read {}", path.display()))
    );
}
