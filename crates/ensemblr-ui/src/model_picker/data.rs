//! What the picker shows, as each app maps it from its own models, and
//! the rules that decide which rows a tab and a search list. No GPUI here
//! beyond `SharedString`.

use gpui::SharedString;

use crate::harness_mark::Mark;

/// A Harness the rail shows: one the user can run (ADR 0139). Harnesses
/// that can't run are left out by the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerHarness {
    /// Its name: "Claude Code", "Codex", "Pi".
    pub name: SharedString,
    /// Its mark.
    pub mark: Mark,
    /// Why its models can't be picked here, as a sentence; `None` when
    /// they can. A chat keeps the Harness its first message ran on (ADR
    /// 0088), so the others' models show held, with this reason.
    pub held: Option<SharedString>,
}

/// One thinking level a model offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerLevel {
    /// Its name: "Low", "High".
    pub label: SharedString,
    /// The model runs at it when none is picked.
    pub default: bool,
}

/// One model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerModel {
    /// The app's id for it, unique across Harnesses: what a star keeps.
    pub key: SharedString,
    /// Its Harness, by its place in [`PickerData::harnesses`].
    pub harness: usize,
    /// Its name.
    pub name: SharedString,
    /// A second word after the name, quieter: Pi's provider, say.
    pub detail: Option<SharedString>,
    /// Its thinking levels, quickest first; empty when it takes none.
    pub levels: Vec<PickerLevel>,
}

/// One choice of a footer control's list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FooterOption {
    /// Its name.
    pub label: SharedString,
    /// The line under it.
    pub detail: Option<SharedString>,
    /// It is the one in effect.
    pub checked: bool,
    /// Why it can't be picked now; `None` when it can.
    pub disabled: Option<SharedString>,
}

/// A control in the footer's right: the app's access or permission
/// setting, which opens its list over the picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FooterMenu {
    /// The list's heading: "Permission mode", "Access level".
    pub heading: SharedString,
    /// The icon before the button's label, an asset path.
    pub icon: SharedString,
    /// The button's label: the choice in effect.
    pub label: SharedString,
    /// Its choices.
    pub options: Vec<FooterOption>,
}

/// Everything the picker shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PickerData {
    /// The rail's Harnesses, in the app's order.
    pub harnesses: Vec<PickerHarness>,
    /// Every model, grouped by Harness in the rail's order.
    pub models: Vec<PickerModel>,
    /// The model the chat runs on, by its place in `models`.
    pub current: Option<usize>,
    /// The level it runs at, by its place in that model's levels.
    pub current_level: Option<usize>,
    /// The starred models' keys, in the order they were starred.
    pub starred: Vec<SharedString>,
    /// Fast is on, `None` where the Harness has no Fast mode.
    pub fast: Option<bool>,
    /// The footer's controls, left to right.
    pub footer: Vec<FooterMenu>,
    /// What the list says while there are no models at all.
    pub empty: Option<SharedString>,
}

/// What the list shows: the starred models, or one Harness's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    /// The starred models of every Harness.
    Favorites,
    /// One Harness's, by its place in [`PickerData::harnesses`].
    Harness(usize),
}

impl PickerData {
    /// Whether the model at `model` is starred.
    #[must_use]
    pub fn is_starred(&self, model: usize) -> bool {
        self.models
            .get(model)
            .is_some_and(|model| self.starred.contains(&model.key))
    }

    /// How many rows the picker's longest list has: any tab's models (a
    /// held Harness's note counts as a row) or any model's levels. The
    /// picker sizes to it, so it neither jumps between tabs nor stands
    /// mostly empty around a short list.
    #[must_use]
    pub fn longest_list(&self) -> usize {
        let tabs = self.harnesses.iter().enumerate().map(|(at, harness)| {
            let models = self.models.iter().filter(|model| model.harness == at);
            models.count() + usize::from(harness.held.is_some())
        });
        let levels = self.models.iter().map(|model| model.levels.len());
        tabs.chain(levels)
            .chain([self.starred.len()])
            .max()
            .unwrap_or_default()
    }

    /// Why the model at `model` can't be picked, `None` when it can.
    #[must_use]
    pub fn held(&self, model: usize) -> Option<&SharedString> {
        let model = self.models.get(model)?;
        self.harnesses.get(model.harness)?.held.as_ref()
    }

    /// The tab the picker opens on: the current model's Harness, else
    /// Favorites when something is starred, else the first Harness.
    #[must_use]
    pub fn opening_tab(&self) -> Tab {
        if let Some(model) = self.current.and_then(|current| self.models.get(current)) {
            return Tab::Harness(model.harness);
        }
        if self.starred.is_empty() || self.harnesses.is_empty() {
            Tab::Harness(0)
        } else {
            Tab::Favorites
        }
    }

    /// The rows the list shows, as places in `models`: with a `query`,
    /// every Harness's models that match it, best first; without one,
    /// `tab`'s models, Favorites in the order they were starred.
    #[must_use]
    pub fn rows(&self, tab: Tab, query: &str) -> Vec<usize> {
        let query = query.trim();
        if !query.is_empty() {
            return self.search(query);
        }
        match tab {
            Tab::Favorites => self
                .starred
                .iter()
                .filter_map(|key| self.models.iter().position(|model| model.key == *key))
                .collect(),
            Tab::Harness(harness) => self
                .models
                .iter()
                .enumerate()
                .filter(|(_, model)| model.harness == harness)
                .map(|(at, _)| at)
                .collect(),
        }
    }

    /// Whether the rows of `tab` with `query` carry their Harness's mark:
    /// where rows of several Harnesses can mix, Favorites and a search. A
    /// Harness's own tab names it in the rail already.
    #[must_use]
    pub fn rows_show_marks(tab: Tab, query: &str) -> bool {
        tab == Tab::Favorites || !query.trim().is_empty()
    }

    /// The models every word of `query` is in, by name, detail or Harness,
    /// ignoring case; those whose name starts with the query first.
    fn search(&self, query: &str) -> Vec<usize> {
        let query = query.to_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        let mut found: Vec<(bool, usize)> = self
            .models
            .iter()
            .enumerate()
            .filter_map(|(at, model)| {
                let harness = self
                    .harnesses
                    .get(model.harness)
                    .map_or("", |harness| harness.name.as_ref());
                let name = model.name.to_lowercase();
                let haystack = format!(
                    "{name} {} {}",
                    model.detail.as_deref().unwrap_or_default().to_lowercase(),
                    harness.to_lowercase(),
                );
                words
                    .iter()
                    .all(|word| haystack.contains(word))
                    .then(|| (!name.starts_with(&query), at))
            })
            .collect();
        found.sort_unstable();
        found.into_iter().map(|(_, at)| at).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{PickerData, PickerHarness, PickerLevel, PickerModel, Tab};
    use crate::harness_mark::Mark;

    fn model(key: &str, harness: usize, name: &str) -> PickerModel {
        PickerModel {
            key: key.to_owned().into(),
            harness,
            name: name.to_owned().into(),
            detail: None,
            levels: vec![PickerLevel {
                label: "High".into(),
                default: true,
            }],
        }
    }

    fn data() -> PickerData {
        PickerData {
            harnesses: vec![
                PickerHarness {
                    name: "Claude Code".into(),
                    mark: Mark::Claude,
                    held: None,
                },
                PickerHarness {
                    name: "Codex".into(),
                    mark: Mark::Codex,
                    held: Some("This chat stays on Claude Code.".into()),
                },
            ],
            models: vec![
                model("opus", 0, "Opus 5.5"),
                model("sonnet", 0, "Sonnet 5.5"),
                model("gpt", 1, "GPT-6"),
            ],
            current: Some(1),
            starred: vec!["gpt".into(), "opus".into()],
            ..PickerData::default()
        }
    }

    #[test]
    fn rows_carry_their_harness_mark_only_where_harnesses_mix() {
        assert!(!PickerData::rows_show_marks(Tab::Harness(0), ""));
        assert!(!PickerData::rows_show_marks(Tab::Harness(1), "  "));
        assert!(PickerData::rows_show_marks(Tab::Favorites, ""));
        assert!(PickerData::rows_show_marks(Tab::Harness(0), "opus"));
    }

    #[test]
    fn a_harness_tab_lists_its_own_models_in_order() {
        assert_eq!(data().rows(Tab::Harness(0), ""), [0, 1]);
        assert_eq!(data().rows(Tab::Harness(1), ""), [2]);
    }

    #[test]
    fn favorites_list_every_harness_starred_models_in_the_order_starred() {
        assert_eq!(data().rows(Tab::Favorites, ""), [2, 0]);
    }

    #[test]
    fn a_star_on_a_model_no_longer_offered_is_skipped() {
        let mut data = data();
        data.starred.push("gone".into());
        assert_eq!(data.rows(Tab::Favorites, ""), [2, 0]);
    }

    #[test]
    fn a_search_spans_every_harness_and_puts_name_starts_first() {
        let data = data();
        assert_eq!(data.rows(Tab::Harness(0), "5.5"), [0, 1]);
        assert_eq!(data.rows(Tab::Favorites, "codex"), [2]);
        assert_eq!(data.rows(Tab::Harness(1), "SON"), [1]);
        assert_eq!(data.rows(Tab::Harness(0), "claude op"), [0]);
        assert_eq!(data.rows(Tab::Harness(0), "llama"), [0_usize; 0]);
    }

    #[test]
    fn the_picker_opens_on_the_current_models_harness() {
        assert_eq!(data().opening_tab(), Tab::Harness(0));
        let mut data = data();
        data.current = None;
        assert_eq!(data.opening_tab(), Tab::Favorites);
        data.starred.clear();
        assert_eq!(data.opening_tab(), Tab::Harness(0));
    }

    #[test]
    fn a_held_harness_holds_its_models() {
        let data = data();
        assert!(data.held(0).is_none());
        assert!(data.held(2).is_some());
        assert!(data.is_starred(2));
        assert!(!data.is_starred(1));
    }
}
