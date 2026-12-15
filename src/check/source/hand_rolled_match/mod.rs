use super::{outside_test_code, start};
use crate::finding::{Hit, Rule};
use crate::workspace::TestCode;
use ra_ap_syntax::{AstNode, SyntaxNode, ast};

const MESSAGE: &str = "an if-let chain on one identical scrutinee hand-rolls a match: match on it exhaustively instead";

/// - A chain of two or more if-lets where every scrutinee's source text is identical: a
///   finding at the chain head, the `if` the chain starts at. An `else if let` continues
///   the chain; a chain of one if-let is not one.
/// - A link that is an `else if` of its parent starts no chain of its own, so a chain
///   reports once, at its head. A plain `else if` condition or a final `else` block ends
///   the walk and leaves the chain counted so far; a different scrutinee text cancels it.
/// - Silent inside test code, like every rule sharing `outside_test_code`. Macro bodies
///   are token trees, so a chain inside one is not seen.
pub fn check(root: &SyntaxNode, testness: TestCode) -> Vec<Hit> {
    outside_test_code(root, testness, |node| {
        let expr = ast::IfExpr::cast(node.clone())?;
        let is_head = !node
            .parent()
            .is_some_and(|parent| ast::IfExpr::can_cast(parent.kind()));
        if !is_head {
            return None;
        }
        let head = start(expr.syntax());
        let first = let_scrutinee(&expr)?;
        let mut links = 1;
        let mut link = expr;
        while let Some(branch) = link.else_branch() {
            let next = match branch {
                ast::ElseBranch::Block(_) => break,
                ast::ElseBranch::IfExpr(next) => next,
            };
            let Some(next_scrutinee) = let_scrutinee(&next) else {
                break;
            };
            if next_scrutinee != first {
                return None;
            }
            links += 1;
            link = next;
        }
        (links >= 2).then(|| Hit::new(head, Rule::HandRolledMatch, MESSAGE))
    })
}

/// The scrutinee's source text: for an if-let, the expression the `let` pattern is matched
/// against. A plain `if` condition holds no `let` expression, and a `let` with no
/// expression cannot parse.
fn let_scrutinee(expr: &ast::IfExpr) -> Option<String> {
    let condition = expr.condition()?;
    let let_expr = ast::LetExpr::cast(condition.syntax().clone())?;
    Some(let_expr.expr()?.syntax().text().to_string())
}

#[cfg(test)]
mod tests;
