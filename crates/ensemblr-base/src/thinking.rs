//! How long Claude thinks before it answers: Claude Code's effort.

use std::fmt;

/// How much effort Claude puts into a turn, as Claude Code's `--effort`
/// takes it. A Task without one uses Claude Code's default.
///
/// The levels are ordered from the quickest to the most thorough, and not
/// every model offers all of them: [`ThinkingLevel::closest_supported`]
/// picks the one a model does.
///
/// With the `serde` feature it is written as its [`ThinkingLevel::word`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum ThinkingLevel {
    /// The quickest answers.
    Low,
    /// A balance between speed and depth.
    Medium,
    /// Thinks longer before it answers.
    High,
    /// Thinks longer still.
    Xhigh,
    /// Thinks the longest.
    Max,
}

impl ThinkingLevel {
    /// Every level, the quickest first.
    pub const ALL: [Self; 5] = [Self::Low, Self::Medium, Self::High, Self::Xhigh, Self::Max];

    /// The word Claude Code takes: `low`, `medium`, `high`, `xhigh` or
    /// `max`.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }

    /// The level Claude Code calls `word`, or `None` for a word it isn't.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|level| level.word() == word)
    }

    /// This level if `supported` has it, and otherwise the one in
    /// `supported` nearest to it, the lower of two equally near. `None`
    /// when `supported` is empty.
    #[must_use]
    pub fn closest_supported(self, supported: &[Self]) -> Option<Self> {
        supported
            .iter()
            .copied()
            .min_by_key(|level| (self.rank().abs_diff(level.rank()), level.rank()))
    }

    const fn rank(self) -> u8 {
        match self {
            Self::Low => 0,
            Self::Medium => 1,
            Self::High => 2,
            Self::Xhigh => 3,
            Self::Max => 4,
        }
    }
}

impl fmt::Display for ThinkingLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::Xhigh => "Extra high",
            Self::Max => "Max",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ThinkingLevel::{self, High, Low, Max, Medium, Xhigh};

    #[test]
    fn every_level_reads_back_from_its_word() {
        for level in ThinkingLevel::ALL {
            assert_eq!(ThinkingLevel::from_word(level.word()), Some(level));
        }
        assert_eq!(ThinkingLevel::from_word("ultra"), None);
        assert_eq!(ThinkingLevel::from_word("High"), None);
    }

    #[test]
    fn the_words_are_the_ones_claude_code_takes() {
        let words: Vec<&str> = ThinkingLevel::ALL
            .iter()
            .map(|level| level.word())
            .collect();

        assert_eq!(words, ["low", "medium", "high", "xhigh", "max"]);
    }

    #[test]
    fn a_supported_level_is_kept() {
        assert_eq!(High.closest_supported(&ThinkingLevel::ALL), Some(High));
        assert_eq!(Max.closest_supported(&[Max]), Some(Max));
    }

    #[test]
    fn an_unsupported_level_falls_back_to_the_nearest() {
        assert_eq!(Max.closest_supported(&[Low, Medium, High]), Some(High));
        assert_eq!(Low.closest_supported(&[High, Xhigh]), Some(High));
        assert_eq!(Xhigh.closest_supported(&[Low, Max]), Some(Max));
    }

    #[test]
    fn of_two_equally_near_levels_the_lower_wins() {
        assert_eq!(High.closest_supported(&[Medium, Xhigh]), Some(Medium));
        assert_eq!(High.closest_supported(&[Xhigh, Medium]), Some(Medium));
        assert_eq!(Medium.closest_supported(&[Low, High]), Some(Low));
    }

    #[test]
    fn a_model_that_offers_no_levels_has_no_closest() {
        assert_eq!(Medium.closest_supported(&[]), None);
    }

    #[test]
    fn levels_are_shown_in_plain_words() {
        let shown: Vec<String> = ThinkingLevel::ALL.iter().map(ToString::to_string).collect();

        assert_eq!(shown, ["Low", "Medium", "High", "Extra high", "Max"]);
    }
}
