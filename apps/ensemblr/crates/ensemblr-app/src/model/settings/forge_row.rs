//! The Git pane's `forge` row (phase 28) as plain data: which forge a
//! Project is on when its host doesn't say. The committed value wins over
//! the user's own one, which then stands stored but shadowed, as for every
//! repository setting; neither set means `auto`.

use ensemblr_client::settings::{RepoKey, RepoSettingsView};
use ensemblr_core::forge::ForgeSetting;
use ensemblr_core::layers::Provenance;
use serde_json::Value;

/// The choices, in the order the picker lists them.
pub(crate) const CHOICES: [ForgeSetting; 4] = [
    ForgeSetting::Auto,
    ForgeSetting::Github,
    ForgeSetting::Gitlab,
    ForgeSetting::None,
];

/// The row: both layers and what they come to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ForgeRow {
    /// The value in the committed file.
    pub(crate) committed: Option<ForgeSetting>,
    /// The user's own value for this Project.
    pub(crate) personal: Option<ForgeSetting>,
}

impl ForgeRow {
    /// The row `view` carries for `git.forge`: the committed and the personal
    /// layer, each `None` when it isn't set or names no known setting. A view
    /// with no `git.forge` key reads as neither set, which is `auto`.
    pub(crate) fn of_view(view: &RepoSettingsView) -> Self {
        let layer = |provenance| {
            view.keys
                .iter()
                .find(|shown| shown.key == RepoKey::Forge)
                .and_then(|shown| shown.layers.iter().find(|l| l.provenance == provenance))
                .and_then(|layer| from_value(&layer.value))
        };
        Self {
            committed: layer(Provenance::Committed),
            personal: layer(Provenance::Personal),
        }
    }

    /// The value in effect and the layer it comes from.
    pub(crate) fn effective(self) -> (ForgeSetting, Provenance) {
        self.committed
            .map(|value| (value, Provenance::Committed))
            .or_else(|| self.personal.map(|value| (value, Provenance::Personal)))
            .unwrap_or((ForgeSetting::Auto, Provenance::BuiltIn))
    }

    #[cfg(test)]
    /// Whether the user's own value is stored under a committed one.
    pub(crate) fn shadowed(self) -> bool {
        self.committed.is_some() && self.personal.is_some()
    }
}

#[cfg(test)]
/// `setting` as the JSON value a settings row holds.
pub(crate) fn to_value(setting: ForgeSetting) -> Value {
    Value::from(setting.word())
}

/// The setting a row's JSON value names.
pub(crate) fn from_value(value: &Value) -> Option<ForgeSetting> {
    value.as_str().and_then(ForgeSetting::from_word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_round_trips_through_a_row_value() {
        for choice in CHOICES {
            assert_eq!(from_value(&to_value(choice)), Some(choice));
        }
        assert_eq!(from_value(&Value::from("bitbucket")), None);
        assert_eq!(from_value(&Value::Bool(true)), None);
    }

    #[test]
    fn the_committed_value_wins_over_the_personal_one() {
        let row = ForgeRow {
            committed: Some(ForgeSetting::Gitlab),
            personal: Some(ForgeSetting::Github),
        };
        assert_eq!(
            row.effective(),
            (ForgeSetting::Gitlab, Provenance::Committed)
        );
        assert!(row.shadowed());
    }

    #[test]
    fn the_personal_value_applies_alone_and_auto_is_the_default() {
        let personal = ForgeRow {
            committed: None,
            personal: Some(ForgeSetting::None),
        };
        assert_eq!(
            personal.effective(),
            (ForgeSetting::None, Provenance::Personal)
        );
        assert!(!personal.shadowed());
        let neither = ForgeRow {
            committed: None,
            personal: None,
        };
        assert_eq!(
            neither.effective(),
            (ForgeSetting::Auto, Provenance::BuiltIn)
        );
    }
}
