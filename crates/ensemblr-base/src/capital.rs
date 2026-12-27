//! A text's first letter in upper case.

/// `text` with its first character in upper case, of any script: "über
/// cool" is "Über cool". Empty text stays empty.
#[must_use]
pub fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::capitalised;

    #[test]
    fn only_the_first_character_is_raised() {
        assert_eq!(capitalised("über cool"), "Über cool");
        assert_eq!(capitalised("gitHub"), "GitHub");
        assert_eq!(capitalised("7 up"), "7 up");
        assert_eq!(capitalised(""), "");
    }
}
