use crate::finding::{Exemptability, Rule};
use std::fmt;

/// - The bad fix every rule shares: `exclude` silences every rule for the files it covers.
/// - Rendered last.
const EXCLUDE_IS_FOR_GENERATED_CODE: &str = "Do not add the file to `exclude` in samlinter.toml to silence a finding; `exclude` is for generated code.";

/// - The bad fix every exemptable rule shares.
/// - Rendered after the rule's own bad fixes.
const EXEMPTING_NEEDS_APPROVAL: &str =
    "Do not exempt the finding without the project owner's approval.";

/// A rule's own text.
struct Text {
    why: &'static [&'static str],
    fix: &'static [&'static str],
    /// Whether the fix bullets are alternatives, one per case, not steps in order.
    fixes_are_alternatives: bool,
    /// Tempting edits that silence a finding but keep the problem, this rule's own.
    bad_fixes: &'static [&'static str],
}

/// What a reader needs to fix a rule's findings properly.
pub struct Guidance {
    pub why: &'static [&'static str],
    pub fix: &'static [&'static str],
    /// Whether the fix bullets are alternatives, one per case, not steps in order.
    pub fixes_are_alternatives: bool,
    /// Tempting edits that silence a finding but keep the problem, this rule's own.
    pub bad_fixes: &'static [&'static str],
    /// Whether the shared exemption bad fix applies.
    pub exemptability: Exemptability,
}

impl Guidance {
    /// This rule's own bad fixes, then the ones it shares with other rules.
    fn all_bad_fixes(&self) -> impl Iterator<Item = &'static str> {
        let exempting: &[&'static str] = match self.exemptability {
            Exemptability::Never => &[],
            Exemptability::Source(_) | Exemptability::Manifest(_) => &[EXEMPTING_NEEDS_APPROVAL],
        };
        self.bad_fixes
            .iter()
            .chain(exempting)
            .copied()
            .chain([EXCLUDE_IS_FOR_GENERATED_CODE])
    }

    /// Exhaustive on purpose: a new rule does not compile until it explains itself.
    pub const fn of(rule: Rule) -> Self {
        let text = match rule {
            Rule::AllVariantsArray => ALL_VARIANTS_ARRAY,
            Rule::BannedFile => BANNED_FILE,
            Rule::BinaryReadme => BINARY_README,
            Rule::BooleanStatePairs => BOOLEAN_STATE_PAIRS,
            Rule::DiscardedResult => DISCARDED_RESULT,
            Rule::DirectRng => DIRECT_RNG,
            Rule::EmDash => EM_DASH,
            Rule::Emoji => EMOJI,
            Rule::EnumIs => ENUM_IS,
            Rule::EnumPeel => ENUM_PEEL,
            Rule::FeatureFlags => FEATURE_FLAGS,
            Rule::FnSpacing => FN_SPACING,
            Rule::ForbiddenPattern => FORBIDDEN_PATTERN,
            Rule::ForbiddenWord => FORBIDDEN_WORD,
            Rule::HandRolledMatch => HAND_ROLLED_MATCH,
            Rule::ItemOrder => ITEM_ORDER,
            Rule::ItemSpacing => ITEM_SPACING,
            Rule::JsonMacro => JSON_MACRO,
            Rule::LibrarySubscriber => LIBRARY_SUBSCRIBER,
            Rule::MalformedExemption => MALFORMED_EXEMPTION,
            Rule::MatchesMacro => MATCHES_MACRO,
            Rule::MemberVersion => MEMBER_VERSION,
            Rule::ModuleShape => MODULE_SHAPE,
            Rule::NextestSlowTimeout => NEXTEST_SLOW_TIMEOUT,
            Rule::PanicStrategy => PANIC_STRATEGY,
            Rule::PatchVersion => PATCH_VERSION,
            Rule::PathAttr => PATH_ATTR,
            Rule::RegexUse => REGEX_USE,
            Rule::RestPattern => REST_PATTERN,
            Rule::RestrictedVisibility => RESTRICTED_VISIBILITY,
            Rule::SystemTimeNow => SYSTEM_TIME_NOW,
            Rule::SyntaxError => SYNTAX_ERROR,
            Rule::UnfulfilledExemption => UNFULFILLED_EXEMPTION,
            Rule::WorkspaceDependencyForm => WORKSPACE_DEPENDENCY_FORM,
        };
        Self {
            why: text.why,
            fix: text.fix,
            fixes_are_alternatives: text.fixes_are_alternatives,
            bad_fixes: text.bad_fixes,
            exemptability: rule.exemptability(),
        }
    }
}

impl fmt::Display for Guidance {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let bad_fixes: Vec<&str> = self.all_bad_fixes().collect();
        let fix_label = if self.fixes_are_alternatives {
            "fix (choose one by the case)"
        } else {
            "fix"
        };
        [
            ("why", self.why),
            (fix_label, self.fix),
            ("bad fixes", bad_fixes.as_slice()),
        ]
        .iter()
        .try_for_each(|(label, points)| {
            writeln!(formatter, "  {label}:")?;
            points
                .iter()
                .try_for_each(|point| writeln!(formatter, "    - {point}"))
        })
    }
}

const BOOLEAN_STATE_PAIRS: Text = Text {
    why: &[
        "Two or more `is_*`/`has_*` bool fields encode one state as independent bits: the type permits every combination, whether or not a legal state uses it, and every reader re-derives which combinations those are.",
    ],
    fix: &[
        "Model the state as one enum with a variant per legal state, and match on it exhaustively at one site, so an impossible combination cannot be constructed.",
        "Only for a struct the project cannot reshape, exempt the site with the project owner's approval: `#[cfg_attr(samlinter, expect(boolean_state_pairs, reason = \"<why>\"))]`.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not rename the fields to dodge the `is_*`/`has_*` prefix; the state stays smeared across bits.",
        "Do not rename the file, move the code into a test module, or add a bare allow to silence the finding.",
    ],
};

const BANNED_FILE: Text = Text {
    why: &[
        "A file this name only ever appears by accident or written by a tool, and it changes what the project is: a rust-toolchain file, for example, pins the compiler for every build run at or below the directory it sits in.",
        "The project bans the name in `banned-files` in samlinter.toml, so no working copy can carry it.",
    ],
    fix: &[
        "Delete the file. If the project needs what it did, record that where the project keeps its decisions, not in a file inside the workspace.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not rename the file or move it to a directory without a package manifest to keep it.",
    ],
};

const NEXTEST_SLOW_TIMEOUT: Text = Text {
    why: &[
        "A test that outlives nextest's default timeout is a finding to investigate: a sleep, a missing mock, a real network wait, not a wait to extend.",
        "Raising the timeout is the fix agents reach for by default: the test stays slow, every run pays for it, and the underlying issue stays.",
    ],
    fix: &[
        "Delete every `slow-timeout` from .config/nextest.toml. Then investigate why the test is slow and fix or split it; if nextest's default is genuinely wrong for the suite, surface that as a design question to the project owner, not a config change.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not shorten `period` or set `terminate-after` to soften the finding.",
        "Do not pass the timeout on the nextest command line, in CI or a script, instead.",
        "Do not move the file out of `.config/` or rename it to keep it.",
    ],
};

const BINARY_README: Text = Text {
    why: &[
        "Someone who finds a binary needs to know what it is for and how to run it without reading its source.",
    ],
    fix: &[
        "Add the README.md the finding names, in the package directory, stating what the binary does and how it relates to the rest of the system, the exact run command, the configuration or environment it requires, and the output to expect.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not add an empty or placeholder README just to pass.",
        "Do not write a tutorial or an architecture essay; keep it to those four facts.",
    ],
};

const DISCARDED_RESULT: Text = Text {
    why: &[
        "A bare `let _ =` throws the result away: a call that can fail hides its error, and a reader cannot tell a deliberate discard from an accidental one.",
        "In code the lint reaches, the stated reason is the whole mechanism: writing why the discard is safe forces the decision and leaves the evidence for the reviewer. Test code is silent: a file only test-gated module declarations reach, code under a cfg that requires `test`, and test functions hold no product behavior to lose.",
    ],
    fix: &[
        "Handle the result: propagate it (`?`), match on it, or log what happened.",
        "When discarding is genuinely safe, add a comment on the same line or the line directly above stating why it is safely discarded.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not switch the call to `.ok()`, `.unwrap_or_default()` or an `ignore()` method; the result is still discarded, just out of this rule's sight.",
    ],
};

const DIRECT_RNG: Text = Text {
    why: &[
        "Directly constructed randomness is unauditable: a failure or an attack cannot be replayed, and a test cannot pin what the code draws.",
        "The project routes randomness through `randomness::make_true_rng()` and `make_pseudo_rng()` and seeds tests through the test-utils harness, so every draw traces to a generator someone chose.",
    ],
    fix: &[
        "Get RNGs from randomness::make_true_rng() / make_pseudo_rng(); seed tests via the test-utils harness.",
        "A sanctioned construction, such as the `randomness` crate's own, carries one exemption with the project owner's approval: `#[cfg_attr(samlinter, expect(direct_rng, reason = \"<the sanctioned construction>\"))]`.",
        "Matched by name with no type information: the rule is a tripwire for constructors and free functions, not a proof. A trait-method call such as `rng.gen()` is not flagged.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not seed a directly constructed generator with a constant to make it reproducible; reproducibility comes from the injected generator.",
        "Do not wrap the construction in a helper beside the caller; the call is still flagged.",
    ],
};

const EM_DASH: Text = Text {
    why: &[
        "Comments and documentation should read like an engineer's notes. An em-dash usually joins two thoughts that belong in separate sentences or points.",
    ],
    fix: &[
        "Rewrite the sentence: use a colon when the second part explains the first, otherwise split it into two sentences or two dash-prefixed points.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not swap in a look-alike character such as an en-dash or a horizontal bar; the sentence still needs rewriting.",
        "Do not exempt the comment instead of rewriting it; an exemption is no substitute for fixing prose.",
    ],
};

const EMOJI: Text = Text {
    why: &[
        "Comments and documentation should read like an engineer's notes. Emoji carry no technical information and render differently across terminals and editors.",
    ],
    fix: &[
        "Delete the emoji, or replace it with the word it stands for, such as `done`, `fails` or `warning`.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not substitute a text symbol that plays the same role, such as a check mark or a cross; write the word.",
        "Do not append a VS15 (U+FE0E) to force the text form; the symbol still stands in for a word.",
        "Do not exempt the comment instead of rewriting it; an exemption is no substitute for fixing prose.",
    ],
};

const ALL_VARIANTS_ARRAY: Text = Text {
    why: &[
        "An array that lists every variant of an enum by hand is a second list the compiler cannot tie to the enum: adding a variant compiles silently, and the hand list stays one entry behind the enum.",
        "A hand list is correct when every variant needs its own specification and a new variant must join only by a deliberate decision; the finding asks which case holds.",
    ],
    fix: &[
        "Track the enum: if the code needs every variant, present and future, derive `strum::EnumIter` on the enum and replace the array with `Enum::iter()`; strum yields every variant in declaration order.",
        "Keep the deliberate list: if every variant needs its own specification and new variants must not flow in automatically, exempt the site with the project owner's approval: `#[cfg_attr(samlinter, expect(all_variants_array, reason = \"<why>\"))]`.",
    ],
    fixes_are_alternatives: true,
    bad_fixes: &[
        "Do not hand-roll the iteration another way, such as a match that returns each variant; that is the same second list with more code.",
    ],
};

const ENUM_PEEL: Text = Text {
    why: &[
        "An `if let` or a wildcard-armed `match` peels the cases it names off an enum and leaves the rest to be handled elsewhere: adding a variant compiles silently, and no compiler check forces the peeled site to reconsider it.",
        "Every peel is another control path through the function, so the states the enum type could hold in one place spread across the code.",
    ],
    fix: &[
        "Match on the enum exhaustively at one site, naming every variant, so adding a variant breaks the build there and nowhere else.",
        "If a variant needs no action, give it a named arm that says so, not a wildcard that stands in for it.",
        "Only for genuinely open-ended input, exempt the site with the project owner's approval: `#[cfg_attr(samlinter, expect(enum_peel, reason = \"<why>\"))]`.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not add another `if let` or a boolean flag to cover the remaining variants; that is the same peel one level deeper.",
        "Do not rename the file, move the code into a test module, or add a bare allow to silence the finding.",
    ],
};

const ENUM_IS: Text = Text {
    why: &[
        "strum's `EnumIs` generates `.is_variant()` shortcuts, the same absorption hazard as `matches!`: when a variant is added, every check keeps compiling and silently answers false.",
    ],
    fix: &[
        "Drop EnumIs; use an exhaustive match or a strum derive that forces a decision, such as a match on an `EnumDiscriminants` companion.",
        "Only for open-ended or foreign input, exempt the site with the project owner's approval: `#[cfg_attr(samlinter, expect(enum_is, reason = \"<why>\"))]`.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not replace `.is_variant()` with a `matches!` check or a catch-all arm; they absorb new variants the same way.",
    ],
};

const HAND_ROLLED_MATCH: Text = Text {
    why: &[
        "A chain of if-lets on one identical scrutinee is a match written as control flow: the compiler cannot see the cases are exhaustive, so adding a case to the scrutinee's type compiles silently and the chain keeps answering only for the cases it named.",
    ],
    fix: &[
        "Replace the chain with one match on the scrutinee, naming every case exhaustively.",
        "If the cases do not share one type to match on, name the state they carve out as one enum and match on that.",
        "Only for genuinely open-ended input, exempt the site with the project owner's approval: `#[cfg_attr(samlinter, expect(hand_rolled_match, reason = \"<why>\"))]`.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not lengthen the chain with another if-let; that is the same hand-rolled match one case longer.",
        "Do not rename the file, move the code into a test module, or add a bare allow to silence the finding.",
    ],
};

const FEATURE_FLAGS: Text = Text {
    why: &[
        "Every feature flag doubles the set of build configurations. Most combinations never get built or tested, so bugs hide in them.",
        "An optional dependency is a feature flag too: cargo creates a feature named after it.",
    ],
    fix: &[
        "Delete the `[features]` table and every `optional = true`, and pick one behavior: always compile the code, or move the optional part into its own crate that users depend on explicitly.",
        "Enabling a feature of a dependency, as in `dep = { workspace = true, features = [\"x\"] }`, is fine: it is not a feature flag of this crate.",
        "The sanctioned escape for a feature that only exposes this crate's test helpers to sibling test crates, gated with `#[cfg(any(test, feature = \"<name>\"))]` at every use, is an exemption in Cargo.toml: `[package.metadata.samlinter.expect.feature_flags]` with `features = \"<why>\"`.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not rebuild the switch from custom `cfg` flags, environment variables or build-script logic; that is the same extra dimension under another name.",
    ],
};

const FN_SPACING: Text = Text {
    why: &[
        "A blank line between functions shows each one as a unit at a glance. rustfmt never adds it, so nothing else enforces it.",
    ],
    fix: &[
        "Insert one blank line above this function. Its doc comments and attributes belong to it, so the blank line goes above them.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &["Do not use a comment line as the separator; it has to be a blank line."],
};

const FORBIDDEN_PATTERN: Text = Text {
    why: &[
        "The project lists this regex under `forbidden-patterns` in samlinter.toml because everything it matches must stay out of comments and README files.",
        "Typical entries catch ticket or issue references (`CORE-\\d+`), URLs, or marker shapes that leak from one system into another.",
        "A regex matches wherever it matches; word boundaries are the pattern's own job (`\\b`). The word lists cannot express these shapes: a listed word must stand alone between non-word characters, so an entry like `CORE-` never fires on `CORE-23`, because the digit after the hyphen is a word character.",
    ],
    fix: &[
        "State the reasoning itself: the constraint, decision or invariant the reference stood for.",
        "If the comment only pointed at the ticket or resource, delete it or replace it with the one fact the reader needs.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not alter the text to slip past the regex (`CORE 23`, `C0RE-23`); the reference explains nothing however it is spelled.",
        "Do not exempt the comment instead of rewriting it; an exemption is no substitute for removing the reference.",
        "Do not widen the pattern in samlinter.toml to catch workarounds; a pattern that matches whole sentences buries the findings that matter.",
    ],
};

const FORBIDDEN_WORD: Text = Text {
    why: &[
        "The project lists this word or phrase under `forbidden-words` or `forbidden-words-insensitive` in samlinter.toml because it must not appear in comments or README files.",
        "Typical entries name documents that readers of the code do not have, refer to the tools used to write the code, or are filler phrases. A comment that points at a document nobody else can open explains nothing.",
        "Some entries enforce a language rule of the project, such as spelling that must stay American; those are listed under `forbidden-words-insensitive`.",
        "An entry under `forbidden-words` matches only text of its own case, so a capitalized sentence start escapes a lowercase entry. An entry under `forbidden-words-insensitive` matches any case, a sentence start included.",
        "A possessive of a listed word fires too: the apostrophe only bounds the word, and the possessive of a forbidden spelling is still forbidden.",
    ],
    fix: &[
        "State the reasoning itself: the constraint, decision or invariant the reference stood for.",
        "If the comment only said where to look, delete it or replace it with the one fact the reader needs.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not misspell, abbreviate, hyphenate or paraphrase the word to slip past the whole-word match.",
        "Do not move the reference into a string literal or an identifier.",
        "Do not exempt the comment instead of rewriting it; an exemption is no substitute for fixing a forbidden word in prose.",
    ],
};

const ITEM_ORDER: Text = Text {
    why: &[
        "Every file follows one layout, so a reader finds its submodules, imports, code and tests in the same place everywhere.",
        "`mod tests;` carries one cfg attribute, exactly `#[cfg(test)]`, so test code never compiles into the product and every tests module carries the same gate.",
    ],
    fix: &[
        "Move the item to its slot: `mod` declarations, `use` items, `#[cfg(test)]` `use` items, code, other `#[cfg(test)]` modules, and `#[cfg(test)] mod tests;` as the last item, with one blank line between groups. A test-only module, such as `#[cfg(test)] mod test_support;`, goes at the end, not among the `mod` declarations. `extern crate` counts as a `use` item. A `use` item whose cfg attributes require `test`, such as `#[cfg(all(test, unix))]`, is a `#[cfg(test)]` `use` item.",
        "Gate `mod tests;` with one cfg attribute, exactly `#[cfg(test)]`. Move any further condition, including a second stacked `#[cfg(..)]`, into `tests.rs`, for example as `#![cfg(unix)]` at its top.",
        "A `macro_rules!` macro is visible only to code after it, so a `mod` declaration cannot move above a macro its module uses. Move such macros into their own module and declare it first, as `#[macro_use] mod macros;`.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not move a misplaced `use` into a function body or spell out full paths instead; keep every import in the one block at the top.",
        "Do not wrap items in an inline `mod` block to escape the order.",
    ],
};

const ITEM_SPACING: Text = Text {
    why: &[
        "Imports form one contiguous block, so rustfmt sorts them as one group and a reader sees every dependency in one place.",
        "One blank line marks each boundary: after the `mod` declarations, after the regular `use` items, and after the `#[cfg(test)]` `use` items.",
    ],
    fix: &[
        "Delete blank lines inside a group of `use` items, and put exactly one blank line between groups.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not separate `use` items with comment lines to keep visual groups; keep one block.",
    ],
};

const JSON_MACRO: Text = Text {
    why: &[
        "`json!` builds a `serde_json::Value` with no definition behind it, so the compiler cannot check keys, value types or required fields; a shape that drifts surfaces only when the JSON is read.",
        "A struct with serde derives gives the same JSON a name, one home, and compile-checked fields.",
    ],
    fix: &[
        "Define a typed struct with serde derives (`Serialize`, `Deserialize`) and build or parse that; `json!` only in tests or one justified use.",
        "Tests may keep `json!`: an expectation there is data, and a drift fails the test.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not build the JSON by concatenating strings; that stays untyped and adds injection to it.",
        "Do not assemble a `Value` field by field; it is the same untyped value under another name.",
    ],
};

const LIBRARY_SUBSCRIBER: Text = Text {
    why: &[
        "Only the final program knows where logs go and at what level. A library that installs a subscriber fights the program's own setup, and a process can have only one global subscriber.",
    ],
    fix: &[
        "In the library, only emit log events, for example with `tracing` or `log` macros. Building layers or subscribers for a binary to install is fine.",
        "Install the subscriber (`init`, `try_init`, `set_global_default`) only in each binary's `main`.",
        "Tests may install one: in a test function (an attribute whose path ends in `test`, such as `#[test]` or `#[tokio::test]`), under a cfg that requires `test`, in a file only test-only `mod` declarations or `cfg_attr(test, path = ..)` paths reach, or in a test, bench or example target or the build script.",
        "samlinter has no type information, so in such a library any `.init()` or `.try_init()` method call counts, and any function call whose last path segment is `init`, `try_init` or `set_global_default`, such as the library's own `init()`. If one is not a subscriber install, rename it or exempt the site with the project owner's approval.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not hide the install call in a macro or behind a function pointer to dodge the name match.",
        "Do not move the install into a library helper that the binary calls; that call is in the library and is flagged.",
        "Do not put the dependency behind a feature flag.",
    ],
};

const MALFORMED_EXEMPTION: Text = Text {
    why: &[
        "An exemption must name exactly which rule it lifts and why, so a reviewer can judge it. A malformed exemption exempts nothing.",
        "Every rule with findings in Rust source accepts an exemption on the node that holds the finding: `rest_pattern`, `restricted_visibility`, `item_order`, `item_spacing`, `fn_spacing`, `em_dash`, `emoji`, `forbidden_word`, `forbidden_pattern`, `json_macro`, `library_subscriber`, `path_attr`, `module_shape`, `matches_macro`, `enum_is`, `enum_peel`, `hand_rolled_match`, `boolean_state_pairs`, `all_variants_array`, `system_time_now`, `regex_use` and `direct_rng`. Of the manifest rules, `member_version` (keyed by dependency), `patch_version` (keyed by dependency) and `feature_flags` (keyed by the `[features]` table or an optional dependency's name) do. Syntax errors and the exemption rules never do, so an exemption cannot hide itself.",
        "Comment rule findings in Cargo.toml, samlinter.toml and README files cannot be exempted: no attribute can sit there. Neither can a Rust comment that belongs to no node.",
    ],
    fix: &[
        "Exempt a Rust source rule in Rust only: write `#[cfg_attr(samlinter, expect(<rule>, reason = \"<why>\"))]` on the item, field, match arm, statement or parameter that holds the violation. It covers that node's own text; an item or a field also owns its doc comments and the plain comments directly above it. A plain comment above a `let` statement, a match arm or a parameter is outside the node. A file's `//!` docs, a comment a blank line apart from the next item and comments after the last item belong to no node and cannot be exempted: rewrite them. An exemption is an outer `#[...]` on the node it covers, or an inner `#![...]` at the top of a file or inline module; in a function body it covers nothing and is malformed.",
        "Rust accepts no attribute on an assignment: exempt a destructuring assignment such as `(a, ..) = t;` on a block around it or on the enclosing function.",
        "Exempt `member_version` in the member's Cargo.toml only: write `[package.metadata.samlinter.expect.member_version]` with `<dependency> = \"<why>\"`.",
        "Exempt `feature_flags` in any package manifest, the root package's included (a virtual root has no `[package]` table): write `[package.metadata.samlinter.expect.feature_flags]` with `features = \"<why>\"` for the `[features]` table, or with the optional dependency's name for a dependency with `optional = true`.",
        "Exempt `patch_version` in any package manifest, or in the root's `[workspace.metadata]`: write `[package.metadata.samlinter.expect.patch_version]` with `<dependency> = \"<why the patch stays locked>\"`.",
        "If the rule accepts no exemption, delete the exemption and fix the code.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not add or keep an exemption without the project owner's approval.",
        "Do not write a vague reason such as `needed`, `temporary` or `legacy`; name the concrete case.",
    ],
};

const MATCHES_MACRO: Text = Text {
    why: &[
        "On a compiler-exhaustive enum, `matches!` answers one question and silently absorbs every variant it does not name: adding a variant keeps this code compiling, now wrongly answering false.",
        "An exhaustive `match` forces the build to fail when a variant is added, so every site decides what the variant means.",
    ],
    fix: &[
        "Use an exhaustive match; matches! only on open-ended or foreign input, exempted with a reason.",
        "Only for open-ended input (raw bytes or strings, parsed JSON, `#[non_exhaustive]` foreign types), exempt the site with the project owner's approval: `#[cfg_attr(samlinter, expect(matches_macro, reason = \"<what it absorbs>\"))]`, and cover the absorbed cases with tests.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not swap in an `if let` that skips the other cases or a `_ =>` arm; they absorb new variants the same way.",
        "Do not exempt a closed enum defined in this workspace; write the match.",
    ],
};

const MEMBER_VERSION: Text = Text {
    why: &[
        "Each dependency has one version for the whole workspace, declared in the root manifest, so an upgrade happens in one place and crates never drift onto different versions.",
    ],
    fix: &[
        "Declare the dependency with its version in the root `[workspace.dependencies]`, then write `<name> = { workspace = true }` here, adding `features = [...]` only when this crate needs more than the root enables.",
        "Exception: a dependency that by definition serves only this crate's purpose, such as `rand` inside the one crate that owns all randomness, may keep its version here. Exempt it with the project owner's approval: `[package.metadata.samlinter.expect.member_version]` with `<name> = \"<why it belongs only here>\"`.",
        "The test for the exception is the dependency's purpose, not how many crates use it today.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not exempt a dependency just because only one crate uses it right now.",
        "Do not switch to a git or path source to avoid declaring a version.",
    ],
};

const PANIC_STRATEGY: Text = Text {
    why: &[
        "A panic means an invariant broke. With unwinding, only the panicking thread or task dies while the rest of the process keeps running on state that may be half-updated.",
        "Aborting ends the whole process, so broken state cannot spread.",
    ],
    fix: &[
        "In the root Cargo.toml, set `panic = \"abort\"` in both `[profile.dev]` and `[profile.release]`.",
        "Tests and benchmarks ignore this setting and keep unwinding, so `#[should_panic]` still works.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not set it for release only.",
        "Do not wrap production code in `catch_unwind` to keep running after a panic.",
    ],
};

const PATCH_VERSION: Text = Text {
    why: &[
        "The `patch_version` rule fires on a dependency requirement that names a patch, because the project lists dependency versions with the patch part left off: a `cargo update` then picks up patch fixes of a compatible release without a manifest edit.",
        "A requirement with three numeric parts (`0.28.0`, `=0.0.360`, `>=1.2.3, <2`) names a patch; one or two (`0`, `0.28`) let every compatible patch flow.",
        "Word boundaries and case are cargo's semantics, not the linter's: the rule reads the requirement's first dotted run of digits, an operator or prerelease included.",
    ],
    fix: &[
        "Write the major alone (`1`) or the major and minor (`1.2`); a wildcard patch (`1.2.*`) names no patch either.",
        "When the patch must stay locked (a parser snapshot that only compiles against itself), exempt the dependency with the project owner's approval: `[package.metadata.samlinter.expect.patch_version]` (or the root's `[workspace.metadata.samlinter.expect.patch_version]`) with `<dependency> = \"<why the patch stays locked>\"`.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not move the dependency to git or a path to dodge the version; the requirement then pins nothing and updates nothing.",
        "Do not exempt the dependency without the project owner's approval.",
    ],
};

const PATH_ATTR: Text = Text {
    why: &[
        "`#[path]` overrides Rust's file-name-to-module mapping, so a module can live anywhere and the module tree stops mirroring the file system.",
        "A reader can no longer find a module from its path, or tell from a file's place which module it is.",
    ],
    fix: &[
        "Move the file to where its module path says, `a/b.rs` or `a/b/mod.rs` for the module `a::b`, and delete the attribute.",
        "If the file belongs where it is, restructure the modules so the tree matches the directories.",
        "For helpers shared by integration tests, put them in `tests/common/mod.rs` and write `mod common;` in each test file that uses them.",
        "Every `path` counts, also inside `cfg_attr(..)`, nested or beside other attributes. A valid exception is platform-file selection, such as `#[cfg_attr(unix, path = \"sys_unix.rs\")]`: exempt it with the project owner's approval, `#[cfg_attr(samlinter, expect(path_attr, reason = \"<why>\"))]`, on the item that carries the attribute. An inner `#![path]` is exempted by an expect on the node it sits on: an outer expect on the enclosing inline module, or an inner expect at the top of that module or of the file.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not replace it with `include!`; samlinter does not see included files, and the code still lives apart from its module path.",
        "Do not symlink the file into place; samlinter refuses symlinks, and the link hides where the code lives.",
    ],
};

const REGEX_USE: Text = Text {
    why: &[
        "A regular expression is an open-ended security boundary: alternation, mode flags, repetition and character classes accept input shapes the author did not prove out, and defenses against overpermissive patterns are a treadmill.",
    ],
    fix: &[
        "Replace with explicit length + allowed-character + structural checks; regex only with recorded consent.",
        "Write the shape as a named predicate: an explicit length bound, a named allowed-character set, and structural validation of the parts.",
        "With the project owner's recorded consent, exempt the site: `#[cfg_attr(samlinter, expect(regex_use, reason = \"<who consented, and to what>\"))]`.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not switch to a regex look-alike crate or a hand-rolled scanner that still accepts unbounded input; the boundary is the same.",
        "Do not put the crate behind a feature flag.",
    ],
};

const REST_PATTERN: Text = Text {
    why: &[
        "`..` matches every field the pattern does not name, including fields added later.",
        "When a field is added, this code keeps compiling and silently ignores it, so the compiler can no longer list every place that must decide what the new field means.",
    ],
    fix: &[
        "Name every field: bind the ones you use and write `name: _` for each one you deliberately ignore. In tuple structs and tuples, write one `_` per position.",
        "Adding a field then breaks the build here, which forces a decision at this site.",
        "Only for a type whose fields cannot be named, such as a `#[non_exhaustive]` struct from another crate, keep `..` and exempt the site with the project owner's approval: `#[cfg_attr(samlinter, expect(rest_pattern, reason = \"<type> is #[non_exhaustive]; the .. absorbs <what>\"))]`, and cover the absorbed cases with tests. A destructuring assignment takes no attribute; put the exemption on a block around it.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not replace the pattern with a catch-all `_ =>` arm, a `matches!` check, or an `if let` that skips the other cases; they absorb new fields and variants the same way.",
        "Do not exempt a type defined in this workspace; its fields are known, so name them.",
    ],
};

const RESTRICTED_VISIBILITY: Text = Text {
    why: &[
        "`pub(crate)`, `pub(super)` and `pub(in path)` exist to let code outside an item's own module subtree reach into it.",
        "Needing them means the module tree does not match the dependency graph: visibility is widened by decree instead of by moving code to where it is used.",
        "The tree then stops showing what depends on what, and a later split into crates runs into hidden dependencies.",
    ],
    fix: &[
        "Find every user of the item.",
        "If every user sits inside the parent of the item's module, plain `pub` is the fix: in a private module, `pub` reaches only that parent's subtree, so the tree itself defines the reach.",
        "If a user sits elsewhere, move code so dependencies follow the tree: a module used by exactly one sibling becomes a private submodule of that sibling, and an item used by several modules moves to their nearest common ancestor.",
        "When a parent module should expose a child's item, re-export it explicitly with `pub use` at each level, so every widening is visible in the tree.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not swap in `pub` and then mark modules on the path `pub mod` until it compiles; that flattens the hierarchy until everything reaches everything.",
        "Do not merge modules or pile code into one file to dodge visibility; the module tree should mirror the dependency graph.",
    ],
};

const SYSTEM_TIME_NOW: Text = Text {
    why: &[
        "A direct `now()` makes the code non-deterministic: a test cannot control the clock, so behavior depending on time cannot be tested or replayed.",
        "Time is injected through the project's Time wrapper, so tests control the clock and every read of the real clock sits in one reviewed place.",
    ],
    fix: &[
        "Inject time via the Time wrapper; read the real clock only inside the wrapper.",
        "The Time wrapper's own clock read carries one exemption with the project owner's approval: `#[cfg_attr(samlinter, expect(system_time_now, reason = \"<the sanctioned read>\"))]`.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not pass a captured `now()` value down through parameters instead; the caller still reads the real clock, now hidden.",
        "Do not wrap the call in a helper beside the caller; the read is still flagged.",
    ],
};

const SYNTAX_ERROR: Text = Text {
    why: &[
        "samlinter lints only files that parse completely, because findings on a half-parsed file would be wrong.",
    ],
    fix: &[
        "Fix the syntax error; `cargo check` shows it with more context.",
        "If the compiler accepts the code but samlinter does not, samlinter's parser is older than that syntax: upgrade samlinter.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not delete the file unless nothing uses it.",
        "Do not hide the code inside a macro body, where samlinter cannot see it.",
    ],
};

const UNFULFILLED_EXEMPTION: Text = Text {
    why: &[
        "The exemption covers no finding anymore: the code it excused changed or moved, or an exemption nested inside it, or an earlier one for the same rule on the same node, already covers that finding. Left in place, it would silently excuse a future violation at that spot.",
    ],
    fix: &[
        "Delete the exemption. If the violation moved, samlinter reports the new site on its own; judge that case afresh.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not keep it just in case.",
        "Do not widen it onto an enclosing item so it matches something else.",
    ],
};

const MODULE_SHAPE: Text = Text {
    why: &[
        "The module tree must mirror the file system: a module with submodules is a directory, so a reader finds every module from its path.",
    ],
    fix: &[
        "Move the file into the directory shape: `git mv something.rs something/mod.rs`, keeping the submodules where they are.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not fake the directory with `#[path = \"something/mod.rs\"]`; `path_attr` reports every `path` attribute.",
        "Do not symlink the file into place; samlinter refuses symlinks.",
    ],
};

const WORKSPACE_DEPENDENCY_FORM: Text = Text {
    why: &[
        "Every workspace dependency uses one spelling, an inline table, so manifests stay uniform and the same line extends naturally when a crate needs extra features.",
    ],
    fix: &[
        "Write `<name> = { workspace = true }` under the dependency section, with any `features = [...]` inside the same braces.",
    ],
    fixes_are_alternatives: false,
    bad_fixes: &[
        "Do not replace the workspace reference with a direct version; versions belong in the root manifest.",
    ],
};

#[cfg(test)]
mod tests;
