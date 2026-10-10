//! Names people give things: Projects, Automations and Machines.

use std::error::Error;
use std::fmt;

/// A name the user gave a Project, an Automation or a Machine.
///
/// Leading and trailing whitespace is trimmed off, and what's left is never
/// empty.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Name(String);

impl Name {
    /// Trims `name` and keeps it.
    ///
    /// # Errors
    ///
    /// [`BlankName`] when nothing is left after trimming.
    pub fn new(name: impl Into<String>) -> Result<Self, BlankName> {
        let name = name.into();
        match name.trim() {
            "" => Err(BlankName),
            trimmed if trimmed.len() == name.len() => Ok(Self(name)),
            trimmed => Ok(Self(trimmed.to_owned())),
        }
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for Name {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Apostrophes, which [`slug`] drops instead of splitting a word on them.
const APOSTROPHES: [char; 3] = ['\'', '\u{2019}', '\u{02BC}'];

/// `name` as one lowercase word a shell takes without quotes, the way the
/// terminal command names an Automation: `How's it going?` is
/// `hows-it-going`. Letters and digits stay, apostrophes go, and every other
/// run of characters becomes one dash. Empty when `name` has no letter or
/// digit.
#[must_use]
pub fn slug(name: &str) -> String {
    name.split(|c: char| !c.is_alphanumeric() && !APOSTROPHES.contains(&c))
        .map(|word| {
            word.chars()
                .flat_map(char::to_lowercase)
                .filter(|c| c.is_alphanumeric())
                .collect::<String>()
        })
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// A name that was empty or only whitespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlankName;

impl fmt::Display for BlankName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a name can't be blank")
    }
}

impl Error for BlankName {}

#[cfg(test)]
mod tests {
    use super::{BlankName, Name, slug};

    #[test]
    fn a_name_is_trimmed() {
        assert_eq!(Name::new("  Taxes 2026 ").unwrap().as_str(), "Taxes 2026");
    }

    #[test]
    fn a_slug_is_the_name_in_lowercase_words_joined_by_dashes() {
        assert_eq!(slug("How's it going"), "hows-it-going");
        assert_eq!(slug("  Daily   receipts!  "), "daily-receipts");
        assert_eq!(slug("Ada’s -- 2026 taxes"), "adas-2026-taxes");
        assert_eq!(slug("--force"), "force");
        assert_eq!(slug("Résumé check"), "résumé-check");
        // `İ` lowercases to `i` and a combining dot, which isn't a letter.
        assert_eq!(slug("İstanbul trip"), "istanbul-trip");
        assert_eq!(slug("receipts"), "receipts");
    }

    #[test]
    fn a_name_with_no_letter_or_digit_has_an_empty_slug() {
        assert_eq!(slug(""), "");
        assert_eq!(slug("?! '"), "");
    }

    #[test]
    fn a_blank_name_is_refused() {
        assert_eq!(Name::new(""), Err(BlankName));
        assert_eq!(Name::new(" \t\n"), Err(BlankName));
    }
}
