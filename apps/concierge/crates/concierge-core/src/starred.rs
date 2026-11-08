//! The models the user starred in the model picker, its Favorites (ADR
//! 0144): a preference of this Machine, kept by the daemon.

use crate::Harness;

/// The starred models, in the order they were starred. Each is
/// `<harness word>/<model>`, as [`StarredModels::key`] makes it, since two
/// Harnesses may offer a model of the same name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StarredModels(Vec<String>);

impl StarredModels {
    /// The key a star keeps for `model` of `harness`.
    #[must_use]
    pub fn key(harness: Harness, model: &str) -> String {
        format!("{}/{model}", harness.word())
    }

    /// The list `stored` holds: one key a line, as [`StarredModels::stored`]
    /// writes it. Nothing stored, from before stars, is none starred; a
    /// line that isn't a key is skipped.
    #[must_use]
    pub fn from_stored(stored: Option<&str>) -> Self {
        let mut list = Self::default();
        for line in stored.unwrap_or_default().lines() {
            if is_key(line) && !list.0.iter().any(|kept| kept == line) {
                list.0.push(line.to_owned());
            }
        }
        list
    }

    /// The list as the store keeps it.
    #[must_use]
    pub fn stored(&self) -> String {
        self.0.join("\n")
    }

    /// The keys, in the order starred.
    #[must_use]
    pub fn keys(&self) -> &[String] {
        &self.0
    }

    /// This list with `key` starred, at the end, or its star taken off.
    /// `None` for a key that isn't one.
    #[must_use]
    pub fn with(&self, key: &str, starred: bool) -> Option<Self> {
        if !is_key(key) {
            return None;
        }
        let mut list: Vec<String> = self.0.iter().filter(|kept| *kept != key).cloned().collect();
        if starred {
            list.push(key.to_owned());
        }
        Some(Self(list))
    }
}

/// Whether `key` is a Harness's word, a slash and a model with no spaces.
fn is_key(key: &str) -> bool {
    key.split_once('/').is_some_and(|(word, model)| {
        Harness::from_word(word).is_some()
            && !model.is_empty()
            && !model.chars().any(|c| c.is_whitespace() || c.is_control())
    })
}

#[cfg(test)]
mod tests {
    use super::StarredModels;
    use crate::Harness;

    #[test]
    fn a_list_round_trips_through_the_store() {
        let list = StarredModels::default()
            .with(&StarredModels::key(Harness::ClaudeCode, "opus"), true)
            .and_then(|list| list.with(&StarredModels::key(Harness::Codex, "gpt-6"), true))
            .unwrap();
        assert_eq!(list.keys(), ["claude-code/opus", "codex/gpt-6"]);
        assert_eq!(StarredModels::from_stored(Some(&list.stored())), list);
    }

    #[test]
    fn nothing_stored_from_before_stars_is_none_starred() {
        let none: [String; 0] = [];
        assert_eq!(StarredModels::from_stored(None).keys(), none);
        assert_eq!(StarredModels::from_stored(Some("")).keys(), none);
    }

    #[test]
    fn a_line_that_isnt_a_key_is_skipped_and_a_repeat_kept_once() {
        let list = StarredModels::from_stored(Some("pi/a\nnonsense\nllama/x\npi/a\npi/b c"));
        assert_eq!(list.keys(), ["pi/a"]);
    }

    #[test]
    fn unstarring_takes_the_key_off_and_starring_again_moves_it_last() {
        let list = StarredModels::from_stored(Some("pi/a\npi/b"));
        assert_eq!(list.with("pi/a", false).unwrap().keys(), ["pi/b"]);
        assert_eq!(list.with("pi/a", true).unwrap().keys(), ["pi/b", "pi/a"]);
        assert!(list.with("bad", true).is_none());
    }
}
