//! The "Defaults for new Tasks" pane of Settings: the Access level, Approval
//! mode, Grants, Harness, model and thinking level a new Task starts with,
//! whether switching a Task's level or mode makes it the default (ADR 0040),
//! what the agents in Tasks may start (ADR 0326), and Muse Code's Contributor
//! mode where it's installed. Each change saves at once; one that widens what
//! every new Task can do asks first.

use concierge_client::NewTaskDefaults;
use concierge_core::Harness;
use ensemblr_ui::dialog::{self, Question};
use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, Styled as _, Subscription, WeakEntity, Window, div,
};
use gpui_component::button::ButtonVariant;
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, v_flex};

use super::parts::{Waiting, alert, dimmable_row, group, note, row, section, sections, waiting};
use crate::model::defaults::models::{
    CLAUDE_CODE_DEFAULT, THINKING_ROWS, chosen_level, model_choices,
};
use crate::model::defaults::{
    APPROVAL_MODES, Confirmation, DefaultsChange, FOLLOW_NOTE, MUSE_CONTRIBUTOR_MODES, level_rows,
};
use crate::model::grants::{HELD_BACK, LEVELS, grant_items};
use crate::model::harness::{chosen_among, pick_detail};
use crate::model::status::Connection;
use crate::state::defaults::DefaultsModel;
use crate::words::{msg, tr, tr_with};
use ensemblr_lang::Msg;
use ensemblr_ui::settings_parts::choices::{Choice, Pick, RadioFocus, Radios, picker, radios};

/// What the pane says while it has no defaults to show.
const WAITING: Waiting = Waiting {
    retry: "reload-defaults",
    failed: msg("settings-defaults-waiting-failed"),
    loading: msg("settings-defaults-waiting-loading"),
};

/// What the Harness row says under its label.
const HARNESS_LINE: Msg = msg("settings-defaults-harness-line");

/// What the model section says under its heading.
const MODEL_LINE: Msg = msg("settings-defaults-model-line");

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

    /// The Access level radios for new Tasks.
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
                label: ensemblr_ui::labels::access_level(row.level).into(),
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
            msg("settings-defaults-access-title").get(),
            Some(msg("settings-defaults-access-line").get()),
            body,
            cx,
        )
    }

    /// The Approval mode radios for new Tasks.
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
                label: crate::model::names::approval_mode(*mode).into(),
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
            msg("settings-defaults-approval-title").get(),
            Some(msg("settings-defaults-approval-line").get()),
            body,
            cx,
        )
    }

    /// The Grants switches for new Tasks.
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
                    ensemblr_ui::labels::grant(grant).to_owned(),
                    Some(item.note.into()),
                    switch.into_any_element(),
                    None,
                    item.enabled,
                    cx,
                )
            })
            .collect();
        section(
            msg("settings-defaults-grants-title").get(),
            Some(msg("settings-defaults-grants-line").get()),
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
        let shown = chosen.map_or(CLAUDE_CODE_DEFAULT.get().to_owned(), |row| {
            row.label.clone()
        });
        let line = chosen
            .map(|row| row.detail.clone())
            .filter(|detail| !detail.is_empty())
            .unwrap_or_else(|| tr("settings-defaults-model-fallback").to_owned());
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
                    msg("settings-defaults-model"),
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
            msg("settings-defaults-model-title").get(),
            Some(MODEL_LINE.get()),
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
            msg("settings-defaults-harness"),
            Some(HARNESS_LINE.into()),
            harness_picker.into_any_element(),
            None,
            cx,
        ))
    }

    /// The thinking level row, a picker of the levels.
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
            msg("settings-defaults-thinking"),
            current
                .or(THINKING_ROWS.first())
                .map(|level| SharedString::from(level.detail)),
            level_picker.into_any_element(),
            None,
            cx,
        )
    }

    /// The switch for following the last Access level or mode picked.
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
                msg("settings-defaults-follow"),
                Some(FOLLOW_NOTE.into()),
                switch.into_any_element(),
                None,
                cx,
            )],
            cx,
        )
    }

    /// What a Task's agent may start: a switch for agents on other Harnesses,
    /// and one for the Subagents each installed Harness has itself. Pi has
    /// none, so it has no switch.
    fn agents_section(
        &self,
        defaults: &NewTaskDefaults,
        locked: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let agents = defaults.agents;
        let cross_harness = agents_row(
            "cross-harness",
            (
                tr("settings-defaults-cross-harness").to_owned(),
                tr("settings-defaults-cross-harness-line").to_owned(),
            ),
            (agents.cross_harness, locked),
            DefaultsChange::CrossHarness,
            cx,
        );
        let native = self
            .model
            .read(cx)
            .installed_harnesses()
            .iter()
            .filter_map(|harness| Some((*harness, agents.native.of(*harness)?)))
            .map(|(harness, on)| {
                let named = [("harness", harness.to_string().into())];
                agents_row(
                    native_switch(harness),
                    (
                        tr_with("settings-defaults-native-subagents", &named),
                        tr_with("settings-defaults-native-subagents-line", &named),
                    ),
                    (on, locked),
                    move |on| DefaultsChange::NativeSubagents(harness, on),
                    cx,
                )
            });
        let rows = std::iter::once(cross_harness).chain(native).collect();
        section(
            msg("settings-defaults-agents-title").get(),
            Some(msg("settings-defaults-agents-line").get()),
            group(rows, cx),
            cx,
        )
    }

    /// Whether Muse Code's Tasks follow Muse's own Contributor mode setting
    /// or turn it off, a row with a picker; none unless Muse Code is
    /// installed.
    fn contributor_group(
        &self,
        defaults: &NewTaskDefaults,
        locked: bool,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        if !self
            .model
            .read(cx)
            .installed_harnesses()
            .contains(&Harness::Muse)
        {
            return None;
        }
        let current = defaults.muse_contributor_mode;
        let shown = MUSE_CONTRIBUTOR_MODES
            .iter()
            .find(|(mode, ..)| *mode == current)
            .map_or("", |(_, label, _)| label.get());
        let picks = MUSE_CONTRIBUTOR_MODES
            .iter()
            .map(|(mode, label, line)| Pick {
                label: (*label).into(),
                detail: (*line).into(),
                checked: *mode == current,
            })
            .collect();
        let pane = cx.entity().downgrade();
        let mode_picker = picker(
            "default-contributor-mode",
            shown,
            locked,
            picks,
            move |index, window, cx| {
                if let Some((mode, ..)) = MUSE_CONTRIBUTOR_MODES.get(index) {
                    choose(
                        &pane,
                        DefaultsChange::MuseContributorMode(*mode),
                        window,
                        cx,
                    );
                }
            },
        );
        let rows = vec![row(
            msg("settings-defaults-contributor"),
            Some(msg("settings-defaults-contributor-line").into()),
            mode_picker.into_any_element(),
            None,
            cx,
        )];
        Some(group(rows, cx).into_any_element())
    }
}

impl Render for DefaultsPane {
    /// Draws the Defaults pane from its model into `window`, reading `cx`.
    /// Returns the sections, or the waiting state until the defaults arrive.
    ///
    /// Its controls are locked while the daemon isn't ready, and while Claude
    /// uses the computer: the daemon refuses every change then, since Claude's
    /// pointer could make one.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let Some(defaults) = model.shown().cloned() else {
            return sections().child(waiting(&self.model, &WAITING, cx));
        };
        let app = model.app().read(cx);
        let held_back = app.new_work_held_back();
        let locked = held_back || *app.connection() != Connection::Ready;
        let refusal = model.refusal().map(str::to_owned);
        let switched = model.note().map(str::to_owned);
        sections()
            .text_color(cx.theme().foreground)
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
            .child(self.agents_section(&defaults, locked, cx))
            .children(self.contributor_group(&defaults, locked, cx))
    }
}

/// The id of the switch for the Subagents `harness` has itself.
const fn native_switch(harness: Harness) -> &'static str {
    match harness {
        Harness::ClaudeCode => "native-subagents-claude-code",
        Harness::Codex => "native-subagents-codex",
        Harness::Pi => "native-subagents-pi",
        Harness::Muse => "native-subagents-muse",
    }
}

/// A row about what agents may start: the switch `id` with `label` and
/// `line`, which is `on`, or `locked`, and saves what `change` makes of a
/// click.
fn agents_row(
    id: &'static str,
    (label, line): (String, String),
    (on, locked): (bool, bool),
    change: impl Fn(bool) -> DefaultsChange + 'static,
    cx: &Context<'_, DefaultsPane>,
) -> AnyElement {
    let pane = cx.entity().downgrade();
    let switch = Switch::new(id)
        .checked(on)
        .disabled(locked)
        .on_click(move |on, window, cx| choose(&pane, change(*on), window, cx));
    let switch = div()
        .debug_selector(move || id.to_owned())
        .child(switch)
        .into_any_element();
    row(label, Some(line.into()), switch, None, cx)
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
    dialog::confirm(
        Question {
            title: asked.title.into(),
            description: asked.detail.into(),
            ok: asked.confirm.into(),
            variant: ButtonVariant::Primary,
        },
        move |cx| model.update(cx, |model, cx| model.change(change, cx)),
        window,
        cx,
    );
}
