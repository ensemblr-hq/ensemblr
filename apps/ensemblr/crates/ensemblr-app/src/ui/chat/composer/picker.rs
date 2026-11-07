//! The composer's model control and the picker it opens, both shared with
//! Concierge (`ensemblr_ui::model_trigger`, `ensemblr_ui::model_picker`):
//! the Harness's mark, the model and its level on the control; in the
//! picker, Favorites and each Ready Harness, the levels beside the list,
//! and the Workspace's Permission mode in the footer. ⌥P opens it; ⌥T
//! still cycles the level.
//!
//! Once a Session has sent, its Harness is kept (ADR 0088): the other
//! Harnesses stay in the rail, their models shown held with the reason,
//! so the user sees what a new chat could run on.

use std::rc::Rc;

use ensemblr_core::catalogue::{Catalogue, ModelEntry};
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::{HarnessId, ThinkingLevel};
use ensemblr_ui::harness_mark::Mark;
use ensemblr_ui::model_picker::{
    FooterMenu, FooterOption, ModelPicker, OnPick, Pick, PickerData, PickerHarness, PickerLevel,
    PickerModel,
};
use ensemblr_ui::model_trigger::{model_trigger, trigger_label};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, App, AppContext as _, Context, DismissEvent, Entity, Focusable as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, Window, div,
};
use gpui_component::popover::Popover;
use serde_json::Value;

use super::ComposerView;
use crate::command::CommandId;
use crate::command::chat::ChatTabCommand;
use crate::model::chat::composer::pickable;
use crate::state::config::ConfigModel;
use crate::state::prefs::Prefs;
use crate::strings::chat::composer as words;
use crate::strings::repo_settings::{PERMISSION_MODE, permission_mode};
use crate::strings::settings_rows::models::provider;
use crate::strings::setup::harness_name;
use crate::ui::model_picks::kept_level;
use crate::ui::sidebar::nav::tip_with_keys;

impl ComposerView {
    /// The model control in its popover.
    pub(super) fn picker_buttons(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let (model, level) = state.model(cx);
        let entry = state
            .catalogue()
            .and_then(|catalogue| find(catalogue, model.as_deref()));
        let open = self.picker.clone();
        let popover = ensemblr_ui::chrome::overlay(Popover::new("composer-picker"), cx)
            .anchor(Anchor::BottomLeft)
            .offset(self.lift.offset())
            .p_0()
            .child(Self::overlay_probe(true, cx))
            .trigger(
                model_trigger(
                    "composer-picker-button",
                    entry.map(|entry| mark(entry.harness)),
                    label(entry, model.as_deref(), level),
                )
                .tip(
                    tip_with_keys(
                        words::PICK_MODEL,
                        CommandId::ChatTab(ChatTabCommand::ToggleModelPicker),
                    )
                    .rising(),
                )
                .probe("composer-picker-button"),
            )
            .open(open.is_some())
            .on_open_change(cx.listener(|this, open: &bool, window, cx| {
                if *open {
                    this.open_picker(window, cx);
                } else if this.picker.take().is_some() {
                    cx.notify();
                }
            }))
            .when_some(open, |popover, picker| {
                popover.content(move |_, _, _| {
                    div().probe("composer-picker-menu").child(picker.clone())
                })
            });
        div().relative().child(popover).child(self.lift.trigger())
    }

    /// The Harness of the model the picker's button shows, once the
    /// catalogue names it: what a draft tab's heading says it talks to.
    pub(super) fn picked_harness(&self, cx: &App) -> Option<HarnessId> {
        let state = self.state.read(cx);
        let (model, _) = state.model(cx);
        state
            .catalogue()
            .and_then(|catalogue| find(catalogue, model.as_deref()))
            .map(|entry| entry.harness)
    }

    /// Opens the picker on the tab's catalogue, stars and Permission mode,
    /// the keyboard in its search.
    pub(super) fn open_picker(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let catalogue = self.state.read(cx).catalogue().cloned().unwrap_or_default();
        let config = Prefs::get(cx).map(|prefs| prefs.config.clone());
        let (data, models) = self.picker_data(&catalogue, config.as_ref(), cx);
        let on_pick = self.on_pick(models, config);
        let picker = cx.new(|cx| ModelPicker::new(data, on_pick, window, cx));
        cx.subscribe_in(&picker, window, |this, _, _: &DismissEvent, window, cx| {
            this.picker = None;
            this.focus(window, cx);
            cx.notify();
        })
        .detach();
        picker.focus_handle(cx).focus(window, cx);
        self.picker = Some(picker);
        cx.notify();
    }

    /// The picker, while open, for the scenes to drive.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn picker(&self) -> Option<&Entity<ModelPicker>> {
        self.picker.as_ref()
    }

    /// What the picker shows, and the catalogue's models in its order.
    fn picker_data(
        &self,
        catalogue: &Catalogue,
        config: Option<&Entity<ConfigModel>>,
        cx: &App,
    ) -> (PickerData, Vec<ModelEntry>) {
        let state = self.state.read(cx);
        let (current, level) = state.model(cx);
        let current = find(catalogue, current.as_deref()).map(|entry| entry.id.clone());
        let pinned = self.facts.pinned;
        let entries: Vec<&ModelEntry> = catalogue
            .groups
            .iter()
            .flat_map(|group| &group.models)
            .collect();
        let harnesses: Vec<HarnessId> = HarnessId::ALL
            .into_iter()
            .filter(|harness| entries.iter().any(|entry| entry.harness == *harness))
            .collect();
        let models: Vec<ModelEntry> = harnesses
            .iter()
            .flat_map(|harness| {
                entries
                    .iter()
                    .filter(move |entry| entry.harness == *harness)
            })
            .map(|entry| (*entry).clone())
            .collect();
        let current_at = current
            .as_ref()
            .and_then(|id| models.iter().position(|entry| entry.id == *id));
        let current_level = current_at.and_then(|at| {
            let entry = &models[at];
            let running = level.or(entry.default_level)?;
            entry.levels.iter().position(|offered| *offered == running)
        });
        let data = PickerData {
            harnesses: harnesses
                .iter()
                .map(|harness| PickerHarness {
                    name: harness_name(*harness).into(),
                    mark: mark(*harness),
                    held: pinned
                        .filter(|pinned| pinned != harness)
                        .map(|_| words::other_harness(harness_name(*harness)).into()),
                })
                .collect(),
            models: models
                .iter()
                .map(|entry| picker_model(entry, &harnesses))
                .collect(),
            current: current_at,
            current_level,
            starred: config
                .map(|config| config.read(cx).strings(SettingId::StarredModels))
                .unwrap_or_default()
                .into_iter()
                .map(SharedString::from)
                .collect(),
            fast: None,
            footer: self.permission_menu(cx).into_iter().collect(),
            empty: Some(words::NO_MODELS.into()),
        };
        (data, models)
    }

    /// The Workspace's Permission mode, the footer's control.
    fn permission_menu(&self, cx: &App) -> Option<FooterMenu> {
        let state = self.state.read(cx);
        let workspace = state.workspace();
        let mode = state
            .app()
            .read(cx)
            .store()
            .workspaces
            .get(&workspace)?
            .permission_mode;
        Some(FooterMenu {
            heading: PERMISSION_MODE.into(),
            icon: "icons/shield.svg".into(),
            label: permission_mode(mode).0.into(),
            options: PermissionMode::ALL
                .into_iter()
                .map(|offered| {
                    let (label, detail) = permission_mode(offered);
                    FooterOption {
                        label: label.into(),
                        detail: Some(detail.into()),
                        checked: offered == mode,
                        disabled: None,
                    }
                })
                .collect(),
        })
    }

    /// What each pick does: a model through the tab's state, a star into
    /// config.json, a Permission mode for the Workspace.
    fn on_pick(&self, models: Vec<ModelEntry>, config: Option<Entity<ConfigModel>>) -> OnPick {
        let state = self.state.clone();
        let pinned = self.facts.pinned;
        Rc::new(move |pick, window, cx| match pick {
            Pick::Model { model, level } => {
                let Some(entry) = models.get(model).filter(|entry| pickable(entry, pinned)) else {
                    return;
                };
                let running = state.read(cx).model(cx).1;
                let level = level
                    .and_then(|at| entry.levels.get(at).copied())
                    .or_else(|| kept_level(entry, running));
                state.update(cx, |state, cx| state.pick_model(entry, level, cx));
            }
            Pick::Star { model, starred } => {
                if let (Some(entry), Some(config)) = (models.get(model), config.as_ref()) {
                    star(config, &entry.id, starred, cx);
                }
            }
            Pick::Footer { option, .. } => {
                let Some(mode) = PermissionMode::ALL.get(option).copied() else {
                    return;
                };
                let (app, workspace) = {
                    let state = state.read(cx);
                    (state.app().clone(), state.workspace())
                };
                let handle = window.window_handle();
                app.update(cx, |app, cx| {
                    app.set_permission_mode(workspace, Some(mode), Some(handle), cx)
                        .detach();
                });
            }
            Pick::Fast(_) => {}
        })
    }
}

/// Puts `model`'s star in config.json's list, or takes it out.
fn star(config: &Entity<ConfigModel>, model: &str, starred: bool, cx: &mut App) {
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

/// A catalogue entry as the picker lists it: Pi's models with their
/// provider after the name.
fn picker_model(entry: &ModelEntry, harnesses: &[HarnessId]) -> PickerModel {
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
                label: words::level(*level).into(),
                default: entry.default_level == Some(*level),
            })
            .collect(),
    }
}

/// A Harness's mark; the test agent's is the neutral flask.
const fn mark(harness: HarnessId) -> Mark {
    match harness {
        HarnessId::ClaudeCode => Mark::Claude,
        HarnessId::Codex => Mark::Codex,
        HarnessId::Pi => Mark::Pi,
        HarnessId::Fake => Mark::Test,
    }
}

/// The control's label: the model's name, then the level it runs at.
fn label(entry: Option<&ModelEntry>, model: Option<&str>, level: Option<ThinkingLevel>) -> String {
    let Some(entry) = entry else {
        return model.unwrap_or(words::DEFAULT_MODEL).to_owned();
    };
    let running = level
        .filter(|level| entry.levels.contains(level))
        .or(entry.default_level)
        .filter(|_| !entry.levels.is_empty());
    trigger_label(&entry.display_name, running.map(words::level))
}

/// The catalogue's entry for `model`, or its default for `None`.
fn find<'a>(catalogue: &'a Catalogue, model: Option<&str>) -> Option<&'a ModelEntry> {
    catalogue
        .groups
        .iter()
        .flat_map(|group| &group.models)
        .find(|entry| model.map_or(entry.is_default, |model| entry.id == model))
}
