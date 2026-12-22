mod all_variants_array;
mod banned;
mod boolean_state_pairs;
mod discarded_result;
mod enum_peel;
mod exemption;
mod hand_rolled_match;
mod json_macro;
mod layout;
mod module_shape;
mod path_attr;
mod patterns;
mod subscriber;
mod visibility;

use super::prose::{self, Piece};
use crate::config::Config;
use crate::finding::{BOM, Finding, Hit, Rule, positions};
use crate::syntax::{has_test_attribute, is_test_gated};
use crate::workspace::{Enums, FileKind, TestCode, TextFile};
use ra_ap_syntax::ast::CommentShape;
use ra_ap_syntax::{
    AstNode, AstToken, Edition, NodeOrToken, SyntaxError, SyntaxNode, WalkEvent, ast,
};
pub use subscriber::{Gate, Installs};

pub fn check(
    file: &TextFile,
    edition: Edition,
    config: &Config,
    installs: Installs,
    kind: FileKind,
    testness: TestCode,
    enums: &Enums,
) -> Vec<Finding> {
    let text = rustc_input(&file.text);

    let hits = match parse(&text, edition) {
        // `text` is the source `tree` was parsed from; the rules read `root` once.
        Ok(tree) => {
            let root = tree.syntax();
            let hits = patterns::check(root)
                .chain(banned::check(root))
                .chain(visibility::check(root))
                .chain(path_attr::check(root))
                .chain(module_shape::check(&tree, kind, &file.shown))
                .chain(layout::check(&tree))
                .chain(comment_hits(root, &text, config))
                .chain(subscriber::check(root, installs, testness))
                .chain(json_macro::check(root, testness))
                .chain(discarded_result::check(root, &text, testness))
                .chain(gated(config.ban_enum_peel, || {
                    enum_peel::check(root, enums, testness)
                }))
                .chain(gated(config.ban_hand_rolled_match, || {
                    hand_rolled_match::check(root, testness)
                }))
                .chain(gated(config.ban_boolean_state_pairs, || {
                    boolean_state_pairs::check(root, testness)
                }))
                .chain(gated(config.ban_all_variants_array, || {
                    all_variants_array::check(root, enums, testness)
                }))
                .collect();
            exemption::apply(root, hits)
        }
        Err(errors) => errors
            .iter()
            .map(|error| {
                Hit::new(
                    usize::from(error.range().start()),
                    Rule::SyntaxError,
                    error.to_string(),
                )
            })
            .collect(),
    };

    let offsets: Vec<usize> = hits.iter().map(|hit| hit.offset).collect();
    hits.into_iter()
        .zip(positions(&text, &offsets))
        .map(|(hit, position)| hit.at(&file.shown, position))
        .collect()
}

/// The rule's findings when its `ban-*` switch in samlinter.toml is on, none when off.
fn gated(gate: bool, rule: impl FnOnce() -> Vec<Hit>) -> Vec<Hit> {
    if gate { rule() } else { Vec::new() }
}

/// - The text rustc lexes: a leading byte order mark dropped, CRLF line endings read as LF.
/// - Positions computed on it match rustc's lines and columns.
fn rustc_input(text: &str) -> String {
    text.strip_prefix(BOM).unwrap_or(text).replace("\r\n", "\n")
}

/// - The path's head segment and its last: the enum and the variant a variant path
///   names, in patterns and in expressions alike.
fn head_and_variant(path: Option<ast::Path>) -> Option<(String, String)> {
    let names: Vec<String> = path?
        .segments()
        .filter_map(|segment| segment.name_ref())
        .map(|name| name.text().to_owned())
        .collect();
    let (head, tail) = names.split_first()?;
    let variant = tail.last()?;
    Some((head.to_owned(), variant.to_owned()))
}

/// A file with any syntax error is reported, never linted half-parsed.
fn parse(text: &str, edition: Edition) -> Result<ast::SourceFile, Vec<SyntaxError>> {
    let (tree, errors) = crate::syntax::parse(text, edition);
    if errors.is_empty() {
        Ok(tree)
    } else {
        Err(errors)
    }
}

/// - Plain and doc comment tokens alike, also inside macro bodies, where doc comments stay
///   bare tokens instead of `DOC_COMMENT` nodes.
/// - Em-dashes and emoji are found in each comment, markers included.
/// - Forbidden words are found in each run of line comments read as one text, markers
///   dropped, so a phrase wrapped onto the next comment line still matches.
fn comment_hits(root: &SyntaxNode, text: &str, config: &Config) -> Vec<Hit> {
    let comments = comment_tokens(root);

    let marks = comments.iter().flat_map(|comment| {
        prose::marks(Piece {
            offset: usize::from(comment.syntax().text_range().start()),
            text: comment.text_with_markers(),
        })
    });
    let words = comments
        .chunk_by(|above, below| continues(text, above, below))
        .flat_map(|run| {
            let pieces: Vec<Piece> = run.iter().map(unmarked).collect();
            prose::forbidden(&pieces, &config.forbidden_words, &config.forbidden_patterns)
        });
    marks.chain(words).collect()
}

/// - Every comment token, macro bodies included, where doc comments stay bare tokens.
/// - The one comment scan: the comment rules and `discarded_result` read these tokens.
fn comment_tokens(root: &SyntaxNode) -> Vec<ast::AnyComment> {
    root.descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter_map(ast::AnyComment::cast)
        .collect()
}

/// - Whether `below` continues the run of `above`: both line comments of one kind (plain,
///   outer doc or inner doc), on consecutive lines with nothing between them.
/// - A block comment is a run of its own.
fn continues(text: &str, above: &ast::AnyComment, below: &ast::AnyComment) -> bool {
    let between = text.get(
        usize::from(above.syntax().text_range().end())
            ..usize::from(below.syntax().text_range().start()),
    );
    match above.shape() {
        CommentShape::Line => {
            above.kind() == below.kind() && between.is_some_and(prose::on_next_line)
        }
        CommentShape::Block => false,
    }
}

/// A comment's text without its markers, where it sits in the file.
fn unmarked(comment: &ast::AnyComment) -> Piece<'_> {
    Piece {
        offset: usize::from(comment.syntax().text_range().start()) + comment.prefix().len(),
        text: comment.text(),
    }
}

/// - Where a node's own text starts: its first doc comment, attribute or token, whichever comes
///   first.
/// - Outer doc comments are `DOC_COMMENT` nodes, so they count; plain comments are trivia.
/// - The parser files the plain comments above an item, and a trailing comment ending the
///   line before it, under the item, so they are skipped.
fn start(node: &SyntaxNode) -> usize {
    let first = node
        .children_with_tokens()
        .find(|element| !element.kind().is_trivia());
    let range = first.map_or_else(|| node.text_range(), |element| element.text_range());
    usize::from(range.start())
}

/// Where a node's own text ends: its last non-trivia child's end.
fn end(node: &SyntaxNode) -> usize {
    let last = node
        .children_with_tokens()
        .filter(|element| !element.kind().is_trivia())
        .last();
    let range = last.map_or_else(|| node.text_range(), |element| element.text_range());
    usize::from(range.end())
}

/// - Each node outside test code, folded by `at` into the rule's findings.
/// - A file the walk reached as test code is test code whole-file: nothing in it is visited.
/// - Otherwise test code is a node whose own attributes require `test`, or a test function,
///   or anything inside either. A test subtree is skipped whole, so the walk stays linear.
fn outside_test_code<T>(
    root: &SyntaxNode,
    test: TestCode,
    mut at: impl FnMut(&SyntaxNode) -> Option<T>,
) -> Vec<T> {
    match test {
        TestCode::Test => Vec::new(),
        TestCode::NotTest => {
            let mut walk = root.preorder();
            let mut found = Vec::new();
            while let Some(event) = walk.next() {
                match event {
                    WalkEvent::Enter(node) => {
                        if is_test_gated(&node) || has_test_attribute(&node) {
                            walk.skip_subtree();
                        } else if let Some(item) = at(&node) {
                            found.push(item);
                        }
                    }
                    WalkEvent::Leave(_) => {}
                }
            }
            found
        }
    }
}

/// Runs `rule` on edition-2024 `text`, which must parse.
#[cfg(test)]
fn hits(text: &str, rule: impl FnOnce(&ast::SourceFile) -> Vec<Hit>) -> Vec<Hit> {
    let parse = ast::SourceFile::parse(text, Edition::Edition2024);
    assert!(
        parse.errors().is_empty(),
        "test input must parse: {:?}",
        parse.errors()
    );
    rule(&parse.tree())
}

/// Each hit of `rule` on edition-2024 `text` as `line:column rule`.
#[cfg(test)]
fn render(text: &str, rule: impl FnOnce(&ast::SourceFile) -> Vec<Hit>) -> Vec<String> {
    hits(text, rule)
        .iter()
        .map(|hit| {
            format!(
                "{} {}",
                crate::finding::Position::of(text, hit.offset),
                hit.rule.name()
            )
        })
        .collect()
}

#[cfg(test)]
mod tests;
