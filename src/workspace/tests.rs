use super::lookup::memory::{Content, Memory};
use super::lookup::{Files, Unfollowed};
use super::{
    Package, PackageKind, PackageMetadata, Reach, Readme, Root, Section, Target, TestCode,
    TextFile, Workspace, assemble, dependencies, dependency, edition, package_metadata, section,
    target_reach, target_test,
};
use crate::check;
use crate::finding::Rule;
use anyhow::Result;
use cargo_metadata::{DependencyKind, TargetKind};
use ra_ap_syntax::Edition;
use rstest::rstest;
use std::io;
use std::path::{Path, PathBuf};

const ROOT: &str = "/ws";

const CONFIG: &str = "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\n";

/// - Loads a workspace at `/ws` holding `files` plus a root `Cargo.toml` and `samlinter.toml`;
///   an entry in `files` replaces either.
/// - Each package is named by its manifest path relative to the root; its targets are the
///   `src/lib.rs`, `src/main.rs` and `build.rs` beside it that `files` holds.
/// - A package with a `src/main.rs` is a binary package.
/// - Every package is edition 2024.
fn load(files: &[(&str, Content)], manifests: &[&str]) -> Result<Workspace> {
    load_in(Edition::Edition2024, files, manifests)
}

/// `load` with every package of `edition`.
fn load_in(edition: Edition, files: &[(&str, Content)], manifests: &[&str]) -> Result<Workspace> {
    let manifests: Vec<(&str, Edition)> = manifests
        .iter()
        .map(|manifest| (*manifest, edition))
        .collect();
    load_from(Path::new(ROOT), files, &manifests)
}

/// `load` with each package of its own edition and `workspace_root` as `cargo metadata` names
/// the root.
fn load_from(
    workspace_root: &Path,
    files: &[(&str, Content)],
    manifests: &[(&str, Edition)],
) -> Result<Workspace> {
    let defaults = [
        ("Cargo.toml", Content::Text("[workspace]\n")),
        ("samlinter.toml", Content::Text(CONFIG)),
    ];
    let memory = Memory::new(
        defaults
            .iter()
            .chain(files)
            .map(|(path, content)| (Path::new(ROOT).join(path), *content)),
    );
    let packages = manifests
        .iter()
        .map(|(manifest, edition)| {
            let manifest_path = Path::new(ROOT).join(manifest);
            let targets: Vec<Target> = [
                ("src/lib.rs", Reach::Library, TestCode::NotTest),
                ("src/main.rs", Reach::NotLibrary, TestCode::NotTest),
                ("build.rs", Reach::NotLibrary, TestCode::NotTest),
                // Every `tests/*.rs` file is a test target of its own.
                ("tests/it.rs", Reach::NotLibrary, TestCode::Test),
            ]
            .iter()
            .filter_map(|(root, reach, test)| {
                manifest_path.parent().map(|dir| Target {
                    root: dir.join(root),
                    reach: *reach,
                    test: *test,
                })
            })
            .filter(|target| {
                files
                    .iter()
                    .any(|(path, _)| Path::new(ROOT).join(path) == target.root)
            })
            .collect();
            let kind = if targets
                .iter()
                .any(|target| target.root.ends_with("src/main.rs"))
            {
                PackageKind::Binary
            } else {
                PackageKind::Library
            };
            PackageMetadata {
                manifest_path,
                kind,
                edition: *edition,
                dependencies: Vec::new(),
                targets,
            }
        })
        .collect();
    assemble(&memory, workspace_root, packages)
}

/// Loads library `p`, root `p/src/lib.rs`, with `files` and an empty `p/Cargo.toml`.
fn load_p(files: &[(&str, Content)]) -> Result<Workspace> {
    let files: Vec<(&str, Content)> = [("p/Cargo.toml", Content::Text(""))]
        .into_iter()
        .chain(files.iter().copied())
        .collect();
    load(&files, &["p/Cargo.toml"])
}

/// Every file each package holds, as `owner: file`; the owner of a virtual root's files is
/// `virtual`.
fn render(workspace: &Workspace) -> Vec<String> {
    let root = match &workspace.root {
        Root::Virtual { manifest, readme } => std::iter::once(manifest)
            .chain(found(readme))
            .map(|file| format!("virtual: {}", file.shown.display()))
            .collect(),
        Root::Package(package) => package_files(package),
    };
    root.into_iter()
        .chain(workspace.members.iter().flat_map(package_files))
        .collect()
}

fn found(readme: &Readme) -> Option<&TextFile> {
    match readme {
        Readme::Found(file) => Some(file),
        Readme::Missing { expected: _ } => None,
    }
}

fn package_files(package: &Package) -> Vec<String> {
    package
        .sources
        .iter()
        .map(|source| source.file.shown.display().to_string())
        .chain(found(&package.readme).map(|file| file.shown.display().to_string()))
        .map(|shown| format!("{}: {}", package.manifest.shown.display(), shown))
        .collect()
}

#[rstest]
#[case::module_tree(
    &[
        ("p/Cargo.toml", Content::Text("")),
        ("p/src/lib.rs", Content::Text("mod a;\n")),
        ("p/src/a.rs", Content::Text("mod b;\n")),
        ("p/src/a/b.rs", Content::Text("")),
        ("p/src/orphan.rs", Content::Text("")),
    ],
    &["p/Cargo.toml"],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/a/b.rs", "p/Cargo.toml: p/src/a.rs", "p/Cargo.toml: p/src/lib.rs"]
)]
#[case::build_script_is_a_target_root(
    &[
        ("p/Cargo.toml", Content::Text("")),
        ("p/src/lib.rs", Content::Text("")),
        ("p/build.rs", Content::Text("mod helper;\n")),
        ("p/helper.rs", Content::Text("")),
    ],
    &["p/Cargo.toml"],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/build.rs", "p/Cargo.toml: p/helper.rs", "p/Cargo.toml: p/src/lib.rs"]
)]
#[case::file_reached_twice_in_a_package_is_read_once(
    &[
        ("p/Cargo.toml", Content::Text("")),
        ("p/src/lib.rs", Content::Text("mod common;\n#[path = \"common.rs\"]\nmod again;\n")),
        ("p/src/main.rs", Content::Text("mod common;\n")),
        ("p/src/common.rs", Content::Text("")),
    ],
    &["p/Cargo.toml"],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/common.rs", "p/Cargo.toml: p/src/lib.rs", "p/Cargo.toml: p/src/main.rs"]
)]
#[case::every_route_to_a_file_has_its_children_followed(
    &[
        ("p/Cargo.toml", Content::Text("")),
        ("p/src/lib.rs", Content::Text("mod a;\n#[path = \"a.rs\"]\nmod again;\n")),
        ("p/src/a.rs", Content::Text("mod b;\n")),
        ("p/src/a/b.rs", Content::Text("")),
        ("p/src/b.rs", Content::Text("")),
    ],
    &["p/Cargo.toml"],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/a/b.rs", "p/Cargo.toml: p/src/a.rs", "p/Cargo.toml: p/src/b.rs", "p/Cargo.toml: p/src/lib.rs"]
)]
#[case::route_back_to_a_followed_file_stops(
    &[
        ("p/Cargo.toml", Content::Text("")),
        ("p/src/lib.rs", Content::Text("#[path = \"lib.rs\"]\nmod me;\n")),
    ],
    &["p/Cargo.toml"],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/lib.rs"]
)]
#[case::route_back_through_dot_dot_stops(
    &[
        ("p/Cargo.toml", Content::Text("")),
        ("p/src/lib.rs", Content::Text("#[path = \"../src/lib.rs\"]\nmod me;\n")),
    ],
    &["p/Cargo.toml"],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/lib.rs"]
)]
#[case::only_the_mod_rs_file_of_a_module(
    &[
        ("p/Cargo.toml", Content::Text("")),
        ("p/src/lib.rs", Content::Text("mod a;\n")),
        ("p/src/a/mod.rs", Content::Text("")),
    ],
    &["p/Cargo.toml"],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/a/mod.rs", "p/Cargo.toml: p/src/lib.rs"]
)]
#[case::both_files_of_a_module_are_kept(
    &[
        ("p/Cargo.toml", Content::Text("")),
        ("p/src/lib.rs", Content::Text("mod a;\n")),
        ("p/src/a.rs", Content::Text("")),
        ("p/src/a/mod.rs", Content::Text("")),
    ],
    &["p/Cargo.toml"],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/a/mod.rs", "p/Cargo.toml: p/src/a.rs", "p/Cargo.toml: p/src/lib.rs"]
)]
#[case::every_existing_candidate_is_kept(
    &[
        ("p/Cargo.toml", Content::Text("")),
        ("p/src/lib.rs", Content::Text("#[cfg_attr(unix, path = \"u.rs\")]\n#[cfg_attr(windows, path = \"w.rs\")]\nmod imp;\n")),
        ("p/src/u.rs", Content::Text("")),
        ("p/src/w.rs", Content::Text("")),
    ],
    &["p/Cargo.toml"],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/lib.rs", "p/Cargo.toml: p/src/u.rs", "p/Cargo.toml: p/src/w.rs"]
)]
#[case::raw_identifier_path_key(
    &[
        ("p/Cargo.toml", Content::Text("")),
        ("p/src/lib.rs", Content::Text("#[r#path = \"inner/x.rs\"]\nmod x;\n")),
        ("p/src/inner/x.rs", Content::Text("")),
    ],
    &["p/Cargo.toml"],
    &[
        "virtual: Cargo.toml",
        "p/Cargo.toml: p/src/inner/x.rs",
        "p/Cargo.toml: p/src/lib.rs",
    ]
)]
#[case::virtual_root_readme_and_package_readme(
    &[
        ("README.md", Content::Text("")),
        ("p/Cargo.toml", Content::Text("")),
        ("p/README.md", Content::Text("")),
        ("p/src/lib.rs", Content::Text("")),
    ],
    &["p/Cargo.toml"],
    &["virtual: Cargo.toml", "virtual: README.md", "p/Cargo.toml: p/src/lib.rs", "p/Cargo.toml: p/README.md"]
)]
#[case::root_package(
    &[
        ("src/main.rs", Content::Text("")),
        ("m/Cargo.toml", Content::Text("")),
        ("m/src/lib.rs", Content::Text("")),
    ],
    &["m/Cargo.toml", "Cargo.toml"],
    &["Cargo.toml: src/main.rs", "m/Cargo.toml: m/src/lib.rs"]
)]
#[case::absolute_path_inside_an_inline_module_with_a_missing_fixed_directory(
    &[
        ("p/Cargo.toml", Content::Text("")),
        (
            "p/src/lib.rs",
            Content::Text("#[path = \"gen\"]\nmod m {\n    #[path = \"/elsewhere/n.rs\"]\n    mod n;\n}\n"),
        ),
        ("/elsewhere/n.rs", Content::Text("")),
    ],
    &["p/Cargo.toml"],
    &["virtual: Cargo.toml", "p/Cargo.toml: /elsewhere/n.rs", "p/Cargo.toml: p/src/lib.rs"]
)]
#[case::inline_directory_through_dot_dot(
    &[
        ("p/Cargo.toml", Content::Text("")),
        ("p/src/lib.rs", Content::Text("#[path = \"x/../u\"]\nmod m {\n    mod n;\n}\n")),
        ("p/src/x/other.rs", Content::Text("")),
        ("p/src/u/n.rs", Content::Text("")),
    ],
    &["p/Cargo.toml"],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/lib.rs", "p/Cargo.toml: p/src/u/n.rs"]
)]
#[case::file_in_an_existing_cfg_attr_directory(
    &[
        ("p/Cargo.toml", Content::Text("")),
        ("p/src/lib.rs", Content::Text("#[cfg_attr(unix, path = \"u\")]\nmod m {\n    mod n;\n}\n")),
        ("p/src/u/n.rs", Content::Text("")),
    ],
    &["p/Cargo.toml"],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/lib.rs", "p/Cargo.toml: p/src/u/n.rs"]
)]
#[case::file_two_packages_reach_is_loaded_once_by_its_owner(
    &[
        ("a/Cargo.toml", Content::Text("")),
        ("a/src/lib.rs", Content::Text("mod x;\n")),
        ("a/src/x.rs", Content::Text("")),
        ("b/Cargo.toml", Content::Text("")),
        ("b/src/lib.rs", Content::Text("#[path = \"../../a/src/x.rs\"]\nmod x;\n")),
    ],
    &["b/Cargo.toml", "a/Cargo.toml"],
    &["virtual: Cargo.toml", "a/Cargo.toml: a/src/lib.rs", "a/Cargo.toml: a/src/x.rs", "b/Cargo.toml: b/src/lib.rs"]
)]
fn loads_the_files_each_package_owns(
    #[case] files: &[(&str, Content)],
    #[case] manifests: &[&str],
    #[case] expected: &[&str],
) {
    assert_eq!(render(&load(files, manifests).unwrap()), expected);
}

#[rstest]
#[case::identifier_before_2024(
    Edition::Edition2021,
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/gen.rs", "p/Cargo.toml: p/src/lib.rs"]
)]
#[case::keyword_from_2024(
    Edition::Edition2024,
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/lib.rs"]
)]
fn modules_are_found_with_the_package_edition(#[case] edition: Edition, #[case] expected: &[&str]) {
    let files = [
        ("p/Cargo.toml", Content::Text("")),
        ("p/src/lib.rs", Content::Text("mod gen;\n")),
        ("p/src/gen.rs", Content::Text("")),
    ];
    assert_eq!(
        render(&load_in(edition, &files, &["p/Cargo.toml"]).unwrap()),
        expected
    );
}

/// - Each inline module has two possible directories, so the combinations double per level.
/// - Only existing directories are followed, each once however it is spelled, so 40 levels
///   stay cheap.
#[rstest]
#[case::missing_directory("x")]
#[case::same_directory(".")]
fn nested_cfg_attr_paths_follow_each_existing_directory_once(#[case] path: &str) {
    const LEVELS: usize = 40;
    let text = format!(
        "{}mod leaf;\n{}",
        format!("#[cfg_attr(never, path = \"{path}\")]\nmod m {{\n").repeat(LEVELS),
        "}\n".repeat(LEVELS)
    );
    let leaf = format!("p/src/{}leaf.rs", "m/".repeat(LEVELS));
    let workspace = load_p(&[
        ("p/src/lib.rs", Content::Text(text.leak())),
        (leaf.clone().leak(), Content::Text("")),
    ])
    .unwrap();
    assert_eq!(
        render(&workspace),
        [
            "virtual: Cargo.toml".to_owned(),
            "p/Cargo.toml: p/src/lib.rs".to_owned(),
            format!("p/Cargo.toml: {leaf}"),
        ]
    );
}

#[rstest]
#[case::declared_module_without_a_file(
    &[("p/src/lib.rs", Content::Text("mod a;\nmod gone;\n")), ("p/src/a.rs", Content::Text(""))],
    "p/src/lib.rs:2: no file for `mod gone;`, tried p/src/gone.rs, p/src/gone/mod.rs"
)]
#[case::comment_before_the_declaration(
    &[("p/src/lib.rs", Content::Text("mod a; // note\nmod gone;\n")), ("p/src/a.rs", Content::Text(""))],
    "p/src/lib.rs:2: no file for `mod gone;`, tried p/src/gone.rs, p/src/gone/mod.rs"
)]
#[case::module_only_a_second_route_declares(
    &[
        ("p/src/lib.rs", Content::Text("mod a;\n#[path = \"a.rs\"]\nmod again;\n")),
        ("p/src/a.rs", Content::Text("mod b;\n")),
        ("p/src/a/b.rs", Content::Text("")),
    ],
    "p/src/a.rs:1: no file for `mod b;`, tried p/src/b.rs, p/src/b/mod.rs"
)]
#[case::module_inside_an_inline_module_without_a_directory(
    &[("p/src/lib.rs", Content::Text("mod m {\n    mod gone;\n}\n"))],
    "p/src/lib.rs:2: no file for `mod gone;`, tried p/src/m/gone.rs, p/src/m/gone/mod.rs"
)]
#[case::inline_module_path_to_a_missing_directory_is_not_tried(
    &[("p/src/lib.rs", Content::Text("#[cfg_attr(unix, path = \"u\")]\nmod m {\n    mod gone;\n}\n"))],
    "p/src/lib.rs:3: no file for `mod gone;`, tried p/src/m/gone.rs, p/src/m/gone/mod.rs"
)]
// - The `linked_*` cases: a link in each place samlinter looks stops the run.
// - `Content::Link` models no target, so a dangling or looping link is the same case here;
//   the disk contract rows `broken.rs` and `loop.rs` pin that real ones are reported as links.
#[case::linked_target_root(
    &[
        ("p/src/lib.rs", Content::Link),
        ("p/real.rs", Content::Text("")),
    ],
    "p/src/lib.rs: samlinter does not follow symlinks"
)]
#[case::linked_readme(
    &[
        ("p/src/lib.rs", Content::Text("")),
        ("p/README.md", Content::Link),
        ("p/real.md", Content::Text("")),
    ],
    "p/README.md: samlinter does not follow symlinks"
)]
#[case::linked_config(
    &[
        ("p/src/lib.rs", Content::Text("")),
        ("samlinter.toml", Content::Link),
        ("shared/samlinter.toml", Content::Text(CONFIG)),
    ],
    "samlinter.toml: samlinter does not follow symlinks"
)]
#[case::linked_member_manifest(
    &[
        ("p/src/lib.rs", Content::Text("")),
        ("p/Cargo.toml", Content::Link),
        ("real/Cargo.toml", Content::Text("")),
    ],
    "p/Cargo.toml: samlinter does not follow symlinks"
)]
#[case::linked_path_target(
    &[
        ("p/src/lib.rs", Content::Text("#[path = \"x.rs\"]\nmod x;\n")),
        ("p/src/x.rs", Content::Link),
        ("p/src/real.rs", Content::Text("")),
    ],
    "p/src/x.rs: samlinter does not follow symlinks"
)]
#[case::link_in_a_middle_component(
    &[
        ("p/src/lib.rs", Content::Text("#[path = \"d/x.rs\"]\nmod x;\n")),
        ("p/src/d", Content::Link),
        ("p/real/x.rs", Content::Text("")),
    ],
    "p/src/d: samlinter does not follow symlinks"
)]
#[case::linked_cfg_attr_inline_directory(
    &[
        ("p/src/lib.rs", Content::Text("#[cfg_attr(unix, path = \"u\")]\nmod m {\n    mod n;\n}\n")),
        ("p/src/u", Content::Link),
        ("p/real/n.rs", Content::Text("")),
    ],
    "p/src/u: samlinter does not follow symlinks"
)]
#[case::linked_fixed_inline_directory(
    &[
        ("p/src/lib.rs", Content::Text("#[path = \"u\"]\nmod m {\n    mod n;\n}\n")),
        ("p/src/u", Content::Link),
        ("p/real/n.rs", Content::Text("")),
    ],
    "p/src/u: samlinter does not follow symlinks"
)]
#[case::link_left_by_dot_dot(
    &[
        ("p/src/lib.rs", Content::Text("#[path = \"d/../x.rs\"]\nmod x;\n")),
        ("p/src/d", Content::Link),
        ("p/real/inner.rs", Content::Text("")),
        ("p/src/x.rs", Content::Text("")),
        ("p/x.rs", Content::Text("")),
    ],
    "p/src/d: samlinter does not follow symlinks"
)]
#[case::linked_inline_module_directory(
    &[
        ("p/src/lib.rs", Content::Text("mod m {\n    mod n;\n}\n")),
        ("p/src/m", Content::Link),
        ("p/real/n.rs", Content::Text("")),
    ],
    "p/src/m: samlinter does not follow symlinks"
)]
#[case::link_outside_the_root(
    &[
        ("p/src/lib.rs", Content::Text("#[path = \"/elsewhere/x.rs\"]\nmod x;\n")),
        ("/elsewhere/x.rs", Content::Link),
        ("/elsewhere/real.rs", Content::Text("")),
    ],
    "/elsewhere/x.rs: samlinter does not follow symlinks"
)]
#[case::candidate_that_cannot_be_inspected(
    &[("p/src/lib.rs", Content::Text("mod a;\n")), ("p/src/a", Content::Forbidden)],
    "cannot inspect p/src/a/mod.rs: permission denied"
)]
#[case::cfg_attr_inline_path_into_a_forbidden_directory(
    &[
        ("p/src/lib.rs", Content::Text("#[cfg_attr(unix, path = \"u\")]\nmod m {\n    mod n;\n}\n")),
        ("p/src/u", Content::Forbidden),
    ],
    "cannot inspect p/src/u/n.rs: permission denied"
)]
#[case::fixed_inline_path_into_a_forbidden_directory(
    &[
        ("p/src/lib.rs", Content::Text("#[path = \"u\"]\nmod m {\n    mod n;\n}\n")),
        ("p/src/u", Content::Forbidden),
    ],
    "cannot inspect p/src/u/n.rs: permission denied"
)]
#[case::inline_module_in_a_forbidden_directory(
    &[
        ("p/src/lib.rs", Content::Text("mod m {\n    mod n;\n}\n")),
        ("p/src/m", Content::Forbidden),
    ],
    "cannot inspect p/src/m/n.rs: permission denied"
)]
#[case::cfg_attr_inline_directory_that_cannot_be_inspected(
    &[
        ("p/src/lib.rs", Content::Text("#[cfg_attr(unix, path = \"f/u\")]\nmod m {\n    mod n;\n}\n")),
        ("p/src/f", Content::Forbidden),
    ],
    "cannot inspect p/src/f/u: permission denied"
)]
#[case::fixed_inline_directory_that_cannot_be_inspected(
    &[
        ("p/src/lib.rs", Content::Text("#[path = \"f/u\"]\nmod m {\n    mod n;\n}\n")),
        ("p/src/f", Content::Forbidden),
    ],
    "cannot inspect p/src/f/u: permission denied"
)]
#[case::default_inline_directory_that_cannot_be_inspected(
    &[
        ("p/src/lib.rs", Content::Text("mod f {\n    mod m {\n        mod n;\n    }\n}\n")),
        ("p/src/f", Content::Forbidden),
    ],
    "cannot inspect p/src/f/m: permission denied"
)]
#[case::inline_directory_through_dot_dot_after_a_missing_directory(
    &[
        ("p/src/lib.rs", Content::Text("#[path = \"x/../u\"]\nmod m {\n    mod n;\n}\n")),
        ("p/src/u/n.rs", Content::Text("")),
    ],
    "p/src/lib.rs:3: no file for `mod n;`, tried p/src/x/../u/n.rs, p/src/x/../u/n/mod.rs"
)]
// A path ending in `/` or `/.` names a directory, so no file is there, as for rustc.
#[case::path_ending_in_a_separator(
    &[("p/src/lib.rs", Content::Text("#[path = \"x.rs/\"]\nmod x;\n")), ("p/src/x.rs", Content::Text(""))],
    "p/src/lib.rs:2: no file for `mod x;`, tried p/src/x.rs/"
)]
#[case::path_ending_in_a_separator_and_a_dot(
    &[("p/src/lib.rs", Content::Text("#[path = \"x.rs/.\"]\nmod x;\n")), ("p/src/x.rs", Content::Text(""))],
    "p/src/lib.rs:2: no file for `mod x;`, tried p/src/x.rs/."
)]
#[case::existing_inline_directory_is_tried_as_written(
    &[
        ("p/src/lib.rs", Content::Text("mod m {\n    mod gone;\n}\n")),
        ("p/src/m/other.rs", Content::Text("")),
    ],
    "p/src/lib.rs:2: no file for `mod gone;`, tried p/src/m/gone.rs, p/src/m/gone/mod.rs"
)]
#[case::second_spelling_of_a_directory_is_dropped(
    &[
        ("p/src/lib.rs", Content::Text("#[cfg_attr(unix, path = \"../src/m\")]\nmod m {\n    mod gone;\n}\n")),
        ("p/src/m/other.rs", Content::Text("")),
    ],
    "p/src/lib.rs:3: no file for `mod gone;`, tried p/src/m/gone.rs, p/src/m/gone/mod.rs"
)]
#[case::dot_dot_after_a_missing_directory_finds_nothing(
    &[
        ("p/src/lib.rs", Content::Text("#[path = \"gone/../x.rs\"]\nmod x;\n")),
        ("p/src/x.rs", Content::Text("")),
    ],
    "p/src/lib.rs:2: no file for `mod x;`, tried p/src/gone/../x.rs"
)]
#[case::dot_dot_after_a_file_finds_nothing(
    &[
        ("p/src/lib.rs", Content::Text("#[path = \"lib.rs/../x.rs\"]\nmod x;\n")),
        ("p/src/x.rs", Content::Text("")),
    ],
    "p/src/lib.rs:2: no file for `mod x;`, tried p/src/lib.rs/../x.rs"
)]
#[case::candidate_that_is_a_directory(
    &[("p/src/lib.rs", Content::Text("mod a;\n")), ("p/src/a.rs", Content::Directory)],
    "p/src/lib.rs:1: no file for `mod a;`, tried p/src/a.rs, p/src/a/mod.rs"
)]
#[case::cfg_attr_inline_path_naming_a_file_is_not_entered(
    &[
        ("p/src/lib.rs", Content::Text("#[cfg_attr(unix, path = \"u\")]\nmod m {\n    mod gone;\n}\n")),
        ("p/src/u", Content::Text("")),
    ],
    "p/src/lib.rs:3: no file for `mod gone;`, tried p/src/m/gone.rs, p/src/m/gone/mod.rs"
)]
#[case::fixed_inline_path_to_a_missing_directory(
    &[("p/src/lib.rs", Content::Text("#[path = \"other\"]\nmod m {\n    mod gone;\n}\n"))],
    "p/src/lib.rs:3: no file for `mod gone;`, tried p/src/other/gone.rs, p/src/other/gone/mod.rs"
)]
#[case::fixed_inner_path_to_a_missing_directory(
    &[("p/src/lib.rs", Content::Text("mod m {\n    #![path = \"other\"]\n    mod gone;\n}\n"))],
    "p/src/lib.rs:3: no file for `mod gone;`, tried p/src/other/gone.rs, p/src/other/gone/mod.rs"
)]
#[case::path_value_not_a_string(
    &[("p/src/lib.rs", Content::Text("#[path = 5]\nmod x;\n"))],
    "p/src/lib.rs:1: `path` attribute value is not a valid string literal"
)]
#[case::module_candidate_outside_the_root(
    &[("p/src/lib.rs", Content::Text("#[path = \"/elsewhere/x.rs\"]\nmod x;\n"))],
    "p/src/lib.rs:2: no file for `mod x;`, tried /elsewhere/x.rs"
)]
#[case::member_manifest_gone_before_it_is_read(
    &[("p/Cargo.toml", Content::Vanishing), ("p/src/lib.rs", Content::Text(""))],
    "cannot read p/Cargo.toml: entity not found"
)]
#[case::root_manifest_gone_before_it_is_read(
    &[("Cargo.toml", Content::Vanishing), ("p/src/lib.rs", Content::Text(""))],
    "cannot read Cargo.toml: entity not found"
)]
#[case::member_manifest_not_utf8(
    &[("p/Cargo.toml", Content::NotUtf8), ("p/src/lib.rs", Content::Text(""))],
    "cannot read p/Cargo.toml: stream did not contain valid UTF-8"
)]
#[case::virtual_root_manifest_not_utf8(
    &[("Cargo.toml", Content::NotUtf8), ("p/src/lib.rs", Content::Text(""))],
    "cannot read Cargo.toml: stream did not contain valid UTF-8"
)]
#[case::source_not_utf8(
    &[("p/src/lib.rs", Content::Text("mod a;\n")), ("p/src/a.rs", Content::NotUtf8)],
    "cannot read p/src/a.rs: stream did not contain valid UTF-8"
)]
#[case::source_through_dot_dot_not_utf8(
    &[
        ("p/src/lib.rs", Content::Text("#[path = \"../src/a.rs\"]\nmod a;\n")),
        ("p/src/a.rs", Content::NotUtf8),
    ],
    "cannot read p/src/a.rs: stream did not contain valid UTF-8"
)]
#[case::source_gone_before_it_is_read(
    &[("p/src/lib.rs", Content::Text("mod a;\n")), ("p/src/a.rs", Content::Vanishing)],
    "cannot read p/src/a.rs: entity not found"
)]
#[case::readme_gone_before_it_is_read(
    &[("p/src/lib.rs", Content::Text("")), ("p/README.md", Content::Vanishing)],
    "cannot read p/README.md: entity not found"
)]
#[case::virtual_root_readme_gone_before_it_is_read(
    &[("p/src/lib.rs", Content::Text("")), ("README.md", Content::Vanishing)],
    "cannot read README.md: entity not found"
)]
#[case::config_gone_before_it_is_read(
    &[("p/src/lib.rs", Content::Text("")), ("samlinter.toml", Content::Vanishing)],
    "cannot read samlinter.toml; every workspace needs one, see the README: entity not found"
)]
#[case::readme_not_utf8(
    &[("p/src/lib.rs", Content::Text("")), ("p/README.md", Content::NotUtf8)],
    "cannot read p/README.md: stream did not contain valid UTF-8"
)]
#[case::readme_unreadable(
    &[("p/src/lib.rs", Content::Text("")), ("p/README.md", Content::Directory)],
    "cannot read p/README.md: is a directory"
)]
#[case::virtual_root_readme_unreadable(
    &[("p/src/lib.rs", Content::Text("")), ("README.md", Content::Directory)],
    "cannot read README.md: is a directory"
)]
#[case::config_that_does_not_parse_stops_the_run_before_any_module_walk(
    &[
        ("p/src/lib.rs", Content::Text("mod gone;\n")),
        ("samlinter.toml", Content::Text("forbidden-words = [\n")),
    ],
    "invalid samlinter.toml: TOML parse error at line 1, column 20\n  |\n1 | forbidden-words = [\n  |                    ^\nunclosed array, expected `]`\n"
)]
#[case::absolute_exclude(
    &[("p/src/lib.rs", Content::Text("")), ("samlinter.toml", excluding("\"/ws/p\""))],
    "invalid samlinter.toml: TOML parse error at line 10, column 11\n   |\n10 | exclude = [\"/ws/p\"]\n   |           ^^^^^^^^^\n`exclude` entry `/ws/p` is absolute; write it relative to the workspace root\n"
)]
#[case::exclude_above_the_root(
    &[("p/src/lib.rs", Content::Text("")), ("samlinter.toml", excluding("\"..\""))],
    "invalid samlinter.toml: TOML parse error at line 10, column 11\n   |\n10 | exclude = [\"..\"]\n   |           ^^^^^^\n`exclude` entry `..` climbs above the workspace root\n"
)]
#[case::exclude_climbing_out_and_back(
    &[("p/src/lib.rs", Content::Text("")), ("samlinter.toml", excluding("\"p/../../ws/p\""))],
    "invalid samlinter.toml: TOML parse error at line 10, column 11\n   |\n10 | exclude = [\"p/../../ws/p\"]\n   |           ^^^^^^^^^^^^^^^^\n`exclude` entry `p/../../ws/p` climbs above the workspace root\n"
)]
// The disk checks of an entry live in `exclude`; this pins that the load names the config.
#[case::exclude_naming_nothing(
    &[("p/src/lib.rs", Content::Text("")), ("samlinter.toml", excluding("\"p/gone\""))],
    "invalid samlinter.toml: `exclude` entry `p/gone` names no file or directory"
)]
fn load_errors_name_the_file(#[case] files: &[(&str, Content)], #[case] expected: &str) {
    let error = load_p(files).err().unwrap();
    assert_eq!(format!("{error:#}"), expected);
}

#[rstest]
#[case::manifest_naming_the_filesystem_root("/", &[], "cannot read /: is a directory")]
#[case::target_root_naming_the_filesystem_root(
    "/ws/p/Cargo.toml",
    &["/ws/.."],
    "cannot read /: is a directory"
)]
#[case::target_root_ending_in_dot_dot(
    "/ws/p/Cargo.toml",
    &["/ws/p/src/.."],
    "cannot read p/src/..: entity not found"
)]
#[case::absent_target_root(
    "/ws/p/Cargo.toml",
    &["/ws/p/lib.rs"],
    "cannot read p/lib.rs: entity not found"
)]
#[case::target_root_in_an_absent_directory(
    "/ws/p/Cargo.toml",
    &["/ws/p/gone/lib.rs"],
    "cannot read p/gone/lib.rs: entity not found"
)]
fn unusable_metadata_paths_are_errors(
    #[case] manifest_path: &str,
    #[case] roots: &[&str],
    #[case] expected: &str,
) {
    let memory = Memory::new(
        [
            ("Cargo.toml", Content::Text("[workspace]\n")),
            ("samlinter.toml", Content::Text(CONFIG)),
            ("p/Cargo.toml", Content::Text("")),
        ]
        .map(|(path, content)| (Path::new(ROOT).join(path), content)),
    );
    let package = PackageMetadata {
        manifest_path: PathBuf::from(manifest_path),
        kind: PackageKind::Library,
        edition: Edition::Edition2024,
        dependencies: Vec::new(),
        targets: library_targets(roots),
    };
    let error = assemble(&memory, Path::new(ROOT), vec![package])
        .err()
        .unwrap();
    assert_eq!(format!("{error:#}"), expected);
}

/// Library targets at `roots`.
fn library_targets(roots: &[&str]) -> Vec<Target> {
    roots
        .iter()
        .map(|root| Target {
            root: PathBuf::from(root),
            reach: Reach::Library,
            test: TestCode::NotTest,
        })
        .collect()
}

/// The root manifest is read on its own, as a root package's manifest or a virtual root's.
#[rstest]
#[case::root_package(
    &[
        ("Cargo.toml", Content::Link),
        ("real/Cargo.toml", Content::Text("[package]\n")),
        ("src/main.rs", Content::Text("fn main() {}\n")),
    ],
    &["Cargo.toml"]
)]
#[case::virtual_root(
    &[
        ("Cargo.toml", Content::Link),
        ("real/Cargo.toml", Content::Text("[workspace]\n")),
        ("p/Cargo.toml", Content::Text("")),
        ("p/src/lib.rs", Content::Text("")),
    ],
    &["p/Cargo.toml"]
)]
fn linked_root_manifest_stops_the_run(
    #[case] files: &[(&str, Content)],
    #[case] manifests: &[&str],
) {
    let error = load(files, manifests).err().unwrap();
    assert_eq!(
        format!("{error:#}"),
        "Cargo.toml: samlinter does not follow symlinks"
    );
}

/// A member directory cargo reports is a link: the walk stops at it before reading below.
#[test]
fn linked_member_directory_stops_the_run() {
    let files = [
        ("m", Content::Link),
        ("real/Cargo.toml", Content::Text("")),
        ("real/src/lib.rs", Content::Text("")),
    ];
    let error = load(&files, &["m/Cargo.toml"]).err().unwrap();
    assert_eq!(
        format!("{error:#}"),
        "m: samlinter does not follow symlinks"
    );
}

/// Every package's module walk runs before any manifest is read, so a module error, in the same
/// package or a later one, comes before an unreadable manifest.
#[rstest]
#[case::module_error_before_its_own_manifest(
    &[
        ("a/Cargo.toml", Content::NotUtf8),
        ("a/src/lib.rs", Content::Text("mod gone;\n")),
    ],
    &["a/Cargo.toml"],
    "a/src/lib.rs:1: no file for `mod gone;`, tried a/src/gone.rs, a/src/gone/mod.rs"
)]
#[case::later_module_error_before_an_earlier_manifest(
    &[
        ("a/Cargo.toml", Content::NotUtf8),
        ("a/src/lib.rs", Content::Text("")),
        ("b/Cargo.toml", Content::Text("")),
        ("b/src/lib.rs", Content::Text("mod gone;\n")),
    ],
    &["a/Cargo.toml", "b/Cargo.toml"],
    "b/src/lib.rs:1: no file for `mod gone;`, tried b/src/gone.rs, b/src/gone/mod.rs"
)]
fn first_error_stops_the_load(
    #[case] files: &[(&str, Content)],
    #[case] manifests: &[&str],
    #[case] expected: &str,
) {
    let error = load(files, manifests).err().unwrap();
    assert_eq!(format!("{error:#}"), expected);
}

#[test]
fn two_packages_on_one_manifest_are_an_error() {
    let files = [
        ("p/Cargo.toml", Content::Text("")),
        ("p/src/lib.rs", Content::Text("")),
    ];
    let error = load(&files, &["p/Cargo.toml", "p/Cargo.toml"])
        .err()
        .unwrap();
    assert_eq!(
        format!("{error:#}"),
        "p/Cargo.toml: two workspace packages resolve to this manifest"
    );
}

#[test]
fn root_named_through_dot_dot_shows_paths_relative_to_its_normalized_form() {
    let files = [
        ("p/Cargo.toml", Content::Text("")),
        ("p/src/lib.rs", Content::Text("")),
    ];
    let workspace = load_from(
        Path::new("/ws/p/.."),
        &files,
        &[("p/Cargo.toml", Edition::Edition2024)],
    )
    .unwrap();
    assert_eq!(
        (render(&workspace), workspace.config.shown),
        (
            vec![
                "virtual: Cargo.toml".to_owned(),
                "p/Cargo.toml: p/src/lib.rs".to_owned()
            ],
            PathBuf::from("samlinter.toml")
        )
    );
}

/// What `Above` answers for one path at or above the root, in place of `Memory`.
type Given = (&'static str, Result<Unfollowed, io::ErrorKind>);

/// - A `Memory` whose `given` paths, the workspace root `/ws/root` or directories above it,
///   answer as listed.
/// - `Memory` holds no entry below a link, so this stub answers for those paths.
struct Above {
    memory: Memory,
    given: &'static [Given],
}

impl Files for Above {
    fn read(&self, path: &Path) -> io::Result<String> {
        self.memory.read(path)
    }

    fn entry(&self, path: &Path) -> io::Result<Unfollowed> {
        self.given
            .iter()
            .find(|(given, _)| Path::new(given) == path)
            .map_or_else(
                || self.memory.entry(path),
                |(_, answer)| answer.map_err(io::Error::from),
            )
    }
}

const LINKED_ROOT: &[Given] = &[("/ws/root", Ok(Unfollowed::Symlink))];

const LINKED_ANCESTOR: &[Given] = &[("/ws", Ok(Unfollowed::Symlink))];

/// - Loads the workspace `/ws/root` on `Above` answering `given`.
/// - Its one package has the manifest `manifest` and the target roots `roots`; `p/src/lib.rs`
///   holds `lib`.
fn load_above(
    given: &'static [Given],
    lib: &'static str,
    manifest: &str,
    roots: &[&str],
) -> Result<Workspace> {
    let memory = Memory::new(
        [
            ("root/Cargo.toml", Content::Text("[workspace]\n")),
            ("root/samlinter.toml", Content::Text(CONFIG)),
            ("root/p/Cargo.toml", Content::Text("")),
            ("root/p/src/lib.rs", Content::Text(lib)),
            (
                "root/p/src/a.rs",
                Content::Text("#[path = \"../../../x.rs\"]\nmod x;\n"),
            ),
            ("root/p/src/y.rs", Content::Text("")),
            ("root/p/src/real/n.rs", Content::Text("")),
            ("root/p/src/empty/other.rs", Content::Text("")),
            ("x.rs", Content::Text("")),
            ("n.rs", Content::Text("")),
        ]
        .map(|(path, content)| (Path::new(ROOT).join(path), content)),
    );
    let package = PackageMetadata {
        manifest_path: PathBuf::from(manifest),
        kind: PackageKind::Library,
        edition: Edition::Edition2024,
        dependencies: Vec::new(),
        targets: library_targets(roots),
    };
    assemble(
        &Above { memory, given },
        Path::new("/ws/root"),
        vec![package],
    )
}

/// `render`, then every warning as output shows it.
fn render_with_warnings(workspace: &Workspace) -> (Vec<String>, Vec<String>) {
    (
        render(workspace),
        workspace.warnings.iter().map(ToString::to_string).collect(),
    )
}

const NOT_FOLLOWED: &str =
    "`#[path]` climbs above the symlinked workspace root; module not followed";

/// - The root `/ws/root` and its ancestors are taken as given, never looked up on the way in.
/// - A `..` leaving one of them that is a symlink would lead where the link points, so the
///   module is not followed and a warning names its declaration.
/// - Leaving a directory that is no symlink resolves as written, also above the root.
#[rstest]
#[case::leaving_the_linked_root(
    LINKED_ROOT,
    "#[path = \"../../../x.rs\"]\nmod x;\n",
    &[],
    &["p/src/lib.rs:2"]
)]
#[case::leaving_a_linked_ancestor(
    LINKED_ANCESTOR,
    "#[path = \"../../../../x.rs\"]\nmod x;\n",
    &[],
    &["p/src/lib.rs:2"]
)]
#[case::below_a_linked_ancestor(
    LINKED_ANCESTOR,
    "#[path = \"../../../x.rs\"]\nmod x;\n",
    &["p/Cargo.toml: /ws/x.rs"],
    &[]
)]
#[case::nothing_linked(
    &[],
    "#[path = \"../../../x.rs\"]\nmod x;\n",
    &["p/Cargo.toml: /ws/x.rs"],
    &[]
)]
#[case::cfg_attr_path_with_the_default_file_missing(
    LINKED_ROOT,
    "#[cfg_attr(unix, path = \"../../../x.rs\")]\nmod x;\n",
    &[],
    &["p/src/lib.rs:2"]
)]
#[case::cfg_attr_path_beside_the_default_file(
    LINKED_ROOT,
    "#[cfg_attr(unix, path = \"../../../x.rs\")]\nmod y;\n",
    &["p/Cargo.toml: p/src/y.rs"],
    &["p/src/lib.rs:2"]
)]
#[case::inline_module_directory(
    LINKED_ROOT,
    "#[path = \"../../..\"]\nmod m {\n    mod n;\n}\n",
    &[],
    &["p/src/lib.rs:3"]
)]
// The climbing candidates come first, then a found one, then a missing one.
#[case::climbing_directory_then_a_cfg_attr_directory_holding_the_file(
    LINKED_ROOT,
    "#[cfg_attr(unix, path = \"real\")]\n#[path = \"../../..\"]\nmod m {\n    mod n;\n}\n",
    &["p/Cargo.toml: p/src/real/n.rs"],
    &["p/src/lib.rs:4"]
)]
// The climbing candidates come first, then only missing ones: a warning, never an error.
#[case::climbing_directory_then_an_empty_cfg_attr_directory(
    LINKED_ROOT,
    "#[cfg_attr(unix, path = \"empty\")]\n#[path = \"../../..\"]\nmod m {\n    mod n;\n}\n",
    &[],
    &["p/src/lib.rs:4"]
)]
// - `a.rs` is reached twice, as `a.rs` and through `#[path]`, and warns once.
// - Its warning sorts before the one `lib.rs`, read first, gives.
#[case::warnings_sorted_and_each_once(
    LINKED_ROOT,
    "mod a;\n#[path = \"a.rs\"]\nmod again;\n#[path = \"../../../x.rs\"]\nmod x;\n",
    &["p/Cargo.toml: p/src/a.rs"],
    &["p/src/a.rs:2", "p/src/lib.rs:5"]
)]
fn path_climbing_out_of_a_linked_root_is_not_followed(
    #[case] given: &'static [Given],
    #[case] lib: &'static str,
    #[case] reached: &[&str],
    #[case] warned: &[&str],
) {
    let workspace = load_above(
        given,
        lib,
        "/ws/root/p/Cargo.toml",
        &["/ws/root/p/src/lib.rs"],
    )
    .unwrap();
    // `render` orders a package's files by their absolute path.
    let mut sources: Vec<&str> = ["p/Cargo.toml: p/src/lib.rs"]
        .into_iter()
        .chain(reached.iter().copied())
        .collect();
    sources.sort_by_key(|line| {
        line.split_once(": ")
            .map(|(_, shown)| Path::new("/ws/root").join(shown))
    });
    let expected: Vec<String> = ["virtual: Cargo.toml"]
        .into_iter()
        .chain(sources)
        .map(ToString::to_string)
        .collect();
    let warnings: Vec<String> = warned
        .iter()
        .map(|place| format!("{place}: {NOT_FOLLOWED}"))
        .collect();
    assert_eq!(render_with_warnings(&workspace), (expected, warnings));
}

/// A path cargo reports that climbs out of the linked root is not followed either.
#[rstest]
#[case::target_root(
    "/ws/root/p/Cargo.toml",
    &["/ws/root/p/src/lib.rs", "/ws/root/p/../../x.rs"],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/lib.rs"],
    "p/../../x.rs"
)]
#[case::manifest(
    "/ws/root/p/../../root/p/Cargo.toml",
    &["/ws/root/p/src/lib.rs"],
    &["virtual: Cargo.toml"],
    "p/../../root/p/Cargo.toml"
)]
fn cargo_path_climbing_out_of_a_linked_root_is_not_followed(
    #[case] manifest: &str,
    #[case] roots: &[&str],
    #[case] reached: &[&str],
    #[case] warned: &str,
) {
    let workspace = load_above(LINKED_ROOT, "", manifest, roots).unwrap();
    assert_eq!(
        render_with_warnings(&workspace),
        (
            reached.iter().map(ToString::to_string).collect(),
            vec![format!(
                "{warned}: climbs above the symlinked workspace root; not followed"
            )]
        )
    );
}

/// - A `..` leaving the root or a directory above it looks that directory up.
/// - It must still be a directory; a failed lookup names it.
#[rstest]
#[case::root_is_a_file(
    &[("/ws/root", Ok(Unfollowed::File))],
    "#[path = \"../../../x.rs\"]\nmod x;\n",
    ".: the workspace root or a directory above it is not a directory"
)]
#[case::ancestor_is_gone(
    &[("/ws", Ok(Unfollowed::Neither))],
    "#[path = \"../../../../x.rs\"]\nmod x;\n",
    "/ws: the workspace root or a directory above it is not a directory"
)]
#[case::root_cannot_be_inspected(
    &[("/ws/root", Err(io::ErrorKind::PermissionDenied))],
    "#[path = \"../../../x.rs\"]\nmod x;\n",
    "cannot inspect .: permission denied"
)]
#[case::ancestor_cannot_be_inspected(
    &[("/ws", Err(io::ErrorKind::PermissionDenied))],
    "#[path = \"../../../../x.rs\"]\nmod x;\n",
    "cannot inspect /ws: permission denied"
)]
fn leaving_the_root_or_an_ancestor_needs_a_directory(
    #[case] given: &'static [Given],
    #[case] lib: &'static str,
    #[case] expected: &str,
) {
    let error = load_above(
        given,
        lib,
        "/ws/root/p/Cargo.toml",
        &["/ws/root/p/src/lib.rs"],
    )
    .err()
    .unwrap();
    assert_eq!(format!("{error:#}"), expected);
}

/// `samlinter.toml` with no forbidden words and no subscriber crates, excluding `entries`.
fn excluding(entries: &str) -> Content {
    Content::Text(format!("{CONFIG}exclude = [{entries}]\n").leak())
}

/// An excluded Rust file is never read, so neither its text nor its `mod` declarations matter.
#[rstest]
#[case::directory(
    &[
        ("samlinter.toml", excluding("\"p/src/generated\"")),
        ("p/src/lib.rs", Content::Text("mod generated;\nmod kept;\n")),
        ("p/src/generated/mod.rs", Content::NotUtf8),
        ("p/src/kept.rs", Content::Text("")),
    ],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/kept.rs", "p/Cargo.toml: p/src/lib.rs"]
)]
#[case::file_whose_modules_are_not_followed(
    &[
        ("samlinter.toml", excluding("\"p/src/generated.rs\"")),
        ("p/src/lib.rs", Content::Text("mod generated;\n")),
        ("p/src/generated.rs", Content::Text("mod gone;\n")),
    ],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/lib.rs"]
)]
#[case::target_root(
    &[
        ("samlinter.toml", excluding("\"p/src/lib.rs\"")),
        ("p/src/lib.rs", Content::NotUtf8),
    ],
    &["virtual: Cargo.toml"]
)]
#[case::entry_through_dot_dot(
    &[
        ("samlinter.toml", excluding("\"p/src/../src/generated.rs\"")),
        ("p/src/lib.rs", Content::Text("mod generated;\n")),
        ("p/src/generated.rs", Content::NotUtf8),
    ],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/lib.rs"]
)]
#[case::sibling_sharing_a_prefix_is_kept(
    &[
        ("samlinter.toml", excluding("\"p/src/gen\"")),
        ("p/src/lib.rs", Content::Text("mod generated;\n")),
        ("p/src/gen", Content::Directory),
        ("p/src/generated.rs", Content::Text("")),
    ],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/generated.rs", "p/Cargo.toml: p/src/lib.rs"]
)]
// The lookup stops at the excluded directory: a symlink below it is never met.
#[case::symlink_below_an_excluded_directory(
    &[
        ("samlinter.toml", excluding("\"p/src/generated\"")),
        ("p/src/lib.rs", Content::Text("mod generated;\n")),
        ("p/src/generated/mod.rs", Content::Link),
    ],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/lib.rs"]
)]
#[case::denied_directory_below_an_excluded_one(
    &[
        ("samlinter.toml", excluding("\"p/src/generated\"")),
        ("p/src/lib.rs", Content::Text("#[path = \"generated/f/x.rs\"]\nmod x;\n")),
        ("p/src/generated/f", Content::Forbidden),
    ],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/lib.rs"]
)]
// The first written component an entry covers ends the lookup, a later `..` included.
#[case::path_through_an_excluded_directory(
    &[
        ("samlinter.toml", excluding("\"p/src/generated\"")),
        ("p/src/lib.rs", Content::Text("#[path = \"generated/../kept.rs\"]\nmod kept;\n")),
        ("p/src/generated/other.rs", Content::Text("")),
        ("p/src/kept.rs", Content::Text("")),
    ],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/lib.rs"]
)]
#[case::inline_module_directory(
    &[
        ("samlinter.toml", excluding("\"p/src/generated\"")),
        ("p/src/lib.rs", Content::Text("#[path = \"generated\"]\nmod m {\n    mod n;\n}\n")),
        ("p/src/generated/n.rs", Content::NotUtf8),
    ],
    &["virtual: Cargo.toml", "p/Cargo.toml: p/src/lib.rs"]
)]
fn excluded_sources_are_not_read(#[case] files: &[(&str, Content)], #[case] expected: &[&str]) {
    assert_eq!(render(&load_p(files).unwrap()), expected);
}

/// No rule reports a finding in an excluded file: manifests, READMEs and `samlinter.toml` are
/// still read, their findings dropped.
#[rstest]
#[case::nothing_excluded(
    "",
    &[
        "Cargo.toml: panic_strategy: no `[profile.dev]` with `panic = \"abort\"`",
        "Cargo.toml: panic_strategy: no `[profile.release]` with `panic = \"abort\"`",
        "README.md:1:3: em_dash: em-dash (U+2014)",
        "p/Cargo.toml:1:2: feature_flags: `[features]` table",
        "p/README.md:1:3: em_dash: em-dash (U+2014)",
        "p/src/lib.rs:1:1: restricted_visibility: `pub(crate)` bypasses the module hierarchy",
        "samlinter.toml:1:5: em_dash: em-dash (U+2014)",
    ]
)]
#[case::root_manifest(
    "\"Cargo.toml\"",
    &[
        "README.md:1:3: em_dash: em-dash (U+2014)",
        "p/Cargo.toml:1:2: feature_flags: `[features]` table",
        "p/README.md:1:3: em_dash: em-dash (U+2014)",
        "p/src/lib.rs:1:1: restricted_visibility: `pub(crate)` bypasses the module hierarchy",
        "samlinter.toml:1:5: em_dash: em-dash (U+2014)",
    ]
)]
#[case::member_manifest(
    "\"p/Cargo.toml\"",
    &[
        "Cargo.toml: panic_strategy: no `[profile.dev]` with `panic = \"abort\"`",
        "Cargo.toml: panic_strategy: no `[profile.release]` with `panic = \"abort\"`",
        "README.md:1:3: em_dash: em-dash (U+2014)",
        "p/README.md:1:3: em_dash: em-dash (U+2014)",
        "p/src/lib.rs:1:1: restricted_visibility: `pub(crate)` bypasses the module hierarchy",
        "samlinter.toml:1:5: em_dash: em-dash (U+2014)",
    ]
)]
#[case::readmes_and_config(
    "\"README.md\", \"p/README.md\", \"samlinter.toml\"",
    &[
        "Cargo.toml: panic_strategy: no `[profile.dev]` with `panic = \"abort\"`",
        "Cargo.toml: panic_strategy: no `[profile.release]` with `panic = \"abort\"`",
        "p/Cargo.toml:1:2: feature_flags: `[features]` table",
        "p/src/lib.rs:1:1: restricted_visibility: `pub(crate)` bypasses the module hierarchy",
    ]
)]
#[case::package_directory(
    "\"p\"",
    &[
        "Cargo.toml: panic_strategy: no `[profile.dev]` with `panic = \"abort\"`",
        "Cargo.toml: panic_strategy: no `[profile.release]` with `panic = \"abort\"`",
        "README.md:1:3: em_dash: em-dash (U+2014)",
        "samlinter.toml:1:5: em_dash: em-dash (U+2014)",
    ]
)]
#[case::the_whole_root("\".\"", &[])]
fn excluded_files_get_no_findings(#[case] entries: &str, #[case] expected: &[&str]) {
    let config = format!("# a \u{2014}\n{CONFIG}exclude = [{entries}]\n");
    let files = [
        ("samlinter.toml", Content::Text(config.leak())),
        ("README.md", Content::Text("a \u{2014}\n")),
        ("p/Cargo.toml", Content::Text("[features]\n")),
        ("p/README.md", Content::Text("a \u{2014}\n")),
        ("p/src/lib.rs", Content::Text("pub(crate) fn f() {}\n")),
    ];
    let workspace = load(&files, &["p/Cargo.toml"]).unwrap();
    let findings: Vec<String> = check::run(&workspace)
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(findings, expected);
}

/// `exclude = ["."]` covers the root, never a member outside it.
#[test]
fn excluding_the_root_keeps_files_outside_it() {
    let files = [
        ("samlinter.toml", excluding("\".\"")),
        ("/elsewhere/Cargo.toml", Content::Text("[features]\n")),
        (
            "/elsewhere/src/lib.rs",
            Content::Text("pub(crate) fn f() {}\n"),
        ),
    ];
    let workspace = load(&files, &["/elsewhere/Cargo.toml"]).unwrap();
    let findings: Vec<String> = check::run(&workspace)
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        findings,
        [
            "/elsewhere/Cargo.toml:1:2: feature_flags: `[features]` table",
            "/elsewhere/src/lib.rs:1:1: restricted_visibility: `pub(crate)` bypasses the module hierarchy",
        ]
    );
}

/// `samlinter.toml` with `banned-files = [names]` and, when given, one `exclude` entry.
fn banning(names: &str, exclude: Option<&str>) -> Content {
    let excluded = exclude.map_or_else(String::new, |entry| format!("exclude = [{entry}]\n"));
    Content::Text(
        format!(
            "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = [{names}]\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\n{excluded}"
        )
        .leak(),
    )
}

/// - A banned name (`banned-files`) occupying a file in the workspace root or a package
///   directory is a finding at the file.
/// - A directory of the name is not the banned file, a name below any other directory of
///   the workspace is not looked up (there is no directory walk), and an excluded name is
///   silenced like every rule.
#[rstest]
#[case::root_and_member(
    banning("\"rust-toolchain\", \"rust-toolchain.toml\"", None),
    &[
        ("rust-toolchain", Content::Text("1.85.0\n")),
        ("p/rust-toolchain.toml", Content::Text("")),
    ],
    &[
        "p/rust-toolchain.toml: banned_file: `banned-files` in samlinter.toml bans this file; delete it",
        "rust-toolchain: banned_file: `banned-files` in samlinter.toml bans this file; delete it",
    ]
)]
#[case::a_directory_is_not_the_file(
    banning("\"rust-toolchain\"", None),
    &[("p/rust-toolchain", Content::Directory)],
    &[]
)]
#[case::outside_the_root_and_package_directories(
    banning("\"rust-toolchain\"", None),
    &[("vendor/rust-toolchain", Content::Text(""))],
    &[]
)]
#[case::excluded(
    banning("\"rust-toolchain\"", Some("\"rust-toolchain\"")),
    &[("rust-toolchain", Content::Text(""))],
    &[]
)]
fn banned_file_findings(
    #[case] config: Content,
    #[case] files: &[(&str, Content)],
    #[case] expected: &[&str],
) {
    let mut entries: Vec<(&str, Content)> = vec![
        ("samlinter.toml", config),
        ("p/Cargo.toml", Content::Text("")),
    ];
    entries.extend_from_slice(files);
    let workspace = load(&entries, &["p/Cargo.toml"]).unwrap();
    let findings: Vec<String> = check::run(&workspace)
        .unwrap()
        .iter()
        .filter(|finding| finding.rule == Rule::BannedFile)
        .map(ToString::to_string)
        .collect();
    assert_eq!(findings, expected);
}

/// - A `slow-timeout` key at any depth of `.config/nextest.toml` at the workspace root is a
///   finding at the file: an override block, a profile setting, an inline table, a dotted
///   key, and a slow-timeout only a nested array or table value holds.
/// - The file absent, or present without the key, is not a finding. A directory of the name
///   is not the file. An unparsable file is an error: samlinter cannot inspect it.
#[rstest]
#[case::absent(&[], &[])]
#[case::clean_without_the_key(
    &[(".config/nextest.toml", Content::Text("retries = 1\n"))],
    &[]
)]
#[case::override_block(
    &[(".config/nextest.toml", Content::Text("[[profile.default.overrides]]\nfilter = 'package(p)'\nslow-timeout = { period = \"60s\", terminate-after = 45 }\n"))],
    &[".config/nextest.toml: nextest_slow_timeout: `slow-timeout` in .config/nextest.toml waits a slow test out instead of fixing it; delete it"]
)]
#[case::profile_level(
    &[(".config/nextest.toml", Content::Text("[profile.default]\nslow-timeout = \"60s\"\n"))],
    &[".config/nextest.toml: nextest_slow_timeout: `slow-timeout` in .config/nextest.toml waits a slow test out instead of fixing it; delete it"]
)]
#[case::dotted_key(
    &[(".config/nextest.toml", Content::Text("[profile.default]\nslow-timeout.period = \"60s\"\n"))],
    &[".config/nextest.toml: nextest_slow_timeout: `slow-timeout` in .config/nextest.toml waits a slow test out instead of fixing it; delete it"]
)]
#[case::inside_an_array(
    &[(".config/nextest.toml", Content::Text("retries = [{ slow-timeout = \"60s\" }]\n"))],
    &[".config/nextest.toml: nextest_slow_timeout: `slow-timeout` in .config/nextest.toml waits a slow test out instead of fixing it; delete it"]
)]
#[case::a_directory_is_not_the_file(
    &[(".config/nextest.toml", Content::Directory)],
    &[]
)]
fn nextest_slow_timeout_findings(#[case] files: &[(&str, Content)], #[case] expected: &[&str]) {
    let mut entries: Vec<(&str, Content)> = vec![("p/Cargo.toml", Content::Text(""))];
    entries.extend_from_slice(files);
    let workspace = load(&entries, &["p/Cargo.toml"]).unwrap();
    let findings: Vec<String> = check::run(&workspace)
        .unwrap()
        .iter()
        .filter(|finding| finding.rule == Rule::NextestSlowTimeout)
        .map(ToString::to_string)
        .collect();
    assert_eq!(findings, expected);
}

/// Every anti-smear switch on, for the rules the enum index feeds.
const ANTI_SMEAR_ON: &str = "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = true\nban-enum-peel = true\nban-hand-rolled-match = true\nban-boolean-state-pairs = true\nban-all-variants-array = false\nsubscriber-crates = []\n";

/// The enum index feeds `enum_peel` through `check::run`: a file the walk parsed indexes
/// its enums workspace-wide, and an excluded file's enums stay out of the index, so an
/// `if let` on one is silent.
#[rstest]
#[case::the_walk_indexes_a_declared_enum(
    "",
    &["p/src/lib.rs:4:5: enum_peel: `if let` peels one case of `Color` off: match every variant exhaustively instead"]
)]
#[case::an_excluded_files_enums_stay_unindexed(
    "\nexclude = [\"p/src/color.rs\"]\n",
    &[]
)]
fn enum_peel_runs_on_the_enums_the_walk_indexed(#[case] exclude: &str, #[case] expected: &[&str]) {
    let config = format!("{ANTI_SMEAR_ON}{exclude}");
    let files = [
        ("samlinter.toml", Content::Text(config.leak())),
        ("p/Cargo.toml", Content::Text("")),
        (
            "p/src/lib.rs",
            Content::Text(
                "mod color;\n\nfn f(c: Color) {\n    if let Color::Red = c {\n        paint();\n    }\n}\n",
            ),
        ),
        (
            "p/src/color.rs",
            Content::Text("pub enum Color { Red, Green, Blue }\n"),
        ),
    ];
    let workspace = load(&files, &["p/Cargo.toml"]).unwrap();
    let findings: Vec<String> = check::run(&workspace)
        .unwrap()
        .iter()
        .filter(|finding| finding.rule == Rule::EnumPeel)
        .map(ToString::to_string)
        .collect();
    assert_eq!(findings, expected);
}

/// With `ban-hand-rolled-match = true`, the two-if-let chain on one identical scrutinee
/// is one finding at the chain head, through the full `check::run` pipeline.
#[test]
fn hand_rolled_match_runs_on_the_chain() {
    let files = [
        ("samlinter.toml", Content::Text(ANTI_SMEAR_ON)),
        ("p/Cargo.toml", Content::Text("")),
        (
            "p/src/lib.rs",
            Content::Text(
                "fn f(c: Color) {\n    if let Color::Red = c {\n        paint();\n    } else if let Color::Red = c {\n        rust();\n    }\n}\n",
            ),
        ),
    ];
    let workspace = load(&files, &["p/Cargo.toml"]).unwrap();
    let findings: Vec<String> = check::run(&workspace)
        .unwrap()
        .iter()
        .filter(|finding| finding.rule == Rule::HandRolledMatch)
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        findings,
        [
            "p/src/lib.rs:2:5: hand_rolled_match: an if-let chain on one identical scrutinee hand-rolls a match: match on it exhaustively instead"
        ]
    );
}

/// With `ban-boolean-state-pairs = true`, the two-`is_`-bool struct is one finding at
/// the `struct` keyword, through the full `check::run` pipeline.
#[test]
fn boolean_state_pairs_runs_on_the_struct() {
    let files = [
        ("samlinter.toml", Content::Text(ANTI_SMEAR_ON)),
        ("p/Cargo.toml", Content::Text("")),
        (
            "p/src/lib.rs",
            Content::Text("struct Connection {\n    is_open: bool,\n    is_tls: bool,\n}\n"),
        ),
    ];
    let workspace = load(&files, &["p/Cargo.toml"]).unwrap();
    let findings: Vec<String> = check::run(&workspace)
        .unwrap()
        .iter()
        .filter(|finding| finding.rule == Rule::BooleanStatePairs)
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        findings,
        [
            "p/src/lib.rs:1:1: boolean_state_pairs: boolean fields split one state across several bits: model the legal states as one enum instead"
        ]
    );
}

/// With `ban-enum-peel = false`, the peel `enum_peel_runs_on_the_enums_the_walk_indexed`
/// reports stays silent: the switch gates the rule, the file and the index unchanged.
#[test]
fn enum_peel_off_skips_the_peel() {
    let config = "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = true\nban-enum-peel = false\nban-hand-rolled-match = true\nban-boolean-state-pairs = true\nban-all-variants-array = false\nsubscriber-crates = []\n";
    let files = [
        ("samlinter.toml", Content::Text(config)),
        ("p/Cargo.toml", Content::Text("")),
        (
            "p/src/lib.rs",
            Content::Text(
                "mod color;\n\nfn f(c: Color) {\n    if let Color::Red = c {\n        paint();\n    }\n}\n",
            ),
        ),
        (
            "p/src/color.rs",
            Content::Text("pub enum Color { Red, Green, Blue }\n"),
        ),
    ];
    let workspace = load(&files, &["p/Cargo.toml"]).unwrap();
    let findings: Vec<String> = check::run(&workspace)
        .unwrap()
        .iter()
        .filter(|finding| finding.rule == Rule::EnumPeel)
        .map(ToString::to_string)
        .collect();
    assert_eq!(findings, Vec::<String>::new());
}

/// With `ban-hand-rolled-match = false`, the two-if-let chain on one identical scrutinee
/// its rule reports at the head stays silent.
#[test]
fn hand_rolled_match_off_skips_the_chain() {
    let config = "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = true\nban-enum-peel = true\nban-hand-rolled-match = false\nban-boolean-state-pairs = true\nban-all-variants-array = false\nsubscriber-crates = []\n";
    let files = [
        ("samlinter.toml", Content::Text(config)),
        ("p/Cargo.toml", Content::Text("")),
        (
            "p/src/lib.rs",
            Content::Text(
                "fn f(c: Color) {\n    if let Color::Red = c {\n        paint();\n    } else if let Color::Red = c {\n        rust();\n    }\n}\n",
            ),
        ),
    ];
    let workspace = load(&files, &["p/Cargo.toml"]).unwrap();
    let findings: Vec<String> = check::run(&workspace)
        .unwrap()
        .iter()
        .filter(|finding| finding.rule == Rule::HandRolledMatch)
        .map(ToString::to_string)
        .collect();
    assert_eq!(findings, Vec::<String>::new());
}

/// With `ban-boolean-state-pairs = false`, the two-`is_`-bool struct its rule reports at
/// the `struct` keyword stays silent.
#[test]
fn boolean_state_pairs_off_skips_the_struct() {
    let config = "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = true\nban-enum-peel = true\nban-hand-rolled-match = true\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\n";
    let files = [
        ("samlinter.toml", Content::Text(config)),
        ("p/Cargo.toml", Content::Text("")),
        (
            "p/src/lib.rs",
            Content::Text("struct Connection {\n    is_open: bool,\n    is_tls: bool,\n}\n"),
        ),
    ];
    let workspace = load(&files, &["p/Cargo.toml"]).unwrap();
    let findings: Vec<String> = check::run(&workspace)
        .unwrap()
        .iter()
        .filter(|finding| finding.rule == Rule::BooleanStatePairs)
        .map(ToString::to_string)
        .collect();
    assert_eq!(findings, Vec::<String>::new());
}

/// With the rule off (`ban-nextest-slow-timeout = false`), the loader skips the lookup
/// entirely: a `.config/nextest.toml` carrying `slow-timeout` loads clean.
#[test]
fn nextest_slow_timeout_off_skips_the_lookup() {
    let workspace = load(
        &[
            ("p/Cargo.toml", Content::Text("")),
            (
                "samlinter.toml",
                Content::Text(
                    "forbidden-words = []\nforbidden-words-insensitive = []\nbanned-files = []\nban-nextest-slow-timeout = false\nban-enum-peel = false\nban-hand-rolled-match = false\nban-boolean-state-pairs = false\nban-all-variants-array = false\nsubscriber-crates = []\n",
                ),
            ),
            (
                ".config/nextest.toml",
                Content::Text("[profile.default]\nslow-timeout = \"60s\"\n"),
            ),
        ],
        &["p/Cargo.toml"],
    )
    .unwrap();
    assert_eq!(workspace.nextest_slow_timeout, None);
}

#[test]
fn an_unparsable_nextest_config_is_an_error() {
    let error = load(
        &[
            ("p/Cargo.toml", Content::Text("")),
            (".config/nextest.toml", Content::Text("slow-timeout = [\n")),
        ],
        &["p/Cargo.toml"],
    )
    .map(|_| ())
    .unwrap_err();
    assert_eq!(error.to_string(), "cannot parse .config/nextest.toml");
}

/// - The README a binary needs sits beside its manifest, and the finding names that path.
/// - Outside the root, the path shows absolute, like every path there.
#[rstest]
#[case::package_outside_the_root(
    &[
        ("/elsewhere/Cargo.toml", Content::Text("")),
        ("/elsewhere/src/main.rs", Content::Text("fn main() {}\n")),
    ],
    "/elsewhere/Cargo.toml",
    "/elsewhere/Cargo.toml: binary_readme: binary package has no README at /elsewhere/README.md"
)]
fn missing_binary_readme_is_named_where_it_belongs(
    #[case] files: &[(&str, Content)],
    #[case] manifest: &str,
    #[case] expected: &str,
) {
    let workspace = load(files, &[manifest]).unwrap();
    let findings: Vec<String> = check::run(&workspace)
        .unwrap()
        .iter()
        .filter(|finding| finding.rule == Rule::BinaryReadme)
        .map(ToString::to_string)
        .collect();
    assert_eq!(findings, [expected]);
}

/// `a/src/x.rs` is owned by `a` and reached from `b` too; it parses with its owner's edition.
#[rstest]
#[case::owner_on_2024(
    Edition::Edition2024,
    Edition::Edition2021,
    &["a/src/x.rs:2:9: syntax_error: expected pattern"]
)]
#[case::owner_on_2021(Edition::Edition2021, Edition::Edition2024, &[])]
fn shared_file_parses_with_its_owners_edition(
    #[case] owner: Edition,
    #[case] other: Edition,
    #[case] expected: &[&str],
) {
    let files = [
        ("a/Cargo.toml", Content::Text("")),
        ("a/src/lib.rs", Content::Text("mod x;\n")),
        (
            "a/src/x.rs",
            Content::Text("fn f() {\n    let gen = 1;\n}\n"),
        ),
        ("b/Cargo.toml", Content::Text("")),
        (
            "b/src/lib.rs",
            Content::Text("#[path = \"../../a/src/x.rs\"]\nmod x;\n"),
        ),
    ];
    let workspace = load_from(
        Path::new(ROOT),
        &files,
        &[("a/Cargo.toml", owner), ("b/Cargo.toml", other)],
    )
    .unwrap();
    let findings: Vec<String> = check::run(&workspace)
        .unwrap()
        .iter()
        .filter(|finding| finding.path == Path::new("a/src/x.rs"))
        .map(ToString::to_string)
        .collect();
    assert_eq!(findings, expected);
}

/// A `mod` with neither `;` nor `{ }` names no file to find; the source check reports it.
#[test]
fn module_missing_its_semicolon_is_a_syntax_error() {
    let workspace = load_p(&[("p/src/lib.rs", Content::Text("mod gone\n"))]).unwrap();
    let findings: Vec<String> = check::run(&workspace)
        .unwrap()
        .iter()
        .filter(|finding| finding.path == Path::new("p/src/lib.rs"))
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        findings,
        ["p/src/lib.rs:1:9: syntax_error: expected `;` or `{`"]
    );
}

#[test]
fn config_is_read_from_the_root() {
    let workspace = load_p(&[("p/src/lib.rs", Content::Text(""))]).unwrap();
    assert_eq!(
        (workspace.config.shown, workspace.config.text.as_str()),
        (PathBuf::from("samlinter.toml"), CONFIG)
    );
}

#[rstest]
#[case::absent(
    None,
    "cannot read samlinter.toml; every workspace needs one, see the README: entity not found"
)]
#[case::unreadable(
    Some(Content::Directory),
    "cannot read samlinter.toml; every workspace needs one, see the README: is a directory"
)]
fn config_errors_name_the_file(#[case] config: Option<Content>, #[case] expected: &str) {
    let memory = Memory::new(
        [
            ("Cargo.toml", Some(Content::Text("[workspace]\n"))),
            ("samlinter.toml", config),
        ]
        .into_iter()
        .filter_map(|(path, content)| Some((Path::new(ROOT).join(path), content?))),
    );
    let error = assemble(&memory, Path::new(ROOT), Vec::new())
        .err()
        .unwrap();
    assert_eq!(format!("{error:#}"), expected);
}

#[rstest]
#[case::normal(DependencyKind::Normal, Some(Section::Normal))]
#[case::development(DependencyKind::Development, Some(Section::Development))]
#[case::build(DependencyKind::Build, Some(Section::Build))]
#[case::newer_than_samlinter(DependencyKind::Unknown, None)]
fn dependency_kinds_name_their_section(
    #[case] kind: DependencyKind,
    #[case] expected: Option<Section>,
) {
    assert_eq!(section(kind), expected);
}

#[test]
fn unknown_dependency_kind_asks_for_an_upgrade() {
    // `cargo metadata` output as cargo newer than samlinter could write it.
    let dependency: cargo_metadata::Dependency = toml_edit::de::from_str(
        "name = \"x\"\nreq = \"*\"\nkind = \"future\"\noptional = false\nuses_default_features = true\nfeatures = []\n",
    )
    .unwrap();
    let error = dependencies(Path::new("lib/Cargo.toml"), &[dependency])
        .err()
        .unwrap();
    assert_eq!(
        format!("{error:#}"),
        "lib/Cargo.toml: dependency `x` has a kind this samlinter does not know; upgrade samlinter"
    );
}

/// `cargo metadata` output for package `p` at `/ws/p/Cargo.toml` of `edition`, with one target
/// per `(kind, root)`, each root relative to `/ws/p`.
fn cargo_package(edition: &str, targets: &[(&str, &str)]) -> cargo_metadata::Package {
    let tables: Vec<String> = targets
        .iter()
        .map(|(kind, root)| {
            format!("[[targets]]\nname = \"p\"\nkind = [\"{kind}\"]\nsrc_path = \"/ws/p/{root}\"\n")
        })
        .collect();
    toml_edit::de::from_str(&format!(
        "name = \"p\"\nversion = \"0.1.0\"\nid = \"p 0.1.0\"\nmanifest_path = \"/ws/p/Cargo.toml\"\nedition = \"{edition}\"\ndependencies = []\nfeatures = {{}}\n{}",
        tables.concat()
    ))
    .unwrap()
}

#[rstest]
#[case::lib_only(
    "2024",
    &[("lib", "src/lib.rs")],
    PackageKind::Library,
    Edition::Edition2024,
    &["/ws/p/src/lib.rs"]
)]
#[case::bin_only(
    "2021",
    &[("bin", "src/main.rs")],
    PackageKind::Binary,
    Edition::Edition2021,
    &["/ws/p/src/main.rs"]
)]
#[case::lib_and_bin(
    "2018",
    &[("lib", "src/lib.rs"), ("bin", "src/main.rs")],
    PackageKind::Binary,
    Edition::Edition2018,
    &["/ws/p/src/lib.rs", "/ws/p/src/main.rs"]
)]
#[case::example_only(
    "2015",
    &[("example", "examples/demo.rs")],
    PackageKind::Library,
    Edition::Edition2015,
    &["/ws/p/examples/demo.rs"]
)]
#[case::build_script_only(
    "2024",
    &[("custom-build", "build.rs")],
    PackageKind::Library,
    Edition::Edition2024,
    &["/ws/p/build.rs"]
)]
#[case::lib_and_example(
    "2024",
    &[("lib", "src/lib.rs"), ("example", "examples/demo.rs")],
    PackageKind::Library,
    Edition::Edition2024,
    &["/ws/p/src/lib.rs", "/ws/p/examples/demo.rs"]
)]
fn package_metadata_reads_kind_edition_and_target_roots(
    #[case] edition: &str,
    #[case] targets: &[(&str, &str)],
    #[case] kind: PackageKind,
    #[case] expected_edition: Edition,
    #[case] roots: &[&str],
) {
    let metadata = package_metadata(Path::new(ROOT), &cargo_package(edition, targets)).unwrap();
    let expected_roots: Vec<PathBuf> = roots.iter().map(PathBuf::from).collect();
    assert_eq!(metadata.manifest_path, PathBuf::from("/ws/p/Cargo.toml"));
    assert_eq!(metadata.kind, kind);
    assert_eq!(metadata.edition, expected_edition);
    let read_roots: Vec<PathBuf> = metadata
        .targets
        .into_iter()
        .map(|target| target.root)
        .collect();
    assert_eq!(read_roots, expected_roots);
}

#[rstest]
#[case::lib(&[TargetKind::Lib], Reach::Library)]
#[case::rlib(&[TargetKind::RLib], Reach::Library)]
#[case::dylib(&[TargetKind::DyLib], Reach::Library)]
#[case::cdylib(&[TargetKind::CDyLib], Reach::Library)]
#[case::staticlib(&[TargetKind::StaticLib], Reach::Library)]
#[case::proc_macro(&[TargetKind::ProcMacro], Reach::Library)]
#[case::lib_and_cdylib(&[TargetKind::Lib, TargetKind::CDyLib], Reach::Library)]
#[case::unknown(&[TargetKind::Unknown("new".to_owned())], Reach::Library)]
#[case::bin(&[TargetKind::Bin], Reach::NotLibrary)]
#[case::example(&[TargetKind::Example], Reach::NotLibrary)]
#[case::test_target(&[TargetKind::Test], Reach::NotLibrary)]
#[case::bench(&[TargetKind::Bench], Reach::NotLibrary)]
#[case::build_script(&[TargetKind::CustomBuild], Reach::NotLibrary)]
fn only_library_targets_hold_library_code(#[case] kinds: &[TargetKind], #[case] expected: Reach) {
    assert_eq!(target_reach(kinds), expected);
}

/// A test target's root file is test code whole-file; any other target's is linted.
#[rstest]
#[case::test_target(&[TargetKind::Test], TestCode::Test)]
#[case::lib_and_test(&[TargetKind::Lib, TargetKind::Test], TestCode::Test)]
#[case::lib(&[TargetKind::Lib], TestCode::NotTest)]
#[case::rlib(&[TargetKind::RLib], TestCode::NotTest)]
#[case::dylib(&[TargetKind::DyLib], TestCode::NotTest)]
#[case::cdylib(&[TargetKind::CDyLib], TestCode::NotTest)]
#[case::staticlib(&[TargetKind::StaticLib], TestCode::NotTest)]
#[case::proc_macro(&[TargetKind::ProcMacro], TestCode::NotTest)]
#[case::bin(&[TargetKind::Bin], TestCode::NotTest)]
#[case::example(&[TargetKind::Example], TestCode::NotTest)]
#[case::bench(&[TargetKind::Bench], TestCode::NotTest)]
#[case::build_script(&[TargetKind::CustomBuild], TestCode::NotTest)]
#[case::unknown(&[TargetKind::Unknown("new".to_owned())], TestCode::NotTest)]
fn only_test_targets_are_test_code(#[case] kinds: &[TargetKind], #[case] expected: TestCode) {
    assert_eq!(target_test(kinds), expected);
}

/// Every source of each member as `<shown> <reach>`, by whether its package's library code holds
/// it.
fn reaches(workspace: &Workspace) -> Vec<String> {
    workspace
        .members
        .iter()
        .flat_map(|package| {
            package.sources.iter().map(|source| {
                let reach = if package.library_code.contains(&source.file.path) {
                    Reach::Library
                } else {
                    Reach::NotLibrary
                };
                format!("{} {reach:?}", source.file.shown.display())
            })
        })
        .collect()
}

/// Every source of each member as `<shown> <kind>`, by the routes that reach it.
fn shapes(workspace: &Workspace) -> Vec<String> {
    workspace
        .members
        .iter()
        .flat_map(|package| {
            package
                .sources
                .iter()
                .map(|source| format!("{} {:?}", source.file.shown.display(), source.kind))
        })
        .collect()
}

#[rstest]
#[case::tests_module(
    &[
        ("p/src/lib.rs", "mod a;\n\n#[cfg(test)]\nmod tests;\n"),
        ("p/src/a.rs", ""),
        ("p/src/tests.rs", "mod helper;\n"),
        ("p/src/tests/helper.rs", ""),
    ],
    &[
        "p/src/a.rs Library",
        "p/src/lib.rs Library",
        "p/src/tests/helper.rs NotLibrary",
        "p/src/tests.rs NotLibrary",
    ]
)]
#[case::test_only_inline_module(
    &[("p/src/lib.rs", "#[cfg(all(test, unix))]\nmod inline {\n    mod deep;\n}\n"), ("p/src/inline/deep.rs", "")],
    &["p/src/inline/deep.rs NotLibrary", "p/src/lib.rs Library"]
)]
#[case::inner_test_gate_of_an_inline_module(
    &[("p/src/lib.rs", "mod inline {\n    #![cfg(test)]\n\n    mod deep;\n}\n"), ("p/src/inline/deep.rs", "")],
    &["p/src/inline/deep.rs NotLibrary", "p/src/lib.rs Library"]
)]
#[case::test_only_file(
    &[("p/src/lib.rs", "#![cfg(test)]\n\nmod a;\n"), ("p/src/a.rs", "")],
    &["p/src/a.rs NotLibrary", "p/src/lib.rs Library"]
)]
#[case::any_gate_is_library_code(
    &[("p/src/lib.rs", "#[cfg(any(test, unix))]\nmod a;\n"), ("p/src/a.rs", "")],
    &["p/src/a.rs Library", "p/src/lib.rs Library"]
)]
#[case::route_reached_later_as_library_code(
    &[
        ("p/src/lib.rs", "#[cfg(test)]\nmod t;\n#[path = \"shared.rs\"]\nmod shared;\n"),
        ("p/src/t.rs", "#[path = \"shared.rs\"]\nmod shared;\n"),
        ("p/src/shared.rs", "mod child;\n"),
        ("p/src/child.rs", ""),
    ],
    &[
        "p/src/child.rs Library",
        "p/src/lib.rs Library",
        "p/src/shared.rs Library",
        "p/src/t.rs NotLibrary",
    ]
)]
#[case::test_only_cfg_attr_path(
    &[
        ("p/src/lib.rs", "#[cfg_attr(test, path = \"mock.rs\")]\nmod imp;\n"),
        ("p/src/imp.rs", ""),
        ("p/src/mock.rs", "mod inner;\n"),
        ("p/src/inner.rs", ""),
    ],
    &[
        "p/src/imp.rs Library",
        "p/src/inner.rs NotLibrary",
        "p/src/lib.rs Library",
        "p/src/mock.rs NotLibrary",
    ]
)]
#[case::other_cfg_attr_path(
    &[
        ("p/src/lib.rs", "#[cfg_attr(unix, path = \"unix.rs\")]\nmod imp;\n"),
        ("p/src/imp.rs", ""),
        ("p/src/unix.rs", ""),
    ],
    &["p/src/imp.rs Library", "p/src/lib.rs Library", "p/src/unix.rs Library"]
)]
#[case::nested_test_only_cfg_attr_path(
    &[
        (
            "p/src/lib.rs",
            "#[cfg_attr(unix, cfg_attr(all(test, unix), path = \"mock.rs\"))]\nmod imp;\n",
        ),
        ("p/src/imp.rs", ""),
        ("p/src/mock.rs", ""),
    ],
    &["p/src/imp.rs Library", "p/src/lib.rs Library", "p/src/mock.rs NotLibrary"]
)]
#[case::test_only_cfg_attr_directory(
    &[
        (
            "p/src/lib.rs",
            "#[cfg_attr(test, path = \"fake\")]\nmod inline {\n    mod deep;\n}\n",
        ),
        ("p/src/inline/deep.rs", ""),
        ("p/src/fake/deep.rs", ""),
    ],
    &["p/src/fake/deep.rs NotLibrary", "p/src/inline/deep.rs Library", "p/src/lib.rs Library"]
)]
#[case::file_two_routes_reach(
    &[
        ("p/src/lib.rs", "mod a;\n#[cfg(test)]\n#[path = \"a.rs\"]\nmod b;\n"),
        ("p/src/a.rs", ""),
    ],
    &["p/src/a.rs Library", "p/src/lib.rs Library"]
)]
fn test_only_declarations_lead_out_of_library_code(
    #[case] files: &[(&str, &'static str)],
    #[case] expected: &[&str],
) {
    let files: Vec<(&str, Content)> = files
        .iter()
        .map(|(path, text)| (*path, Content::Text(text)))
        .collect();
    assert_eq!(reaches(&load_p(&files).unwrap()), expected);
}

/// Every source of each member as `<shown> <test>`, by the routes that reach it.
fn testness(workspace: &Workspace) -> Vec<String> {
    workspace
        .members
        .iter()
        .flat_map(|package| {
            package
                .sources
                .iter()
                .map(|source| format!("{} {:?}", source.file.shown.display(), source.test))
        })
        .collect()
}

/// - A file reached through a test-gated module declaration is test code whole-file, its own
///   submodules included; a test target's root file is too.
/// - The inline form stays linted code: the file itself is not test-reached.
/// - One route that lints the file keeps it linted, the files below it included, since that
///   route's build compiles the file whole; a `cfg_attr(test, path)` route marks the file
///   test all the same.
#[rstest]
#[case::test_module_in_its_own_file(
    &[
        ("p/src/lib.rs", "mod a;\n\n#[cfg(test)]\nmod tests;\n"),
        ("p/src/a.rs", ""),
        ("p/src/tests/mod.rs", "mod helper;\n"),
        ("p/src/tests/helper.rs", ""),
    ],
    &[
        "p/src/a.rs NotTest",
        "p/src/lib.rs NotTest",
        "p/src/tests/helper.rs Test",
        "p/src/tests/mod.rs Test",
    ]
)]
#[case::inline_test_module_stays_linted(
    &[("p/src/lib.rs", "#[cfg(test)]\nmod tests {\n    fn a() {}\n}\n")],
    &["p/src/lib.rs NotTest"]
)]
#[case::integration_test_target(
    &[("p/src/lib.rs", ""), ("p/tests/it.rs", "")],
    &["p/src/lib.rs NotTest", "p/tests/it.rs Test"]
)]
#[case::test_only_cfg_attr_path(
    &[
        ("p/src/lib.rs", "#[cfg_attr(test, path = \"mock.rs\")]\nmod imp;\n"),
        ("p/src/imp.rs", ""),
        ("p/src/mock.rs", ""),
    ],
    &["p/src/imp.rs NotTest", "p/src/lib.rs NotTest", "p/src/mock.rs Test"]
)]
#[case::one_linting_route_keeps_the_file_linted(
    &[
        ("p/src/lib.rs", "#[cfg(test)]\nmod t;\n#[path = \"shared.rs\"]\nmod shared;\n"),
        ("p/src/t.rs", "#[path = \"shared.rs\"]\nmod shared;\n"),
        ("p/src/shared.rs", "mod child;\n"),
        ("p/src/child.rs", ""),
    ],
    &[
        "p/src/child.rs NotTest",
        "p/src/lib.rs NotTest",
        "p/src/shared.rs NotTest",
        "p/src/t.rs Test",
    ]
)]
#[case::the_linting_route_reaches_first(
    &[
        ("p/src/lib.rs", "#[path = \"shared.rs\"]\nmod shared;\n#[cfg(test)]\nmod t;\n"),
        ("p/src/t.rs", "#[path = \"shared.rs\"]\nmod shared;\n"),
        ("p/src/shared.rs", "mod child;\n"),
        ("p/src/child.rs", ""),
    ],
    &[
        "p/src/child.rs NotTest",
        "p/src/lib.rs NotTest",
        "p/src/shared.rs NotTest",
        "p/src/t.rs Test",
    ]
)]
fn test_routes_mark_test_code_whole_file(
    #[case] files: &[(&str, &'static str)],
    #[case] expected: &[&str],
) {
    let files: Vec<(&str, Content)> = files
        .iter()
        .map(|(path, text)| (*path, Content::Text(text)))
        .collect();
    assert_eq!(testness(&load_p(&files).unwrap()), expected);
}

/// A file another package owns stays the reaching library's code.
#[test]
fn library_code_spans_packages() {
    let workspace = load(
        &[
            ("a/Cargo.toml", Content::Text("")),
            (
                "a/src/lib.rs",
                Content::Text("#[path = \"../../b/src/helper.rs\"]\nmod helper;\n"),
            ),
            ("b/Cargo.toml", Content::Text("")),
            ("b/src/lib.rs", Content::Text("#[cfg(test)]\nmod helper;\n")),
            ("b/src/helper.rs", Content::Text("")),
        ],
        &["a/Cargo.toml", "b/Cargo.toml"],
    )
    .unwrap();
    let code: Vec<(String, Vec<PathBuf>)> = workspace
        .members
        .iter()
        .map(|package| {
            (
                package.manifest.shown.display().to_string(),
                package.library_code.iter().cloned().collect(),
            )
        })
        .collect();
    assert_eq!(
        (reaches(&workspace), code),
        (
            vec![
                "a/src/lib.rs Library".to_owned(),
                "b/src/helper.rs NotLibrary".to_owned(),
                "b/src/lib.rs Library".to_owned(),
            ],
            vec![
                (
                    "a/Cargo.toml".to_owned(),
                    vec![
                        PathBuf::from("/ws/a/src/lib.rs"),
                        PathBuf::from("/ws/b/src/helper.rs")
                    ],
                ),
                (
                    "b/Cargo.toml".to_owned(),
                    vec![PathBuf::from("/ws/b/src/lib.rs")]
                ),
            ]
        )
    );
}

#[test]
fn build_script_modules_are_not_library_code() {
    let workspace = load(
        &[
            ("p/Cargo.toml", Content::Text("")),
            ("p/src/lib.rs", Content::Text("")),
            ("p/build.rs", Content::Text("mod helper;\n")),
            ("p/helper.rs", Content::Text("")),
        ],
        &["p/Cargo.toml"],
    )
    .unwrap();
    assert_eq!(
        reaches(&workspace),
        [
            "p/build.rs NotLibrary",
            "p/helper.rs NotLibrary",
            "p/src/lib.rs Library"
        ]
    );
}

/// - A file two routes reach keeps the kind any route gives it: a `NonModRs` route makes it
///   `NonModRs`, so the file is linted as the `something.rs` shape that declares submodules.
/// - A file only a `#[path]` route reaches keeps `ModRs`: the walk follows it like a
///   `mod.rs` file, and `path_attr` already reports the attribute.
#[rstest]
#[case::routes_of_both_kinds_make_the_file_non_mod_rs(
    &[
        ("p/src/lib.rs", "mod a;\n#[path = \"a.rs\"]\nmod again;\n"),
        ("p/src/a.rs", ""),
    ],
    &["p/src/a.rs NonModRs", "p/src/lib.rs ModRs"]
)]
#[case::a_path_route_alone_stays_mod_rs(
    &[
        ("p/src/lib.rs", "#[path = \"a.rs\"]\nmod a;\n"),
        ("p/src/a.rs", ""),
    ],
    &["p/src/a.rs ModRs", "p/src/lib.rs ModRs"]
)]
#[case::bin_and_build_target_roots(
    &[
        ("p/src/main.rs", "mod helper;\n"),
        ("p/src/helper.rs", ""),
        ("p/build.rs", "mod setup;\n"),
        ("p/setup.rs", ""),
    ],
    &[
        "p/build.rs ModRs",
        // - The roots beside their manifest sit `ModRs`, their plain children `NonModRs`.
        "p/setup.rs NonModRs",
        "p/src/helper.rs NonModRs",
        "p/src/main.rs ModRs",
    ]
)]
fn a_file_keeps_the_kind_of_the_routes_reaching_it(
    #[case] files: &[(&str, &'static str)],
    #[case] expected: &[&str],
) {
    let files: Vec<(&str, Content)> = files
        .iter()
        .map(|(path, text)| (*path, Content::Text(text)))
        .collect();
    assert_eq!(shapes(&load_p(&files).unwrap()), expected);
}

/// - rustc rejects a module found at both `a.rs` and `a/mod.rs`; resolution today walks and
///   lints both files, each by the kind of its own candidate.
/// - The run exits by its findings alone, pinned by
///   `a_file_and_a_mod_rs_directory_exit_by_their_findings` on the CLI.
#[test]
fn a_file_and_a_mod_rs_directory_resolve_to_both_files() {
    let workspace = load_p(&[
        ("p/src/lib.rs", Content::Text("mod a;\n")),
        ("p/src/a.rs", Content::Text("")),
        ("p/src/a/mod.rs", Content::Text("")),
    ])
    .unwrap();
    assert_eq!(
        shapes(&workspace),
        [
            "p/src/a/mod.rs ModRs",
            "p/src/a.rs NonModRs",
            "p/src/lib.rs ModRs"
        ]
    );
}

#[rstest]
#[case::plain("name = \"serde\"\nkind = \"normal\"\n", ("serde", Section::Normal))]
#[case::renamed(
    "name = \"tracing-subscriber\"\nrename = \"logging\"\nkind = \"normal\"\n",
    ("tracing-subscriber", Section::Normal)
)]
#[case::target_specific(
    "name = \"libc\"\nkind = \"dev\"\ntarget = \"cfg(unix)\"\n",
    ("libc", Section::Development)
)]
#[case::build("name = \"cc\"\nkind = \"build\"\n", ("cc", Section::Build))]
fn dependency_keeps_crate_name_and_section(
    #[case] fields: &str,
    #[case] expected: (&str, Section),
) {
    // `cargo metadata` output for one dependency, with the fields samlinter does not read fixed.
    let metadata: cargo_metadata::Dependency = toml_edit::de::from_str(&format!(
        "{fields}req = \"*\"\noptional = false\nuses_default_features = true\nfeatures = []\n"
    ))
    .unwrap();
    let read = dependency(&metadata).unwrap();
    assert_eq!((read.crate_name.as_str(), read.section), expected);
}

#[rstest]
#[case::edition_2015("2015", Edition::Edition2015)]
#[case::edition_2018("2018", Edition::Edition2018)]
#[case::edition_2021("2021", Edition::Edition2021)]
#[case::edition_2024("2024", Edition::Edition2024)]
fn known_editions_parse(#[case] name: &str, #[case] expected: Edition) {
    assert_eq!(edition(Path::new("Cargo.toml"), name).unwrap(), expected);
}

#[test]
fn unknown_edition_asks_for_an_upgrade() {
    let error = edition(Path::new("lib/Cargo.toml"), "2099").unwrap_err();
    assert_eq!(
        error.to_string(),
        "lib/Cargo.toml: edition 2099 is newer than this samlinter understands; upgrade samlinter"
    );
}
