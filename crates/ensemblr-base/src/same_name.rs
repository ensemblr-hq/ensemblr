//! Comparing two names a person typed.

/// Whether two names are the same in any case and any script.
///
/// `left` and `right` are the names to compare. Returns whether they match.
///
/// Lowercasing first turns a capital sharp S (`ẞ`) into `ß`, and uppercasing
/// after it makes one letter of the two forms of a small Greek sigma, so
/// `Straße` is `STRAẞE` and `ΟΣ` is both `οσ` and `ος`.
#[must_use]
pub fn same_name(left: &str, right: &str) -> bool {
    folded(left) == folded(right)
}

/// Takes `name` and returns it without its case, for [`same_name`] alone.
fn folded(name: &str) -> String {
    name.to_lowercase().to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::same_name;

    #[test]
    fn a_name_matches_in_any_case_of_any_script() {
        for (left, right) in [
            ("Concierge", "cONCIERGE"),
            ("Ärger", "ärger"),
            ("ΟΣ", "οσ"),
            ("ΟΣ", "ος"),
            ("οσ", "ος"),
            ("Straße", "STRAẞE"),
            ("Straße", "STRASSE"),
        ] {
            assert!(same_name(left, right), "{left} {right}");
            assert!(same_name(right, left), "{right} {left}");
        }
        assert!(!same_name("Ärger", "Arger"));
    }
}
