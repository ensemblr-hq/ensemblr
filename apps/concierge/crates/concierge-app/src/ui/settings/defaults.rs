//! The "Defaults for new Tasks" pane of Settings: the Access level,
//! Approval mode, Grants, Harness, model and thinking level a new Task
//! starts with, and whether switching a Task's level or mode makes it the
//! default (ADR 0040). Each change saves at once; one that widens what
//! every new Task can do asks first.

use concierge_client::NewTaskDefaults;
use concierge_core::Harness;
use gpui::{
    AnyElement, App, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, WeakEntity, Window,
};
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, WindowExt as _, v_flex};

use super::choices::{Choice, Pick, RadioFocus, Radios, picker, radios};
use super::parts::{
    Waiting, alert, dimmable_row, group, note, note_with_code, row, section, waiting,
};
use crate::model::defaults::models::{
    CLAUDE_CODE_DEFAULT, THINKING_NOTE, THINKING_ROWS, chosen_level, model_choices,
};
use crate::model::defaults::{
    APPLIES_TO, APPROVAL_MODES, Confirmation, DefaultsChange, FOLLOW_NOTE, level_rows,
};
use crate::model::grants::{HELD_BACK, LEVELS, grant_items};
use crate::model::harness::{chosen_among, pick_detail};
use crate::model::status::Connection;
use crate::state::defaults::DefaultsModel;

/// What the pane says while it has no defaults to show.
const WAITING: Waiting = Waiting {
    retry: "reload-defaults",
    failed: "Couldn't read the defaults",
    loading: "Reading the defaults…",
};

/// What the Harness row says under its label.
const HARNESS_LINE: &str =
    "The agent a new Task starts on. A Task can switch until its first message.";

/// The pane.
pub(crate) struct DefaultsPane {
    model: Entity<DefaultsModel>,
    /// The Access level radios' one Tab stop.
    access_focus: RadioFocus,
    /// The Approval mode radios' one Tab stop.
    approval_focus: RadioFocus,
    _subscriptions: Vec<Subscription>,
}

impl DefaultsPane {
    pub(crate) fn new(model: Entity<DefaultsModel>, cx: &mut Context<'_, Self>) -> Self {
        let subscriptions = vec![cx.observe(&model, |_, _, cx| cx.notify())];
        Self {
            model,
            access_focus: RadioFocus::new(cx),
            approval_focus: RadioFocus::new(cx),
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
        window: &Window,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let rows = level_rows(defaults, self.model.read(cx).no_sandbox());
        let chosen = rows.iter().position(|row| row.chosen);
        let choices = rows
            .into_iter()
            .map(|row| Choice {
                label: row.level.to_string().into(),
                detail: row.note.into(),
                enabled: row.enabled,
            })
            .collect();
        let pane = cx.entity().downgrade();
        let list = Radios {
            id: "default-access",
            focus: &self.access_focus,
            chosen,
            locked,
        };
        let body = radios(
            list,
            choices,
            move |index, window, cx| {
                if let Some(level) = LEVELS.get(index).copied() {
                    choose(&pane, DefaultsChange::Access(level), window, cx);
                }
            },
            window,
            cx,
        );
        section(
            "Access level",
            Some("How far a new Task can reach."),
            body,
            cx,
        )
    }

    fn approval_section(
        &self,
        defaults: &NewTaskDefaults,
        locked: bool,
        window: &Window,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let chosen = APPROVAL_MODES
            .iter()
            .position(|(mode, _)| *mode == defaults.approval_mode);
        let choices = APPROVAL_MODES
            .iter()
            .map(|(mode, detail)| Choice {
                label: mode.to_string().into(),
                detail: (*detail).into(),
                enabled: true,
            })
            .collect();
        let pane = cx.entity().downgrade();
        let list = Radios {
            id: "default-approval",
            focus: &self.approval_focus,
            chosen,
            locked,
        };
        let body = radios(
            list,
            choices,
            move |index, window, cx| {
                if let Some((mode, _)) = APPROVAL_MODES.get(index).copied() {
                    choose(&pane, DefaultsChange::Approval(mode), window, cx);
                }
            },
            window,
            cx,
        );
        section(
            "Approval mode",
            Some("Whether a new Task asks before it acts."),
            body,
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
        let installed = self.model.read(cx).installed_harnesses().to_vec();
        let harness = chosen_among(defaults.harness, &installed).unwrap_or(Harness::ClaudeCode);
        let items = grant_items(defaults.access, &defaults.grants, statuses, harness);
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
                dimmable_row(
                    grant.to_string(),
                    Some(item.note.into()),
                    switch.into_any_element(),
                    None,
                    item.enabled,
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

    /// The model and the thinking level, a row each with a picker.
    fn model_section(
        &self,
        defaults: &NewTaskDefaults,
        locked: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let choices = model_choices(defaults, self.model.read(cx).models());
        let chosen = choices.rows.get(choices.chosen);
        let shown = chosen.map_or(CLAUDE_CODE_DEFAULT.to_owned(), |row| row.label.clone());
        let line = chosen
            .map(|row| row.detail.clone())
            .filter(|detail| !detail.is_empty())
            .unwrap_or_else(|| "The model a new Task starts on.".to_owned());
        let values: Vec<Option<String>> =
            choices.rows.iter().map(|row| row.value.clone()).collect();
        let picks = choices
            .rows
            .iter()
            .enumerate()
            .map(|(index, row)| Pick {
                label: row.label.clone().into(),
                detail: row.detail.clone().into(),
                checked: index == choices.chosen,
            })
            .collect();
        let pane = cx.entity().downgrade();
        let model_picker = picker(
            "default-model",
            shown,
            locked,
            picks,
            move |index, window, cx| {
                if let Some(value) = values.get(index).cloned() {
                    choose(&pane, DefaultsChange::Model(value), window, cx);
                }
            },
        );
        let rows: Vec<AnyElement> = self
            .harness_row(defaults, locked, cx)
            .into_iter()
            .chain([
                row(
                    "Model",
                    Some(line.into()),
                    model_picker.into_any_element(),
                    choices
                        .waiting
                        .map(|waiting| note(waiting, cx).into_any_element()),
                    cx,
                ),
                Self::thinking_row(defaults, locked, cx),
            ])
            .collect();
        let body = v_flex()
            .gap_3()
            .children(
                choices
                    .warning
                    .map(|warning| alert(IconName::TriangleAlert, cx.theme().warning, warning, cx)),
            )
            .child(group(rows, cx));
        section(
            "Model and thinking level",
            Some(
                "What a new Claude Code Task runs on, and how long it thinks before it answers. \
                 Codex and Pi Tasks start on their own defaults.",
            ),
            body,
            cx,
        )
    }

    /// The Harness a new Task runs on, a row with a picker of the installed
    /// ones; none unless there is a choice.
    fn harness_row(
        &self,
        defaults: &NewTaskDefaults,
        locked: bool,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let installed = self.model.read(cx).installed_harnesses().to_vec();
        if installed.len() < 2 {
            return None;
        }
        let current = chosen_among(defaults.harness, &installed)?;
        let picks = installed
            .iter()
            .map(|harness| Pick {
                label: harness.to_string().into(),
                detail: pick_detail(*harness).into(),
                checked: *harness == current,
            })
            .collect();
        let pane = cx.entity().downgrade();
        let harness_picker = picker(
            "default-harness",
            current.to_string(),
            locked,
            picks,
            move |index, window, cx| {
                if let Some(harness) = installed.get(index).copied() {
                    choose(&pane, DefaultsChange::Harness(harness), window, cx);
                }
            },
        );
        Some(row(
            "Harness",
            Some(HARNESS_LINE.into()),
            harness_picker.into_any_element(),
            None,
            cx,
        ))
    }

    fn thinking_row(
        defaults: &NewTaskDefaults,
        locked: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let chosen = chosen_level(defaults);
        let current = chosen.and_then(|index| THINKING_ROWS.get(index));
        let picks = THINKING_ROWS
            .iter()
            .enumerate()
            .map(|(index, level)| Pick {
                label: level.label.into(),
                detail: level.detail.into(),
                checked: chosen == Some(index),
            })
            .collect();
        let pane = cx.entity().downgrade();
        let level_picker = picker(
            "default-thinking",
            current.map_or(CLAUDE_CODE_DEFAULT, |level| level.label),
            locked,
            picks,
            move |index, window, cx| {
                if let Some(level) = THINKING_ROWS.get(index) {
                    choose(&pane, DefaultsChange::Thinking(level.level), window, cx);
                }
            },
        );
        row(
            "Thinking level",
            current
                .or(THINKING_ROWS.first())
                .map(|level| SharedString::from(level.detail)),
            level_picker.into_any_element(),
            Some(note(THINKING_NOTE, cx).into_any_element()),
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
}

impl Render for DefaultsPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let scope = note_with_code(APPLIES_TO, cx);
        let model = self.model.read(cx);
        let Some(defaults) = model.shown().cloned() else {
            return v_flex().w_full().gap_6().child(scope).child(waiting(
                &self.model,
                &WAITING,
                cx,
            ));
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
            .gap_6()
            .text_color(cx.theme().foreground)
            .child(scope)
            .children(
                held_back
                    .then(|| alert(IconName::Info, cx.theme().muted_foreground, HELD_BACK, cx)),
            )
            .children(
                refusal.map(|refusal| alert(IconName::CircleAlert, cx.theme().danger, refusal, cx)),
            )
            .children(switched.map(|switched| alert(IconName::Info, cx.theme().info, switched, cx)))
            .child(self.access_section(&defaults, locked, window, cx))
            .child(self.approval_section(&defaults, locked, window, cx))
            .child(self.grants_section(&defaults, locked, cx))
            .child(self.model_section(&defaults, locked, cx))
            .child(Self::follow_group(&defaults, locked, cx))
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
