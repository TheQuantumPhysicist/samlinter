use super::outside_test_code;
use crate::finding::{Hit, Rule};
use crate::workspace::{Enums, TestCode};
use ra_ap_syntax::{AstNode, SyntaxNode, ast};

/// - An array every one of whose elements is a `Color::Red`-style path naming a variant
///   of one indexed enum, with no element left over, is that enum's variant list written
///   a second time by hand: a finding at the array. Order does not matter; the rule
///   compares variant sets.
/// - Only an all-unit-variant enum is flagged: strum's `EnumIter` fills a data variant's
///   fields with `Default::default()`, so for one carrying data the replacement would
///   not reproduce the listed values.
/// - The enum's name is the paths' head segment, like every rule reading the index; a
///   pathless element (`Some(x)`), a bare name, or a deeper head (`c::Color::Red`) names
///   no indexed enum and stays silent, as does one mixed in.
/// - Silent inside test code, like every rule sharing `outside_test_code`. Macro bodies
///   are token trees, so an array inside one is not seen.
pub fn check(root: &SyntaxNode, enums: &Enums, testness: TestCode) -> Vec<Hit> {
    outside_test_code(root, testness, |node| {
        ast::ArrayExpr::cast(node.clone()).and_then(|array| all_variants(&array, enums))
    })
    .into_iter()
    .flatten()
    .collect()
}

/// The hit for one array: every element names a variant of the one indexed enum, the
/// named set is exactly the indexed set, and every variant of that enum is a unit
/// variant. The repeat form `[E::A; 3]` carries its count expression, which is no
/// variant path, so it stays silent.
fn all_variants(array: &ast::ArrayExpr, enums: &Enums) -> Option<Vec<Hit>> {
    let mut head: Option<String> = None;
    let mut named = std::collections::BTreeSet::new();
    for element in array.exprs() {
        let path = ast::PathExpr::cast(element.syntax().clone())?;
        let (element_head, variant) = super::head_and_variant(path.path())?;
        match &head {
            Some(enum_name) if *enum_name == element_head => {}
            Some(_) => return None,
            None => head = Some(element_head),
        }
        named.insert(variant);
    }
    let enum_name = head?;
    let all = enums.variants(&enum_name)?;
    let declared: std::collections::BTreeSet<&str> =
        all.iter().map(|variant| variant.name.as_str()).collect();
    let named: std::collections::BTreeSet<&str> = named.iter().map(String::as_str).collect();
    if declared == named && all.iter().all(|variant| variant.unit) {
        return Some(vec![Hit::new(
            usize::from(array.syntax().text_range().start()),
            Rule::AllVariantsArray,
            format!(
                "an array names every variant of `{enum_name}` by hand: track the enum with `{enum_name}::iter()`, or keep the deliberate list and exempt the site if every variant needs its own specification"
            ),
        )]);
    }
    None
}

#[cfg(test)]
mod tests;
