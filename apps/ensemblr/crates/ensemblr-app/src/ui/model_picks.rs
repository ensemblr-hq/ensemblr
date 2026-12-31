//! The model picker's items, the same in the composer and in Settings'
//! Models pane: each provider's models under the provider's name, the one
//! in use checked, Thinking a choice of its own beside the picker.

use ensemblr_core::HarnessId;
use ensemblr_core::ThinkingLevel;
use ensemblr_core::config::spec::SettingId;
use gpui::{App, Entity};
use serde_json::Value;

use crate::state::config::ConfigModel;
use ensemblr_core::catalogue::{Catalogue, ModelEntry};
use ensemblr_ui::harness_mark::Mark;
use ensemblr_ui::model_picker::{PickerLevel, PickerModel};
use ensemblr_ui::settings_parts::choices::{Pick, PickGroup};

use crate::strings::settings_rows::models::provider;

/// A model picker's groups and what each item picks, by the index a
/// picker's `choose` counts: `None` for the item before the models.
pub(crate) struct ModelPicks {
    /// The groups, for `ensemblr_ui`'s pickers.
    pub(crate) groups: Vec<PickGroup>,
    /// Each item's model.
    pub(crate) models: Vec<Option<ModelEntry>>,
}

/// Which models a picker offers, and how.
pub(crate) struct Offer<'a> {
    /// The model in use, by id.
    pub(crate) current: Option<&'a str>,
    /// An item before the models, picking none: Settings' default.
    pub(crate) none: Option<Pick>,
    /// Whether a model is listed at all.
    pub(crate) listed: &'a dyn Fn(&ModelEntry) -> bool,
    /// Why a model can't be picked now, if it can't.
    pub(crate) held: &'a dyn Fn(&ModelEntry) -> Option<String>,
}

/// `catalogue`'s models as `offer` says, grouped by provider.
pub(crate) fn model_picks(catalogue: &Catalogue, offer: &Offer<'_>) -> ModelPicks {
    let mut groups = Vec::new();
    let mut models = Vec::new();
    if let Some(none) = offer.none.clone() {
        groups.push(PickGroup {
            picks: vec![none],
            ..PickGroup::default()
        });
        models.push(None);
    }
    for group in &catalogue.groups {
        let listed: Vec<&ModelEntry> = group
            .models
            .iter()
            .filter(|entry| (offer.listed)(entry))
            .collect();
        let Some(first) = listed.first() else {
            continue;
        };
        // A provider's models run on one Harness, so they are held together.
        let held = (offer.held)(first)
            .filter(|_| listed.iter().all(|entry| (offer.held)(entry).is_some()));
        groups.push(PickGroup {
            heading: Some(provider(&group.provider).into()),
            picks: listed
                .iter()
                .map(|entry| Pick {
                    label: entry.display_name.clone().into(),
                    detail: "".into(),
                    checked: offer.current == Some(entry.id.as_str()),
                })
                .collect(),
            held: held.map(Into::into),
        });
        models.extend(listed.into_iter().cloned().map(Some));
    }
    ModelPicks { groups, models }
}

/// The level a model keeps when the picker moves to `entry` from a model
/// at `level`: the same one if `entry` offers it, else `entry`'s default.
pub(crate) fn kept_level(
    entry: &ModelEntry,
    level: Option<ThinkingLevel>,
) -> Option<ThinkingLevel> {
    level.filter(|level| entry.levels.contains(level))
}

/// Returns the Harnesses of `catalogue` that have a model, in
/// [`HarnessId::ALL`]'s order, and every model in that order, each Harness's
/// in its providers' order.
pub(crate) fn by_harness(catalogue: &Catalogue) -> (Vec<HarnessId>, Vec<ModelEntry>) {
    let entries: Vec<&ModelEntry> = catalogue
        .groups
        .iter()
        .flat_map(|group| &group.models)
        .collect();
    let harnesses: Vec<HarnessId> = HarnessId::ALL
        .into_iter()
        .filter(|harness| entries.iter().any(|entry| entry.harness == *harness))
        .collect();
    let models = harnesses
        .iter()
        .flat_map(|harness| {
            entries
                .iter()
                .filter(move |entry| entry.harness == *harness)
        })
        .map(|entry| (*entry).clone())
        .collect();
    (harnesses, models)
}

/// A catalogue entry as the picker lists it: Pi's models with their
/// provider after the name.
pub(crate) fn picker_model(entry: &ModelEntry, harnesses: &[HarnessId]) -> PickerModel {
    PickerModel {
        key: entry.id.clone().into(),
        harness: harnesses
            .iter()
            .position(|harness| *harness == entry.harness)
            .unwrap_or_default(),
        name: entry.display_name.clone().into(),
        detail: (entry.harness == HarnessId::Pi).then(|| provider(&entry.provider).into()),
        levels: entry
            .levels
            .iter()
            .map(|level| PickerLevel {
                label: crate::strings::chat::composer::level(*level).into(),
                default: entry.default_level == Some(*level),
            })
            .collect(),
    }
}

/// A Harness's mark; the test agent's is the neutral flask.
pub(crate) const fn mark(harness: HarnessId) -> Mark {
    match harness {
        HarnessId::ClaudeCode => Mark::Claude,
        HarnessId::Codex => Mark::Codex,
        HarnessId::Pi => Mark::Pi,
        HarnessId::Muse => Mark::Muse,
        HarnessId::Fake => Mark::Test,
    }
}

/// Puts `model`'s star in config.json's list, or takes it out.
pub(crate) fn star(config: &Entity<ConfigModel>, model: &str, starred: bool, cx: &mut App) {
    config.update(cx, |config, cx| {
        let mut list = config.strings(SettingId::StarredModels);
        list.retain(|kept| kept != model);
        if starred {
            list.push(model.to_owned());
        }
        let value = Value::Array(list.into_iter().map(Value::String).collect());
        config.set(SettingId::StarredModels, Some(value), cx);
    });
}

#[cfg(test)]
mod tests {
    use ensemblr_core::HarnessId;
    use ensemblr_core::ThinkingLevel;
    use ensemblr_core::catalogue::{Catalogue, ModelEntry, ProviderGroup};

    use super::{Offer, kept_level, model_picks};

    fn model(id: &str, harness: HarnessId) -> ModelEntry {
        ModelEntry {
            id: id.to_owned(),
            provider: String::new(),
            display_name: id.to_uppercase(),
            levels: vec![ThinkingLevel::Low, ThinkingLevel::High],
            default_level: Some(ThinkingLevel::Low),
            harness,
            is_default: false,
            context_window: None,
        }
    }

    fn catalogue() -> Catalogue {
        Catalogue {
            groups: vec![
                ProviderGroup {
                    provider: "anthropic".to_owned(),
                    models: vec![
                        model("opus", HarnessId::ClaudeCode),
                        model("sonnet", HarnessId::ClaudeCode),
                    ],
                },
                ProviderGroup {
                    provider: "openai".to_owned(),
                    models: vec![model("gpt", HarnessId::Codex)],
                },
            ],
        }
    }

    #[test]
    fn models_group_under_their_providers_names_with_the_current_one_checked() {
        let picks = model_picks(
            &catalogue(),
            &Offer {
                current: Some("sonnet"),
                none: None,
                listed: &|_| true,
                held: &|entry| {
                    (entry.harness != HarnessId::ClaudeCode).then(|| "Start a new chat".to_owned())
                },
            },
        );
        let headings: Vec<_> = picks
            .groups
            .iter()
            .map(|group| group.heading.as_ref().map(ToString::to_string))
            .collect();
        assert_eq!(
            headings,
            [Some("Anthropic".to_owned()), Some("OpenAI".to_owned())]
        );
        let checked: Vec<_> = picks.groups[0]
            .picks
            .iter()
            .map(|pick| pick.checked)
            .collect();
        assert_eq!(checked, [false, true]);
        assert!(picks.groups[0].held.is_none());
        assert!(picks.groups[1].held.is_some());
        assert_eq!(picks.models.len(), 3);
    }

    #[test]
    fn a_new_model_keeps_the_level_only_when_it_offers_it() {
        let entry = model("opus", HarnessId::ClaudeCode);
        assert_eq!(
            kept_level(&entry, Some(ThinkingLevel::High)),
            Some(ThinkingLevel::High)
        );
        assert_eq!(kept_level(&entry, Some(ThinkingLevel::Medium)), None);
    }
}
