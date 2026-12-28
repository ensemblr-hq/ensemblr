//! Text generation (ADR 0147): the model that names chat tabs, on the
//! composer's control and picker with its levels beside the list, Use
//! default to clear it, and under Advanced the user's title instructions.
//! The default it shows comes from `ensemblr_core::text_generation`, the
//! function the daemon picks it with.

use std::cell::RefCell;
use std::rc::Rc;

use ensemblr_core::ThinkingLevel;
use ensemblr_core::catalogue::{Catalogue, ModelEntry};
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::text_generation::default_model;
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::model_picker::{ModelPicker, OnPick, Pick, PickerData, PickerHarness};
use ensemblr_ui::model_trigger::{model_trigger, trigger_label};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::section;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, AppContext as _, Context, DismissEvent, Entity, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{InputEvent, Textarea, TextareaState};
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use serde_json::{Value, json};

use super::super::row::form::{BlurAction, blur_action, current_text};
use super::super::row::{setting_row, setting_row_over};
use super::ModelsPane;
use crate::model::chat::composer::find_model;
use crate::model::settings::panes::GroupId;
use crate::state::config::ConfigModel;
use crate::strings::chat::composer::level as level_word;
use crate::strings::settings_rows as rows;
use crate::strings::settings_rows::text_generation as words;
use crate::strings::setup::harness_name;
use crate::ui::model_picks::{by_harness, mark, picker_model, star};

/// The instructions field's height, in lines: at least, at most.
const ROWS: (usize, usize) = (3, 8);

/// A scene opens the pane with Advanced open.
#[cfg(any(test, feature = "ui-snapshots"))]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct StartAdvanced;

#[cfg(any(test, feature = "ui-snapshots"))]
impl gpui::Global for StartAdvanced {}

/// What the section keeps while the pane shows.
pub(super) struct TextGeneration {
    /// The picker, while open.
    picker: Option<Entity<ModelPicker>>,
    /// Advanced is open.
    pub(super) advanced: bool,
    /// The title instructions as typed.
    instructions: Entity<TextareaState>,
}

impl TextGeneration {
    /// The section's state, built in `window` through `cx`, the field holding
    /// `config`'s instructions: it follows them while the user isn't typing in
    /// it, as they may arrive after it is built, and writes an edit when it loses
    /// the keyboard. It remembers what it last showed, so a field focused but
    /// never edited doesn't save old text over a newer change, and draws again as
    /// the user types, for the count under it. Returns the state and the
    /// subscriptions that keep it so.
    pub(super) fn new(
        config: &Entity<ConfigModel>,
        window: &mut Window,
        cx: &mut Context<'_, ModelsPane>,
    ) -> (Self, Vec<gpui::Subscription>) {
        let text = current_text(config, SettingId::TitleInstructions, cx);
        let shown = Rc::new(RefCell::new(text.clone()));
        let instructions = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder_following(window, cx, || words::PLACEHOLDER)
                .auto_grow(ROWS.0, ROWS.1)
                .default_value(text)
        });
        let edits = cx.subscribe_in(&instructions, window, {
            let (config, shown) = (config.clone(), Rc::clone(&shown));
            move |_, field, event: &InputEvent, window, cx| match event {
                InputEvent::Blur => {
                    let text = field.read(cx).value().to_string();
                    let current = current_text(&config, SettingId::TitleInstructions, cx);
                    let action = blur_action(&text, &shown.borrow(), &current);
                    match action {
                        BlurAction::Commit => {
                            if text != current {
                                let value = (!text.trim().is_empty()).then(|| json!(text));
                                config.update(cx, |config, cx| {
                                    config.set(SettingId::TitleInstructions, value, cx);
                                });
                            }
                            *shown.borrow_mut() = text;
                        }
                        BlurAction::Show(current) => {
                            field.update(cx, |field, cx| {
                                field.set_value(current.clone(), window, cx);
                            });
                            *shown.borrow_mut() = current;
                        }
                        BlurAction::Nothing => {}
                    }
                }
                InputEvent::Change => cx.notify(),
                _ => {}
            }
        });
        let follows = cx.observe_in(config, window, {
            let field = instructions.clone();
            move |_, config, window, cx| {
                let text = current_text(&config, SettingId::TitleInstructions, cx);
                let focused = field.read(cx).focus_handle(cx).is_focused(window);
                if !focused && field.read(cx).value().as_ref() != text {
                    field.update(cx, |field, cx| field.set_value(text.clone(), window, cx));
                    *shown.borrow_mut() = text;
                }
            }
        });
        #[cfg(any(test, feature = "ui-snapshots"))]
        let advanced = cx.has_global::<StartAdvanced>();
        #[cfg(not(any(test, feature = "ui-snapshots")))]
        let advanced = false;
        let state = Self {
            picker: None,
            advanced,
            instructions,
        };
        (state, vec![edits, follows])
    }
}

/// The model set, by id, and its level, from the pane's rows.
fn chosen(pane: &ModelsPane, cx: &App) -> (Option<String>, Option<ThinkingLevel>) {
    let text = |id| {
        pane.form
            .row(id, cx)
            .and_then(|row| row.text().map(str::to_owned))
    };
    let level = text(SettingId::TextGenerationThinkingLevel)
        .as_deref()
        .and_then(ThinkingLevel::from_word);
    (text(SettingId::TextGenerationModel), level)
}

/// The level `entry` runs at, as the daemon picks it: the offered one
/// closest to `level`, or its quickest while none is set; none for a model
/// without levels.
fn running(entry: &ModelEntry, level: Option<ThinkingLevel>) -> Option<ThinkingLevel> {
    match level {
        Some(level) => level.closest_supported(&entry.levels),
        None => entry.levels.first().copied(),
    }
}

impl ModelsPane {
    /// The section: the model's row, then Advanced and, open, the title
    /// instructions.
    pub(super) fn text_generation(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let mut rows_shown = vec![self.text_generation_row(cx), self.advanced_toggle(cx)];
        if self.text_generation.advanced {
            rows_shown.push(self.instructions_row(cx));
        }
        let body = ensemblr_ui::settings_parts::group(rows_shown, cx);
        section(rows::group(GroupId::TextGeneration), None, body, cx).into_any_element()
    }

    /// The model's row: its words with the default, then the control and,
    /// while a model is set, Use default.
    fn text_generation_row(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let Some(row) = self.form.row(SettingId::TextGenerationModel, cx) else {
            return div().into_any_element();
        };
        let catalogue = self
            .config()
            .read(cx)
            .catalogue()
            .cloned()
            .unwrap_or_default();
        let (model, level) = chosen(self, cx);
        let default = default_model(&catalogue);
        let shown = model
            .as_deref()
            .and_then(|id| find_model(&catalogue, Some(id)))
            .or(default);
        let label = match (shown, &model) {
            (Some(entry), _) => {
                trigger_label(&entry.display_name, running(entry, level).map(level_word))
            }
            (None, Some(id)) => id.clone(),
            (None, None) => words::FIRST_LINE.to_string(),
        };
        let description = format!(
            "{} {}",
            rows::description(SettingId::TextGenerationModel).unwrap_or_default(),
            words::default_line(default.map(|entry| entry.display_name.as_str())),
        );
        let reset = (model.is_some() || level.is_some()).then(|| {
            let config = self.config().clone();
            Button::new("text-generation-default")
                .ghost()
                .dense()
                .label(words::USE_DEFAULT)
                .tip(words::USE_DEFAULT_TIP)
                .on_click(move |_, _, cx| {
                    config.update(cx, |config, cx| {
                        config.set(SettingId::TextGenerationModel, None, cx);
                        config.set(SettingId::TextGenerationThinkingLevel, None, cx);
                    });
                })
        });
        let trigger = model_trigger(
            "text-generation-picker-button",
            shown.map(|entry| mark(entry.harness)),
            label,
        )
        .probe("text-generation-picker-button")
        .tip(words::PICK_MODEL);
        let popover = ensemblr_ui::chrome::overlay(Popover::new("text-generation-picker"), cx)
            .anchor(Anchor::TopRight)
            .p_0()
            .trigger(trigger)
            .open(self.text_generation.picker.is_some())
            .on_open_change(cx.listener(|this, open: &bool, window, cx| {
                if *open {
                    this.open_text_generation_picker(window, cx);
                } else if this.text_generation.picker.take().is_some() {
                    cx.notify();
                }
            }))
            .when_some(self.text_generation.picker.clone(), |popover, picker| {
                popover.content(move |_, _, _| picker.clone())
            });
        let control = h_flex()
            .gap_1()
            .children(reset)
            .child(popover)
            .into_any_element();
        setting_row(
            rows::label(SettingId::TextGenerationModel),
            Some(description.into()),
            control,
            &self.form.state(&row, cx),
            cx,
        )
    }

    /// Opens the picker on the catalogue with the model in use, the
    /// keyboard in its search.
    fn open_text_generation_picker(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let config = self.config().clone();
        let catalogue = config.read(cx).catalogue().cloned().unwrap_or_default();
        let (model, level) = chosen(self, cx);
        let shown = model
            .clone()
            .or_else(|| default_model(&catalogue).map(|entry| entry.id.clone()));
        let (data, models) = picker_data(&catalogue, shown.as_deref(), level, &config, cx);
        let on_pick = on_pick(models, config);
        let picker = cx.new(|cx| ModelPicker::new(data, on_pick, window, cx));
        cx.subscribe_in(&picker, window, |this, _, _: &DismissEvent, _, cx| {
            this.text_generation.picker = None;
            cx.notify();
        })
        .detach();
        picker.focus_handle(cx).focus(window, cx);
        self.text_generation.picker = Some(picker);
        cx.notify();
    }

    /// Advanced, a row of its own that opens and closes the instructions.
    fn advanced_toggle(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let open = self.text_generation.advanced;
        h_flex()
            .id("text-generation-advanced")
            .px(px(ensemblr_ui::space::CARD))
            .py_2()
            .gap_1()
            .cursor_pointer()
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .child(
                Icon::new(if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .small(),
            )
            .child(words::ADVANCED)
            .on_click(cx.listener(|this, _, _, cx| {
                this.text_generation.advanced = !this.text_generation.advanced;
                cx.notify();
            }))
            .into_any_element()
    }

    /// The title instructions: the field under the row's words, and the
    /// count once past the limit.
    fn instructions_row(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let Some(row) = self.form.row(SettingId::TitleInstructions, cx) else {
            return div().into_any_element();
        };
        let field = &self.text_generation.instructions;
        let count = field.read(cx).value().chars().count();
        let over = words::over_limit(count).map(|line| {
            div()
                .text_small()
                .text_color(cx.theme().warning)
                .child(line)
        });
        let extra = v_flex()
            .gap_1()
            .pt_2()
            .child(Textarea::new(field).disabled(row.off.is_some()))
            .children(over)
            .into_any_element();
        setting_row_over(
            rows::label(SettingId::TitleInstructions),
            rows::description(SettingId::TitleInstructions).map(SharedString::from),
            div().into_any_element(),
            &self.form.state(&row, cx),
            Some(extra),
            cx,
        )
    }
}

/// What the picker shows: the Harnesses with models and their models in
/// Harness order, `current` checked at `level`.
fn picker_data(
    catalogue: &Catalogue,
    current: Option<&str>,
    level: Option<ThinkingLevel>,
    config: &Entity<ConfigModel>,
    cx: &App,
) -> (PickerData, Vec<ModelEntry>) {
    let (harnesses, models) = by_harness(catalogue);
    let current_at = current.and_then(|id| models.iter().position(|entry| entry.id == id));
    let current_level = current_at.and_then(|at| {
        let entry = models.get(at)?;
        let running = running(entry, level)?;
        entry.levels.iter().position(|offered| *offered == running)
    });
    let data = PickerData {
        harnesses: harnesses
            .iter()
            .map(|harness| PickerHarness {
                name: harness_name(*harness).into(),
                mark: mark(*harness),
                held: None,
            })
            .collect(),
        models: models
            .iter()
            .map(|entry| picker_model(entry, &harnesses))
            .collect(),
        current: current_at,
        current_level,
        starred: config
            .read(cx)
            .strings(SettingId::StarredModels)
            .into_iter()
            .map(SharedString::from)
            .collect(),
        fast: None,
        footer: Vec::new(),
        empty: Some(words::NO_MODELS.into()),
    };
    (data, models)
}

/// What a pick does: a model and its level into config.json, a star into
/// the favorites.
fn on_pick(models: Vec<ModelEntry>, config: Entity<ConfigModel>) -> OnPick {
    Rc::new(move |pick, _, cx| match pick {
        Pick::Model { model, level } => {
            let Some(entry) = models.get(model) else {
                return;
            };
            let level = level.and_then(|at| entry.levels.get(at).copied());
            config.update(cx, |config, cx| {
                config.set(
                    SettingId::TextGenerationModel,
                    Some(Value::String(entry.id.clone())),
                    cx,
                );
                config.set(
                    SettingId::TextGenerationThinkingLevel,
                    level.map(|level| json!(level.word())),
                    cx,
                );
            });
        }
        Pick::Star { model, starred } => {
            if let Some(entry) = models.get(model) {
                star(&config, &entry.id, starred, cx);
            }
        }
        Pick::Footer { .. } | Pick::Fast(_) => {}
    })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use ensemblr_client::settings::ConfigSnapshot;
    use ensemblr_core::HarnessId;
    use ensemblr_core::ThinkingLevel;
    use ensemblr_core::catalogue::ModelEntry;
    use ensemblr_core::config::resolve::{Resolved, Source};
    use ensemblr_core::config::spec::SettingId;
    use gpui::{
        AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext, Window,
    };
    use serde_json::json;

    use super::super::ModelsPane;
    use super::{StartAdvanced, running};
    use crate::model::onboarding::testing::snapshot;
    use crate::state::app::AppState;
    use crate::state::config::ConfigModel;

    /// Returns a snapshot whose title instructions are `text`.
    fn instructed(text: &str) -> ConfigSnapshot {
        let mut snapshot = snapshot(None);
        snapshot.values.push(Resolved {
            id: SettingId::TitleInstructions,
            value: json!(text),
            source: Source::Config,
            locked: false,
        });
        snapshot
    }

    /// Opens the Models pane, Advanced open, over an offline config that
    /// has no snapshot yet, through `cx`. Returns the config, the pane and
    /// the window's context.
    fn pane(
        cx: &mut TestAppContext,
    ) -> (
        Entity<ConfigModel>,
        Entity<ModelsPane>,
        &mut VisualTestContext,
    ) {
        cx.update(|cx| {
            ensemblr_ui::theme::init(cx);
            cx.set_global(StartAdvanced);
        });
        let app = cx.new(|_| AppState::offline());
        let config = cx.new(|cx| ConfigModel::new(app, None, cx));
        let made: Rc<RefCell<Option<Entity<ModelsPane>>>> = Rc::default();
        let (kept, followed) = (Rc::clone(&made), config.clone());
        let (_, cx) = cx.add_window_view(move |window, cx| {
            let pane = cx.new(|cx| ModelsPane::new(followed, window, cx));
            *kept.borrow_mut() = Some(pane.clone());
            gpui::base::Root::new(pane, window, cx)
        });
        let pane = made.borrow().clone().expect("the pane was made");
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        (config, pane, cx)
    }

    /// Focuses `pane`'s instructions field, types `text` into it if given,
    /// and takes the focus away, through `cx`.
    fn edit(pane: &Entity<ModelsPane>, text: Option<&str>, cx: &mut VisualTestContext) {
        let field = cx.update(|_, cx| pane.read(cx).text_generation.instructions.clone());
        cx.update(|window, cx| field.read(cx).focus_handle(cx).focus(window, cx));
        cx.run_until_parked();
        if let Some(text) = text {
            let text = text.to_owned();
            cx.update(|window, cx| {
                field.update(cx, |field, cx| field.set_value(text, window, cx));
            });
        }
        cx.update(Window::blur);
        cx.run_until_parked();
    }

    #[gpui::test]
    fn instructions_that_arrive_late_show_and_survive_a_blur(cx: &mut TestAppContext) {
        let (config, pane, cx) = pane(cx);
        cx.update(|_, cx| {
            config.update(cx, |config, cx| {
                config.receive(instructed("Use British English."), cx);
            });
        });
        cx.run_until_parked();

        edit(&pane, None, cx);

        let (shown, pending) = cx.update(|_, cx| {
            (
                pane.read(cx)
                    .text_generation
                    .instructions
                    .read(cx)
                    .value()
                    .to_string(),
                config
                    .read(cx)
                    .pending(SettingId::TitleInstructions)
                    .is_some(),
            )
        });
        assert_eq!(shown, "Use British English.");
        assert!(!pending, "an untouched field writes nothing");
    }

    #[gpui::test]
    fn restoring_the_old_instructions_before_the_answer_writes_them(cx: &mut TestAppContext) {
        let (config, pane, cx) = pane(cx);
        cx.update(|_, cx| {
            config.update(cx, |config, cx| config.receive(instructed("Old."), cx));
        });
        cx.run_until_parked();

        let written = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| {
                config
                    .read(cx)
                    .pending(SettingId::TitleInstructions)
                    .and_then(|pending| pending.value)
            })
        };
        edit(&pane, Some("New."), cx);
        assert_eq!(written(cx), Some(json!("New.")));
        edit(&pane, Some("Old."), cx);
        assert_eq!(written(cx), Some(json!("Old.")));
    }

    #[gpui::test]
    fn newer_instructions_show_after_a_field_focused_but_not_edited(cx: &mut TestAppContext) {
        let (config, pane, cx) = pane(cx);
        cx.update(|_, cx| {
            config.update(cx, |config, cx| config.receive(instructed("Old."), cx));
        });
        cx.run_until_parked();

        let field = cx.update(|_, cx| pane.read(cx).text_generation.instructions.clone());
        cx.update(|window, cx| field.read(cx).focus_handle(cx).focus(window, cx));
        cx.run_until_parked();
        cx.update(|_, cx| {
            config.update(cx, |config, cx| config.receive(instructed("Newer."), cx));
        });
        cx.run_until_parked();
        cx.update(Window::blur);
        cx.run_until_parked();

        cx.update(|_, cx| {
            assert_eq!(field.read(cx).value().as_ref(), "Newer.");
            assert!(
                config
                    .read(cx)
                    .pending(SettingId::TitleInstructions)
                    .is_none()
            );
        });
    }

    #[test]
    fn a_model_runs_at_the_closest_level_offered_else_its_quickest() {
        let luna = ModelEntry {
            id: "gpt-6-luna".to_owned(),
            harness: HarnessId::Codex,
            provider: "openai".to_owned(),
            display_name: "GPT-6 Luna".to_owned(),
            levels: vec![ThinkingLevel::Low, ThinkingLevel::High],
            default_level: Some(ThinkingLevel::High),
            is_default: false,
            context_window: None,
        };

        assert_eq!(running(&luna, None), Some(ThinkingLevel::Low));
        assert_eq!(
            running(&luna, Some(ThinkingLevel::High)),
            Some(ThinkingLevel::High)
        );
        assert_eq!(
            running(&luna, Some(ThinkingLevel::Max)),
            Some(ThinkingLevel::High)
        );
    }
}
