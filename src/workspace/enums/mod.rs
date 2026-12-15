use std::collections::BTreeMap;

/// - Every enum the module walk parsed, by name: how many variants its variant list holds.
/// - Exact name only: samlinter has no type information, so same-named enums of different
///   modules are one entry, the last walked file winning.
#[derive(Debug, Default)]
pub struct Enums(BTreeMap<String, usize>);

impl Enums {
    /// The enums of one walked file.
    pub fn of(parsed: Vec<(String, usize)>) -> Self {
        Self(parsed.into_iter().collect())
    }

    /// Adds the enums of another walked file; a name both hold keeps the last count.
    pub fn collect(&mut self, other: Enums) {
        self.0.extend(other.0);
    }

    /// How many variants the enum `name` holds, when the walk indexed it.
    pub fn variants(&self, name: &str) -> Option<usize> {
        self.0.get(name).copied()
    }
}

#[cfg(test)]
mod tests;
