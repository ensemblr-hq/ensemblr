//! Slugs: the one-word names the command line knows Automations by.

use std::error::Error;
use std::fmt;

/// Apostrophes, which a slug drops instead of splitting a word on them.
const APOSTROPHES: [char; 3] = ['\'', '\u{2019}', '\u{02BC}'];

/// What a slug starts from when a name has no letter or digit.
const FALLBACK: &str = "automation";

/// The one word `concierge run` and the other commands know an Automation
/// by, made from its name: `How's it going?` is `hows-it-going`. Lowercase
/// letters and digits in runs joined by single dashes, so a shell takes it
/// without quotes. No two Automations share one: the second `Receipts` is
/// `receipts-2` (ADR 0045).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Slug(String);

impl Slug {
    /// Checks that `text` is a slug.
    ///
    /// # Errors
    ///
    /// [`InvalidSlug`] when `text` is empty or has anything but lowercase
    /// letters and digits in runs joined by single dashes.
    pub fn new(text: impl Into<String>) -> Result<Self, InvalidSlug> {
        let text = text.into();
        if !text.is_empty() && words(&text) == text {
            Ok(Self(text))
        } else {
            Err(InvalidSlug)
        }
    }

    /// The slug `name` makes. Letters and digits stay, lowercased,
    /// apostrophes go, and every other run of characters becomes one dash.
    /// A name with no letter or digit makes `automation`.
    #[must_use]
    pub fn of(name: &str) -> Self {
        let words = words(name);
        Self(if words.is_empty() {
            FALLBACK.to_owned()
        } else {
            words
        })
    }

    /// The slug an Automation called `name` is saved with, when `taken` says
    /// which slugs other Automations have. One saved before as `current`
    /// (its name then, and its slug) keeps its slug while the name still
    /// makes the same one and no other Automation has it, so another
    /// Automation coming or going never changes it. Otherwise it is the slug
    /// `name` makes, or the first of that with `-2`, `-3` and so on that is
    /// free.
    #[must_use]
    pub fn for_name(
        name: &str,
        current: Option<(&str, &Self)>,
        taken: impl Fn(&Self) -> bool,
    ) -> Self {
        let base = Self::of(name);
        let kept = current
            .filter(|(current_name, slug)| Self::of(current_name) == base && !taken(slug))
            .map(|(_, slug)| slug.clone());
        kept.unwrap_or_else(|| {
            (1..=u32::MAX)
                .map(|n| base.numbered(n))
                .find(|slug| !taken(slug))
                .unwrap_or_else(|| base.clone())
        })
    }

    /// This slug as the `n`th Automation to want it has it: itself for the
    /// first, then with `-2`, `-3` and so on.
    fn numbered(&self, n: u32) -> Self {
        if n == 1 {
            self.clone()
        } else {
            Self(format!("{}-{n}", self.0))
        }
    }

    /// The slug as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Slug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for Slug {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// The letters and digits of `name` in lowercase words joined by dashes.
fn words(name: &str) -> String {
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

/// Text that isn't a slug.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidSlug;

impl fmt::Display for InvalidSlug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a slug is lowercase letters and digits joined by single dashes")
    }
}

impl Error for InvalidSlug {}

#[cfg(test)]
mod tests {
    use super::{InvalidSlug, Slug};

    fn slug(text: &str) -> Slug {
        Slug::new(text).unwrap()
    }

    #[test]
    fn a_slug_is_the_name_in_lowercase_words_joined_by_dashes() {
        let of = |name: &str| Slug::of(name).to_string();

        assert_eq!(of("How's it going"), "hows-it-going");
        assert_eq!(of("  Daily   receipts!  "), "daily-receipts");
        assert_eq!(of("Ada’s -- 2026 taxes"), "adas-2026-taxes");
        assert_eq!(of("--force"), "force");
        assert_eq!(of("Résumé check"), "résumé-check");
        // `İ` lowercases to `i` and a combining dot, which isn't a letter.
        assert_eq!(of("İstanbul trip"), "istanbul-trip");
    }

    #[test]
    fn a_name_with_no_letter_or_digit_makes_the_fallback() {
        assert_eq!(Slug::of("?! '"), slug("automation"));
        assert_eq!(Slug::of(""), slug("automation"));
    }

    #[test]
    fn only_text_already_in_slug_form_is_a_slug() {
        assert!(Slug::new("receipts-2").is_ok());
        assert!(Slug::new("résumé-check").is_ok());
        assert_eq!(Slug::new(""), Err(InvalidSlug));
        assert_eq!(Slug::new("Receipts"), Err(InvalidSlug));
        assert_eq!(Slug::new("daily receipts"), Err(InvalidSlug));
        assert_eq!(Slug::new("daily--receipts"), Err(InvalidSlug));
        assert_eq!(Slug::new("-receipts"), Err(InvalidSlug));
    }

    #[test]
    fn a_new_automation_gets_the_first_free_number() {
        let taken = [slug("receipts"), slug("receipts-2")];
        let taken = |candidate: &Slug| taken.contains(candidate);

        assert_eq!(Slug::for_name("Taxes", None, taken), slug("taxes"));
        assert_eq!(Slug::for_name("Receipts", None, taken), slug("receipts-3"));
    }

    #[test]
    fn a_saved_automation_keeps_its_slug_while_its_name_makes_the_same_one() {
        let current = slug("receipts-2");
        let taken = |candidate: &Slug| *candidate == slug("receipts");

        assert_eq!(
            Slug::for_name("RECEIPTS!", Some(("Receipts", &current)), taken),
            current
        );
        assert_eq!(
            Slug::for_name("Taxes", Some(("Receipts", &current)), taken),
            slug("taxes")
        );
    }

    #[test]
    fn a_saved_automation_whose_slug_another_has_gets_a_free_one() {
        let current = slug("receipts");
        let taken = |candidate: &Slug| *candidate == slug("receipts");

        assert_eq!(
            Slug::for_name("Receipts", Some(("Receipts", &current)), taken),
            slug("receipts-2")
        );
    }
}
