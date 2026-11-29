//! What a message can't carry: a decimal number's separator, the join of
//! whole sentences, and the split of a message around the one value a view
//! draws in a style of its own.

use crate::language::{Language, current};

/// Stands in for a message's target while it is formatted, so [`split_at_target`]
/// can find where the target goes. A private-use code point no catalogue writes.
pub const TARGET_MARKER: &str = "\u{E000}";

impl Language {
    /// The character the language writes before a number's decimals: a comma
    /// in German, Spanish, French, Italian, Russian and Greek, a dot in the rest.
    #[must_use]
    pub const fn decimal_separator(self) -> char {
        match self {
            Self::German
            | Self::Spanish
            | Self::French
            | Self::Italian
            | Self::Russian
            | Self::Greek => ',',
            Self::English
            | Self::Japanese
            | Self::Korean
            | Self::ChineseSimplified
            | Self::ChineseTraditional => '.',
        }
    }

    /// Whether the language writes a space after a sentence's full stop:
    /// everything but Japanese and Chinese.
    #[must_use]
    pub const fn spaces_sentences(self) -> bool {
        !matches!(
            self,
            Self::Japanese | Self::ChineseSimplified | Self::ChineseTraditional
        )
    }
}

/// `value` with `digits` decimals, the separator of the language on screen.
#[must_use]
pub fn decimal(value: f64, digits: usize) -> String {
    decimal_in(current(), value, digits)
}

/// `value` with `digits` decimals, the separator of `language`.
#[must_use]
pub fn decimal_in(language: Language, value: f64, digits: usize) -> String {
    let text = format!("{value:.digits$}");
    match language.decimal_separator() {
        '.' => text,
        separator => text.replacen('.', &separator.to_string(), 1),
    }
}

/// Whole sentences written one after the other, in the language on screen:
/// a space between them, none in Japanese or Chinese. Empty parts are skipped.
#[must_use]
pub fn join_sentences(sentences: &[&str]) -> String {
    join_sentences_in(current(), sentences)
}

/// Whole sentences written one after the other in `language`.
#[must_use]
pub fn join_sentences_in(language: Language, sentences: &[&str]) -> String {
    let separator = if language.spaces_sentences() { " " } else { "" };
    sentences
        .iter()
        .filter(|sentence| !sentence.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(separator)
}

/// A message's text cut around its target: what comes before it and what
/// comes after, the target's own place being [`TARGET_MARKER`] in `text`.
///
/// A message is formatted with the marker as its target value, then split
/// here, so a language that puts the target first or last still draws it in
/// the target's style. `None` where the message holds no marker.
#[must_use]
pub fn split_at_target(text: &str) -> Option<(&str, &str)> {
    text.split_once(TARGET_MARKER)
}

#[cfg(test)]
mod tests {
    use super::{Language, TARGET_MARKER, decimal_in, join_sentences_in, split_at_target};

    #[test]
    fn a_decimal_takes_its_languages_separator() {
        assert_eq!(decimal_in(Language::English, 2.44, 1), "2.4");
        assert_eq!(decimal_in(Language::German, 2.44, 1), "2,4");
        assert_eq!(decimal_in(Language::Russian, 1.0, 2), "1,00");
        assert_eq!(decimal_in(Language::Japanese, 0.5, 1), "0.5");
        assert_eq!(decimal_in(Language::French, 12.0, 0), "12");
    }

    #[test]
    fn sentences_are_joined_by_a_space_except_in_japanese_and_chinese() {
        let parts = ["One.", "", "Two."];
        assert_eq!(join_sentences_in(Language::English, &parts), "One. Two.");
        assert_eq!(join_sentences_in(Language::Korean, &parts), "One. Two.");
        for language in [
            Language::Japanese,
            Language::ChineseSimplified,
            Language::ChineseTraditional,
        ] {
            assert_eq!(join_sentences_in(language, &parts), "One.Two.");
        }
    }

    #[test]
    fn a_text_splits_around_its_marker_wherever_that_is() {
        let before = format!("Searched for {TARGET_MARKER}");
        assert_eq!(split_at_target(&before), Some(("Searched for ", "")));
        let first = format!("{TARGET_MARKER}を検索しました");
        assert_eq!(split_at_target(&first), Some(("", "を検索しました")));
        assert_eq!(split_at_target("no target"), None);
    }
}
