//! The "Defaults for new Tasks" pane of Settings: the Access level,
//! Approval mode, Grants, model and thinking level a new Task starts with,
//! and whether switching a Task's level or mode makes it the default
//! (ADR 0040). Each change saves at once; one that widens what every new
//! Task can do asks first.

use concierge_client::NewTaskDefaults;
use concierge_core::{AccessLevel, ApprovalMode};
use gpui::{
    AnyElement, App, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, WeakEntity, Window, div,
};
use gpui_component::button::Button;
use gpui_component::radio::{Radio, RadioGroup};
use gpui_component::switch::Switch;
use gpui_component::{
    ActiveTheme as _, Disableable as _, IconName, Sizable as _, WindowExt as _, v_flex,
};

use super::parts::{alert, group, note, row, section};
use crate::model::defaults::models::{THINKING_NOTE, THINKING_ROWS, chosen_level, model_choices};
use crate::model::defaults::{
    APPLIES_TO, APPROVAL_MODES, Confirmation, DefaultsChange, FOLLOW_NOTE, level_rows,
};
use crate::model::grants::{HELD_BACK, LEVELS, grant_items};
use crate::model::status::Connection;
use crate::state::app::NOT_CONNECTED;
use crate::state::defaults::DefaultsModel;
use crate::ui::parts::muted;

/// The pane.
pub(crate) struct DefaultsPane {
    model: Entity<DefaultsModel>,
    _subscriptions: Vec<Subscription>,
}

impl DefaultsPane {
    pub(crate) fn new(model: Entity<DefaultsModel>, cx: &mut Context<'_, Self>) -> Self {
        let subscriptions = vec![cx.observe(&model, |_, _, cx| cx.notify())];
        Self {
            model,
            _subscriptions: subscriptions,
        }
    }

    /// Saves `change`, or first asks about it when it widens.
    fn choose(&self, change: DefaultsChange, window: &mut Window, cx: &mut Context<'_, Self>) {
        let asked = self
            .model
            .update(cx, |model, cx| model.ask(change.clone(), cx));
        if let Some(asked) = asked {
            confirm(asked, self.model.clone(), change, window, cx);
        }
    }

    fn access_section(
        &self,
        defaults: &NewTaskDefaults,
        locked: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let rows = level_rows(defaults, self.model.read(cx).no_sandbox());
        let chosen = rows.iter().position(|row| row.chosen);
        let pane = cx.entity().downgrade();
        let choices = RadioGroup::vertical("default-access")
            .selected_index(chosen)
            .disabled(locked)
            .on_click(move |index, window, cx| {
                let Some(level) = LEVELS.get(*index).copied() else {
                    return;
                };
                choose(&pane, DefaultsChange::Access(level), window, cx);
            })
            .children(rows.into_iter().map(|row| {
                Radio::new(level_id(row.level))
                    .label(row.level.to_string())
                    .disabled(!row.enabled)
                    .child(note(row.note, cx))
            }));
        section(
            "Access level",
            Some("How far a new Task can reach."),
            boxed(choices, cx),
            cx,
        )
    }

    fn approval_section(
        defaults: &NewTaskDefaults,
        locked: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let chosen = APPROVAL_MODES
            .iter()
            .position(|(mode, _)| *mode == defaults.approval_mode);
        let pane = cx.entity().downgrade();
        let choices = RadioGroup::vertical("default-approval")
            .selected_index(chosen)
            .disabled(locked)
            .on_click(move |index, window, cx| {
                let Some((mode, _)) = APPROVAL_MODES.get(*index).copied() else {
                    return;
                };
                choose(&pane, DefaultsChange::Approval(mode), window, cx);
            })
            .children(APPROVAL_MODES.map(|(mode, detail)| {
                Radio::new(approval_id(mode))
                    .label(mode.to_string())
                    .child(note(detail, cx))
            }));
        section(
            "Approval mode",
            Some("Whether a new Task asks before it acts."),
            boxed(choices, cx),
            cx,
        )
    }

    fn grants_section(
        &self,
        defaults: &NewTaskDefaults,
        locked: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let statuses = self.model.read(cx).app().read(cx).grant_statuses();
        let items = grant_items(defaults.access, &defaults.grants, statuses);
        let rows = items
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                let pane = cx.entity().downgrade();
                let grant = item.grant;
                // A Grant the level doesn't permit is off, whatever it was.
                let switch = Switch::new(("default-grant", index))
                    .checked(item.on)
                    .disabled(locked || !item.enabled)
                    .on_click(move |on, window, cx| {
                        choose(&pane, DefaultsChange::Grant(grant, *on), window, cx);
                    });
                row(
                    grant.to_string(),
                    Some(item.note.into()),
                    switch.into_any_element(),
                    None,
                    cx,
                )
            })
            .collect();
        section(
            "Grants",
            Some("What a new Task can reach past its Access level."),
            group(rows, cx),
            cx,
        )
    }

    fn model_section(
        &self,
        defaults: &NewTaskDefaults,
        locked: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let choices = model_choices(defaults, self.model.read(cx).models());
        let values: Vec<Option<String>> =
            choices.rows.iter().map(|row| row.value.clone()).collect();
        let pane = cx.entity().downgrade();
        let radios = RadioGroup::vertical("default-model")
            .selected_index(choices.chosen)
            .disabled(locked)
            .on_click(move |index, window, cx| {
                let Some(value) = values.get(*index).cloned() else {
                    return;
                };
                choose(&pane, DefaultsChange::Model(value), window, cx);
            })
            .children(choices.rows.into_iter().enumerate().map(|(index, row)| {
                Radio::new(("default-model", index))
                    .label(row.label)
                    .children((!row.detail.is_empty()).then(|| note(row.detail, cx)))
            }));
        let body = v_flex()
            .gap_3()
            .children(
                choices
                    .warning
                    .map(|warning| alert(IconName::TriangleAlert, cx.theme().warning, warning, cx)),
            )
            .child(boxed(radios, cx))
            .children(choices.waiting.map(|waiting| note(waiting, cx)));
        section("Model", Some("The model a new Task starts on."), body, cx)
    }

    fn thinking_section(
        defaults: &NewTaskDefaults,
        locked: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let pane = cx.entity().downgrade();
        let radios = RadioGroup::vertical("default-thinking")
            .selected_index(chosen_level(defaults))
            .disabled(locked)
            .on_click(move |index, window, cx| {
                let Some(row) = THINKING_ROWS.get(*index) else {
                    return;
                };
                choose(&pane, DefaultsChange::Thinking(row.level), window, cx);
            })
            .children(THINKING_ROWS.iter().enumerate().map(|(index, row)| {
                Radio::new(("default-thinking", index))
                    .label(row.label)
                    .child(note(row.detail, cx))
            }));
        section(
            "Thinking level",
            Some("How long Claude thinks before it answers in a new Task."),
            v_flex()
                .gap_3()
                .child(boxed(radios, cx))
                .child(note(THINKING_NOTE, cx)),
            cx,
        )
    }

    fn follow_group(
        defaults: &NewTaskDefaults,
        locked: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let pane = cx.entity().downgrade();
        let switch = Switch::new("follow-last-choice")
            .checked(defaults.follow_last_choice)
            .disabled(locked)
            .on_click(move |on, window, cx| {
                choose(&pane, DefaultsChange::Follow(*on), window, cx);
            });
        group(
            vec![row(
                "Follow my last choice",
                Some(FOLLOW_NOTE.into()),
                switch.into_any_element(),
                None,
                cx,
            )],
            cx,
        )
    }

    /// What shows while there are no defaults to show.
    fn waiting(&self, cx: &Context<'_, Self>) -> AnyElement {
        let model = self.model.read(cx);
        if *model.app().read(cx).connection() != Connection::Ready {
            return muted(NOT_CONNECTED, cx).into_any_element();
        }
        match model.load_failed() {
            Some(failed) => v_flex()
                .gap_3()
                .child(alert(
                    IconName::CircleAlert,
                    cx.theme().danger,
                    format!("Couldn't read the defaults: {failed}"),
                    cx,
                ))
                .child(
                    div().child(
                        Button::new("reload-defaults")
                            .small()
                            .outline()
                            .label("Try again")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.update(cx, DefaultsModel::load);
                            })),
                    ),
                )
                .into_any_element(),
            None => muted("Reading the defaults…", cx).into_any_element(),
        }
    }
}

impl Render for DefaultsPane {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let Some(defaults) = model.shown().cloned() else {
            return v_flex().w_full().child(self.waiting(cx));
        };
        let app = model.app().read(cx);
        // The daemon refuses every change while Claude uses the computer:
        // its pointer could make one.
        let held_back = app.new_work_held_back();
        let locked = held_back || *app.connection() != Connection::Ready;
        let refusal = model.refusal().map(str::to_owned);
        let switched = model.note().map(str::to_owned);
        v_flex()
            .w_full()
            .gap_8()
            .text_color(cx.theme().foreground)
            .children(
                held_back
                    .then(|| alert(IconName::Info, cx.theme().muted_foreground, HELD_BACK, cx)),
            )
            .children(
                refusal.map(|refusal| alert(IconName::CircleAlert, cx.theme().danger, refusal, cx)),
            )
            .children(switched.map(|switched| alert(IconName::Info, cx.theme().info, switched, cx)))
            .child(self.access_section(&defaults, locked, cx))
            .child(Self::approval_section(&defaults, locked, cx))
            .child(self.grants_section(&defaults, locked, cx))
            .child(self.model_section(&defaults, locked, cx))
            .child(Self::thinking_section(&defaults, locked, cx))
            .child(
                v_flex()
                    .gap_3()
                    .child(Self::follow_group(&defaults, locked, cx))
                    .child(note(APPLIES_TO, cx)),
            )
    }
}

/// Asks the pane behind `pane` to save `change`.
fn choose(
    pane: &WeakEntity<DefaultsPane>,
    change: DefaultsChange,
    window: &mut Window,
    cx: &mut App,
) {
    let _gone = pane.update(cx, |pane, cx| pane.choose(change, window, cx));
}

/// Asks the user `asked`, and saves `change` when they say yes. Cancel,
/// Escape or clicking away leaves the defaults as they are.
pub(crate) fn confirm(
    asked: Confirmation,
    model: Entity<DefaultsModel>,
    change: DefaultsChange,
    window: &mut Window,
    cx: &mut App,
) {
    window.open_alert_dialog(cx, move |alert, _, _| {
        let model = model.clone();
        let change = change.clone();
        alert
            .confirm()
            .title(asked.title.clone())
            .description(asked.detail)
            .ok_text(asked.confirm.clone())
            .on_ok(move |_, _, cx| {
                let change = change.clone();
                model.update(cx, |model, cx| model.change(change, cx));
                true
            })
    });
}

/// Radio choices in a group's box.
fn boxed(choices: RadioGroup, cx: &App) -> impl IntoElement {
    group(
        vec![div().px_3().py_3().child(choices).into_any_element()],
        cx,
    )
}

const fn level_id(level: AccessLevel) -> &'static str {
    match level {
        AccessLevel::Sandboxed => "default-sandboxed",
        AccessLevel::FolderAccess => "default-folder-access",
        AccessLevel::HomeAccess => "default-home-access",
        AccessLevel::FullAccess => "default-full-access",
    }
}

const fn approval_id(mode: ApprovalMode) -> &'static str {
    match mode {
        ApprovalMode::Ask => "default-ask",
        ApprovalMode::Auto => "default-auto",
    }
}
