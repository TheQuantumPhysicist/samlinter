use super::outside_test_code;
use crate::finding::{Hit, Rule};
use crate::workspace::TestCode;
use ra_ap_syntax::{
    AstNode, SyntaxNode,
    ast::{self, HasName},
};

const MESSAGE: &str = "boolean fields split one state across several bits: model the legal states as one enum instead";

/// - A struct item with two or more fields where every field is named `is_*` or `has_*`
///   and typed `bool`: a finding at the `struct` keyword. The type permits every bit
///   combination, whether or not a legal state uses it.
/// - Tuple structs, unit structs, enums and unions name no fields to pair: silent. A field
///   of another type or name means the struct holds more than boolean state: silent. A raw
///   identifier field name (`r#is_open`) is not unraw'd, so it names no flag: silent.
/// - Silent inside test code, like every rule sharing `outside_test_code`. Macro bodies
///   are token trees, so a struct inside one is not seen.
pub fn check(root: &SyntaxNode, testness: TestCode) -> Vec<Hit> {
    outside_test_code(root, testness, |node| {
        let structure = ast::Struct::cast(node.clone())?;
        let flags = bool_flags(&structure)?;
        (flags >= 2).then(|| {
            let token = structure
                .struct_token()
                .expect("a struct item in a file that parsed clean has a `struct` token");
            Hit::new(
                usize::from(token.text_range().start()),
                Rule::BooleanStatePairs,
                MESSAGE,
            )
        })
    })
}

/// How many fields the struct has, when every one of them is an `is_*`/`has_*` bool.
fn bool_flags(structure: &ast::Struct) -> Option<usize> {
    let fields: Vec<ast::RecordField> = match structure.field_list()? {
        ast::FieldList::RecordFieldList(list) => list.fields().collect(),
        ast::FieldList::TupleFieldList(_) => return None,
    };
    (fields.iter().all(is_flag)).then_some(fields.len())
}

/// Whether the field is named `is_*` or `has_*` and typed `bool`.
fn is_flag(field: &ast::RecordField) -> bool {
    let named_flag = field.name().is_some_and(|name| {
        let text = name.text();
        text.starts_with("is_") || text.starts_with("has_")
    });
    let typed_bool = field.ty().is_some_and(|ty| ty.syntax().text() == "bool");
    named_flag && typed_bool
}

#[cfg(test)]
mod tests;
