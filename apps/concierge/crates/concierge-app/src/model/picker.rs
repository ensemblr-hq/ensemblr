//! What the composer's model picker shows, mapped from the Task and the
//! daemon's model lists into `ensemblr_ui::model_picker`'s data (ADR
//! 0144). Plain data, no GPUI beyond `SharedString`.

use crate::words::tr_with;
use concierge_client::ModelOption;
use concierge_core::{Harness, StarredModels, ThinkingLevel};
use ensemblr_ui::harness_mark::Mark;
use ensemblr_ui::model_picker::{FooterMenu, PickerData, PickerHarness, PickerLevel, PickerModel};

use crate::model::composer::{is_current_model, offered_levels, shown_name};
use crate::model::harness::ModelLists;

/// One model the picker lists, as the app carries out its pick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Choice {
    /// The Harness that runs it.
    pub(crate) harness: Harness,
    /// The model.
    pub(crate) model: ModelOption,
}

/// What the picker is built from.
#[derive(Debug, Clone)]
pub(crate) struct Facts<'a> {
    /// The Task's Harness.
    pub(crate) harness: Harness,
    /// The Task may still move to another Harness: no message yet, and
    /// the user may write to it (ADR 0088).
    pub(crate) can_change: bool,
    /// The models the Task's own `claude` offered.
    pub(crate) offered: &'a [ModelOption],
    /// The Task's model, `None` for its Harness's default.
    pub(crate) model: Option<&'a str>,
    /// The Task's thinking level, `None` for the Harness's default.
    pub(crate) level: Option<ThinkingLevel>,
    /// Each installed Harness's models and the stars.
    pub(crate) lists: &'a ModelLists,
    /// The footer's controls.
    pub(crate) footer: Vec<FooterMenu>,
}

/// A Harness's mark.
pub(crate) const fn mark(harness: Harness) -> Mark {
    match harness {
        Harness::ClaudeCode => Mark::Claude,
        Harness::Codex => Mark::Codex,
        Harness::Pi => Mark::Pi,
        Harness::Muse => Mark::Muse,
    }
}

/// Why another Harness's models can't be picked once the Task has sent.
pub(crate) fn held_reason(harness: Harness) -> String {
    tr_with(
        "composer-model-held",
        &[("harness", harness.to_string().into())],
    )
}

/// The picker's data, and the models in its order.
pub(crate) fn picker_data(facts: &Facts<'_>) -> (PickerData, Vec<Choice>) {
    let harnesses = installed(facts);
    let choices: Vec<Choice> = harnesses
        .iter()
        .flat_map(|harness| {
            models_of(facts, *harness)
                .iter()
                .map(|model| Choice {
                    harness: *harness,
                    model: model.clone(),
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let current = choices.iter().position(|choice| {
        choice.harness == facts.harness && is_current_model(&choice.model, facts.model)
    });
    let current_level = current
        .and_then(|at| choices.get(at))
        .and_then(|choice| running_level(facts, &choice.model));
    let data = PickerData {
        harnesses: harnesses
            .iter()
            .map(|harness| PickerHarness {
                name: harness.to_string().into(),
                mark: mark(*harness),
                held: (!facts.can_change && *harness != facts.harness)
                    .then(|| held_reason(*harness).into()),
            })
            .collect(),
        models: choices
            .iter()
            .map(|choice| picker_model(choice, &harnesses))
            .collect(),
        current,
        current_level,
        starred: facts
            .lists
            .starred
            .iter()
            .map(|key| key.clone().into())
            .collect(),
        fast: None,
        footer: facts.footer.clone(),
        empty: Some(
            tr_with(
                "composer-model-empty",
                &[("agent", facts.harness.agent().into())],
            )
            .into(),
        ),
    };
    (data, choices)
}

/// The rail's Harnesses: the installed ones, the Task's always among them.
fn installed(facts: &Facts<'_>) -> Vec<Harness> {
    let mut harnesses: Vec<Harness> = facts
        .lists
        .harnesses
        .iter()
        .map(|listed| listed.harness)
        .collect();
    if !harnesses.contains(&facts.harness) {
        harnesses.insert(0, facts.harness);
    }
    harnesses
}

/// `harness`'s models: the Task's own `claude`'s for its Harness, the
/// daemon's list for the others.
fn models_of<'a>(facts: &'a Facts<'_>, harness: Harness) -> &'a [ModelOption] {
    let listed = facts
        .lists
        .harnesses
        .iter()
        .find(|listed| listed.harness == harness)
        .map_or(&[][..], |listed| listed.models.as_slice());
    if harness == facts.harness && !facts.offered.is_empty() {
        facts.offered
    } else {
        listed
    }
}

/// The level the Task of `facts` runs at on `model`, by its place in the levels
/// the model offers: the Task's, fitted to the model, else the model's default.
fn running_level(facts: &Facts<'_>, model: &ModelOption) -> Option<usize> {
    let levels = offered_levels(model);
    let running = ModelOption::fit_level(
        std::slice::from_ref(model),
        Some(model.value.as_str()),
        facts.level,
    )
    .or(model.default_level)?;
    levels.iter().position(|level| *level == running)
}

/// A model as the picker lists it: Pi's with its provider after the name.
fn picker_model(choice: &Choice, harnesses: &[Harness]) -> PickerModel {
    let model = &choice.model;
    PickerModel {
        key: StarredModels::key(choice.harness, &model.value).into(),
        harness: harnesses
            .iter()
            .position(|harness| *harness == choice.harness)
            .unwrap_or_default(),
        name: shown_name(model).to_owned().into(),
        detail: (choice.harness == Harness::Pi)
            .then(|| {
                model
                    .value
                    .split_once('/')
                    .map(|(provider, _)| provider.to_owned())
            })
            .flatten()
            .map(Into::into),
        levels: offered_levels(model)
            .iter()
            .map(|level| PickerLevel {
                label: ensemblr_ui::labels::thinking_level(*level).into(),
                default: model.default_level == Some(*level),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests;
