use super::outside_test_code;
use crate::finding::{Hit, Rule};
use crate::workspace::{Enums, TestCode};
use ra_ap_syntax::{AstNode, SyntaxNode, ast};
use std::collections::{BTreeMap, BTreeSet};

/// The variant count from which a peel is worth reporting: with one or two variants the
/// exhaustive match is no shorter than the peel, and two booleans model the same choice.
const MIN_VARIANTS: usize = 3;

/// - An `if let` whose pattern names an indexed enum of `MIN_VARIANTS` or more variants,
///   with no `else` block, peels the named cases off the enum: a finding at the `if`.
/// - A let-chain parses as one `if` whose condition is a `&&` of `let`s: every link peels
///   at its own `let` token. A `while`'s chain stays silent: the rule names `if let`.
/// - A `match` with a wildcard arm (`_`, no guard) whose other arms name an indexed enum of
///   `MIN_VARIANTS` or more variants and leave at least one unhandled: a finding at the
///   `match`. An or-pattern names every variant it lists. A wildcard folded into an
///   or-pattern (`Color::Red | _`) is no wildcard arm: the match reads exhaustive and
///   stays silent, a conservative false negative.
/// - Patterns and paths that name nothing in the index (`Some(x)`, `c::Color::Red`, a
///   bare `Color`) are never guessed into an enum: silent.
/// - Silent inside test code, like every rule sharing `outside_test_code`. Macro bodies
///   are token trees, so a peel inside one is not seen.
pub fn check(root: &SyntaxNode, enums: &Enums, testness: TestCode) -> Vec<Hit> {
    outside_test_code(root, testness, |node| {
        match (
            ast::IfExpr::cast(node.clone()),
            ast::MatchExpr::cast(node.clone()),
        ) {
            (Some(expr), None) => Some(if_let(&expr, enums)),
            (None, Some(expr)) => match_wildcard(&expr, enums).map(|hit| vec![hit]),
            (None, None) => None,
            // One node is one expression kind: the two casts read the same node and
            // neither `if` nor `match` casts as the other.
            (Some(_), Some(_)) => {
                unreachable!("a node is never both an `if` and a `match` expression")
            }
        }
    })
    .into_iter()
    .flatten()
    .collect()
}

/// The hits for one `if`: no `else` block, and a condition that peels a named enum.
fn if_let(expr: &ast::IfExpr, enums: &Enums) -> Vec<Hit> {
    if expr.else_branch().is_some() {
        return Vec::new();
    }
    condition_peels(expr)
        .into_iter()
        .filter_map(|(pattern, offset)| {
            let name = named_enum(&pattern, enums)?;
            Some(peel(&name, offset))
        })
        .collect()
}

/// The peel sites of one `if` condition, as pattern and offset pairs: a lone `let` is the
/// whole condition, its `if` peels at the `if` token (the branch peeled off); each link
/// of a `&&` of `let`s peels at its own `let` token, the peel its `if` cannot report.
fn condition_peels(expr: &ast::IfExpr) -> Vec<(ast::Pat, usize)> {
    let Some(condition) = expr.condition() else {
        return Vec::new();
    };
    if let Some(let_expr) = ast::LetExpr::cast(condition.syntax().clone()) {
        let token = expr
            .if_token()
            .expect("an `if` expression in a file that parsed clean has an `if` token");
        return let_expr
            .pat()
            .map_or_default(|pattern| vec![(pattern, usize::from(token.text_range().start()))]);
    }
    chain_lets(&condition)
        .into_iter()
        .filter_map(|link| {
            let token = link.let_token()?;
            link.pat()
                .map(|pattern| (pattern, usize::from(token.text_range().start())))
        })
        .collect()
}

/// The `let` leaves of a `&&` chain condition: a `let` is one leaf, a `&&` chains its two
/// sides' leaves. Any other shape holds none, so a `let` under `||` or inside parens is
/// no link, and a `while`'s chain is never walked: the rule names `if let`.
fn chain_lets(condition: &ast::Expr) -> Vec<ast::LetExpr> {
    match ast::LetExpr::cast(condition.syntax().clone()) {
        Some(let_expr) => vec![let_expr],
        None => ast::BinExpr::cast(condition.syntax().clone())
            .filter(|bin| bin.op_kind() == Some(ast::BinaryOp::LogicOp(ast::LogicOp::And)))
            .map_or_default(|bin| {
                let mut links = bin.lhs().map_or_else(Vec::new, |side| chain_lets(&side));
                links.extend(bin.rhs().map_or_else(Vec::new, |side| chain_lets(&side)));
                links
            }),
    }
}

/// The peel hit for one named enum at `offset`, the message shared by every peel site.
fn peel(name: &str, offset: usize) -> Hit {
    Hit::new(
        offset,
        Rule::EnumPeel,
        format!(
            "`if let` peels one case of `{name}` off: match every variant exhaustively instead"
        ),
    )
}

/// How one `match`'s arms scan: either no guardless wildcard arm, or the enum variants
/// the other arms name. Only a wildcard arm can stand in for unhandled variants, so the
/// handled map is carried only on that variant: no exhaustive-but-handled combination.
enum ArmScan {
    Exhaustive,
    Wildcard {
        handled: BTreeMap<String, BTreeSet<String>>,
    },
}

/// The scan of `arms`, folded once: every arm but a guardless wildcard names its
/// enum-variant pairs, a wildcard arm only marks the match. Arm order does not matter:
/// the pairs collect the same whatever side of the wildcard they name.
fn scan_arms(arms: impl Iterator<Item = ast::MatchArm>) -> ArmScan {
    let mut handled: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut wildcard = false;
    for arm in arms {
        match (arm.pat(), arm.guard().is_some()) {
            (Some(ast::Pat::WildcardPat(_)), false) => wildcard = true,
            (Some(pattern), _) => {
                for (head, variant) in pattern_names(&pattern) {
                    handled.entry(head).or_default().insert(variant);
                }
            }
            // An arm without a pattern cannot parse: the file would not be linted.
            (None, _) => {}
        }
    }
    if wildcard {
        ArmScan::Wildcard { handled }
    } else {
        ArmScan::Exhaustive
    }
}

/// The hit for one `match`: a wildcard arm without a guard, while the other arms name an
/// indexed enum and leave at least one variant of it unhandled.
fn match_wildcard(expr: &ast::MatchExpr, enums: &Enums) -> Option<Hit> {
    let handled = match scan_arms(expr.match_arm_list()?.arms()) {
        ArmScan::Exhaustive => return None,
        ArmScan::Wildcard { handled } => handled,
    };
    let (name, _) = handled.iter().find(|(name, variants)| {
        indexed(enums, name).is_some_and(|count| count > variants.len())
    })?;
    let token = expr
        .match_token()
        .expect("a `match` expression in a file that parsed clean has a `match` token");
    Some(Hit::new(
        usize::from(token.text_range().start()),
        Rule::EnumPeel,
        format!(
            "a wildcard arm stands in for unhandled variants of `{name}`: match every variant exhaustively instead"
        ),
    ))
}

/// The name of the indexed enum this pattern names a variant of, when the index holds it
/// with `MIN_VARIANTS` or more. An or-pattern names any of its alternatives.
fn named_enum(pattern: &ast::Pat, enums: &Enums) -> Option<String> {
    pattern_names(pattern)
        .into_iter()
        .find_map(|(head, _)| indexed(enums, &head).map(|_| head))
}

/// Every enum-variant pair the pattern names, in source order: a path pattern `Color::Red`
/// names variant `Red` of the enum its head segment names, an or-pattern names its
/// alternatives in order, and a pattern that names no path (`Some(x)`, a binding, a
/// literal) names nothing.
fn pattern_names(pattern: &ast::Pat) -> Vec<(String, String)> {
    match pattern {
        ast::Pat::ParenPat(paren) => paren.pat().map_or_default(|inner| pattern_names(&inner)),
        ast::Pat::PathPat(path) => head_and_variant(path.path()).into_iter().collect(),
        ast::Pat::RecordPat(record) => head_and_variant(record.path()).into_iter().collect(),
        ast::Pat::TupleStructPat(tuple) => head_and_variant(tuple.path()).into_iter().collect(),
        ast::Pat::OrPat(or) => or
            .pats()
            .flat_map(|alternative| pattern_names(&alternative))
            .collect(),
        ast::Pat::BoxPat(_)
        | ast::Pat::CfgPredPat(_)
        | ast::Pat::ConstBlockPat(_)
        | ast::Pat::DerefPat(_)
        | ast::Pat::IdentPat(_)
        | ast::Pat::LiteralPat(_)
        | ast::Pat::MacroPat(_)
        | ast::Pat::NotNull(_)
        | ast::Pat::RefPat(_)
        | ast::Pat::RestPat(_)
        | ast::Pat::SlicePat(_)
        | ast::Pat::TuplePat(_)
        | ast::Pat::RangePat(_)
        | ast::Pat::WildcardPat(_) => Vec::new(),
    }
}

/// The path's head segment and its last: the enum and the variant a variant pattern names.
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

/// The variant count of the enum `name` holds in the index, when it counts `MIN_VARIANTS`
/// or more variants.
fn indexed(enums: &Enums, name: &str) -> Option<usize> {
    enums.variants(name).filter(|count| *count >= MIN_VARIANTS)
}

#[cfg(test)]
mod tests;
