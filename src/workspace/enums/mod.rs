use std::collections::{BTreeMap, BTreeSet};

/// One indexed variant: its unraw'd name, and whether it carries no data (`Red`, not
/// `Red(u8)` or `Red { r: u8 }`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Variant {
    pub name: String,
    pub unit: bool,
}

/// - Every enum the module walk parsed, by unraw'd name: its variants, each with its
///   name and whether it is a unit variant. Exact name only: samlinter has no type
///   information, so same-named enums of different modules are one entry, the last
///   walked file winning.
/// - A set, so the count a rule derives is the distinct-variant count.
#[derive(Debug, Default)]
pub struct Enums(BTreeMap<String, BTreeSet<Variant>>);

impl Enums {
    /// The enums of one walked file.
    pub fn of(parsed: Vec<(String, Vec<(String, bool)>)>) -> Self {
        Self(
            parsed
                .into_iter()
                .map(|(name, variants)| {
                    (
                        name,
                        variants
                            .into_iter()
                            .map(|(variant, unit)| Variant {
                                name: variant,
                                unit,
                            })
                            .collect(),
                    )
                })
                .collect(),
        )
    }

    /// Adds the enums of another walked file; a name both hold keeps the last variants.
    pub fn collect(&mut self, other: Enums) {
        self.0.extend(other.0);
    }

    /// The variants the enum `name` holds, when the walk indexed it.
    pub fn variants(&self, name: &str) -> Option<&BTreeSet<Variant>> {
        self.0.get(name)
    }
}

#[cfg(test)]
mod tests;
