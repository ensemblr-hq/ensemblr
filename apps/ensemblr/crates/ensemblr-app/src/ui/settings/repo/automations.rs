//! Repository → Scripts' Automations section (ADR 0250): the automations
//! the Project's `.ensemblr/settings.toml` declares on its Base branch, one
//! row each. A row has the switch that turns it on with the command as
//! shown, the whole command in its command box, how often and how long, the
//! state, when it is next due and how its latest run ended, Show log and
//! Run now. The row is also the Project's automation list: there is no
//! second view of it. The daemon decides what may run; Run now is off, with
//! the reason in its tooltip, only so the user sees the refusal coming.

use ensemblr_client::{AutomationList, AutomationRunView, AutomationView};
use ensemblr_core::ProjectId;
use ensemblr_core::automation::declaration::Action;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_ui::commands::{command_chip, output_box_tracking};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::pill::{Tone, pill};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{alert, group, note, section};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollHandle, Styled as _, Window, div,
};
use gpui_component::button::Button;
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use super::refused;
use crate::model::automations::{LogState, OpenLog, compact_span, run_now};
use crate::state::app::AppState;
use crate::state::automations::Automations;
use crate::strings::automations as words;
use crate::ui::settings::row::{RowState, setting_row_over};

#[cfg(test)]
mod tests;

/// The section.
pub(in super::super) struct AutomationsSection {
    state: Entity<Automations>,
    /// The open log's scroll position, which opens at the log's end.
    log_scroll: ScrollHandle,
    /// The open log was already sent to its end.
    log_pinned: bool,
}

impl AutomationsSection {
    /// The section for `project`, reading its automations at once.
    pub(in super::super) fn new(
        app: Entity<AppState>,
        project: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let state = cx.new(|cx| Automations::new(app, project, cx));
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self {
            state,
            log_scroll: ScrollHandle::new(),
            log_pinned: false,
        }
    }
}

impl Render for AutomationsSection {
    /// The section: its notices and refusals, then a row per automation,
    /// then the log panel when one is open.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let mut body = v_flex().gap_3();
        if let Some(changed) = state.changed() {
            body = body.child(alert(
                IconName::TriangleAlert,
                cx.theme().warning,
                words::command_changed_notice(changed.as_str()),
                cx,
            ));
        }
        if let Some(failure) = state.failure() {
            body = body.child(refused(failure, cx));
        }
        if let Some(reason) = state.list().and_then(|list| list.fetch_error.as_deref()) {
            body = body.child(alert(
                IconName::TriangleAlert,
                cx.theme().warning,
                words::fetch_error(reason),
                cx,
            ));
        }
        body = body.child(match (state.project(), state.list()) {
            (Some(_), Some(list)) if !list.automations.is_empty() => {
                self.rows(list, state.pending(), cx)
            }
            (Some(_), Some(_)) => quiet_card(words::EMPTY.get(), cx),
            _ => quiet_card(words::LOADING.get(), cx),
        });
        let shown = state
            .log()
            .is_some_and(|open| matches!(open.state, LogState::Shown { .. }));
        if shown && !self.log_pinned {
            self.log_scroll.scroll_to_bottom();
        }
        self.log_pinned = shown;
        if let Some(open) = state.log() {
            body = body.child(Self::log_panel(open, &self.log_scroll, cx));
        }
        div()
            .child(section(
                words::TITLE.get(),
                Some(words::INTRO.get()),
                body,
                cx,
            ))
            .probe("automations-section")
    }
}

/// Draws `text` as the one row of a card, on the inset the section's title and
/// rows share; `cx` reads the theme.
fn quiet_card(text: &'static str, cx: &App) -> AnyElement {
    let line = h_flex().px_4().py_2().child(note(text, cx));
    group(vec![line.into_any_element()], cx).into_any_element()
}

impl AutomationsSection {
    /// The rows of `list`, in one group.
    fn rows(&self, list: &AutomationList, pending: bool, cx: &Context<'_, Self>) -> AnyElement {
        let now = ensemblr_ui::clock::now_ms(cx);
        let now = i64::try_from(now).unwrap_or(i64::MAX);
        let rows = list
            .automations
            .iter()
            .enumerate()
            .map(|(index, automation)| self.row(index, list, automation, pending, now, cx))
            .collect();
        group(rows, cx).into_any_element()
    }

    /// One automation's row.
    fn row(
        &self,
        index: usize,
        list: &AutomationList,
        automation: &AutomationView,
        pending: bool,
        now: i64,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let name = automation.name;
        let switch = self.switch(index, automation, pending);
        let mut extra = v_flex()
            .gap_2()
            .child(shown(index, automation, cx))
            .child(facts(automation, cx));
        if automation.state == AutomationState::Changed {
            extra = extra.child(note(words::CHANGED_REASON.get(), cx));
        }
        extra = extra
            .children(runs(automation, now, cx))
            .child(Self::buttons(index, list, automation, cx));
        let state = RowState {
            pending: false,
            ..RowState::default()
        };
        setting_row_over(
            name.to_string(),
            None,
            switch,
            &state,
            Some(extra.into_any_element()),
            cx,
        )
    }

    /// The row's switch: on while the automation runs, turning it on with
    /// what the row shows of it.
    fn switch(&self, index: usize, automation: &AutomationView, pending: bool) -> AnyElement {
        let (name, shown) = (automation.name, automation.action.shown());
        let on = matches!(
            automation.state,
            AutomationState::On | AutomationState::Failing
        );
        let state = self.state.clone();
        div()
            .id(("automation-switch-tip", index))
            .tip(words::switch_label(name.as_str()))
            .child(
                Switch::new(("automation-switch", index))
                    .checked(on)
                    .disabled(pending)
                    .on_click(move |checked: &bool, _, cx| {
                        let shown = shown.clone();
                        state.update(cx, |state, cx| {
                            if *checked {
                                state.enable(name, shown, cx);
                            } else {
                                state.disable(name, cx);
                            }
                        });
                    }),
            )
            .into_any_element()
    }

    /// Show log and Run now. Run now is off while the automation is off or
    /// changed or the Project has a run going; its tooltip says which.
    fn buttons(
        index: usize,
        list: &AutomationList,
        automation: &AutomationView,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let name = automation.name;
        let availability = run_now(list, automation);
        let show = automation.latest.is_some().then(|| {
            Button::new(("automation-log", index))
                .dense()
                .outline()
                .icon(IconName::FileText)
                .label(words::SHOW_LOG)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.update(cx, |state, cx| state.show_log(name, cx));
                }))
        });
        let run = Button::new(("automation-run", index))
            .dense()
            .outline()
            .icon(IconName::Play)
            .label(words::RUN_NOW)
            .disabled(!availability.enabled())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.state.update(cx, |state, cx| state.run_now(name, cx));
            }));
        h_flex()
            .gap_2()
            .children(show)
            .child(
                div()
                    .id(("automation-run-tip", index))
                    .tip(words::run_now_tip(availability))
                    .probe(format!("automation-run-{index}"))
                    .child(run),
            )
            .into_any_element()
    }

    /// The log panel: the latest run's log in a scrolling box that opens at
    /// its end, with its truncation said, and the way out.
    fn log_panel(open: &OpenLog, scroll: &ScrollHandle, cx: &Context<'_, Self>) -> AnyElement {
        let body = match &open.state {
            LogState::Loading => note(words::LOG_LOADING.get(), cx).into_any_element(),
            LogState::Failed(reason) => refused(reason, cx),
            LogState::Shown { text, truncated } => v_flex()
                .gap_2()
                .child(output_box_tracking(
                    "automation-log-text",
                    text.lines().map(str::to_owned),
                    words::LOG_EMPTY.get(),
                    Some(scroll),
                    cx,
                ))
                .children(truncated.then(|| note(words::LOG_TRUNCATED.get(), cx)))
                .into_any_element(),
        };
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .justify_between()
                    .child(
                        div()
                            .text_body()
                            .child(words::log_title(open.automation.as_str())),
                    )
                    .child(
                        Button::new("automation-log-close")
                            .dense()
                            .outline()
                            .label(words::LOG_CLOSE)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.update(cx, Automations::close_log);
                            })),
                    ),
            )
            .child(body)
            .into_any_element()
    }
}

/// What the switch approves, in full: a command in its box, or a pickup's
/// ready marker and prompt.
fn shown(index: usize, automation: &AutomationView, cx: &App) -> AnyElement {
    match &automation.action {
        Action::Command { command, .. } => {
            command_chip(("automation-command", index), command.clone(), cx).into_any_element()
        }
        Action::Pickup { issues, prompt, .. } => v_flex()
            .gap_1()
            .child(note(issues.clone(), cx))
            .child(note(prompt.clone(), cx))
            .into_any_element(),
    }
}

/// An automation's state chip, how often it fires and how long a command's
/// run may take.
fn facts(automation: &AutomationView, cx: &App) -> AnyElement {
    h_flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(pill(
            tone(automation.state),
            words::state(automation.state),
            cx,
        ))
        .child(note(words::every(&automation.every.to_string()), cx))
        .children(match &automation.action {
            Action::Command { timeout, .. } => Some(note(words::timeout(&timeout.to_string()), cx)),
            Action::Pickup { .. } => None,
        })
        .into_any_element()
}

/// The chip's tone for `state`.
const fn tone(state: AutomationState) -> Tone {
    match state {
        AutomationState::Off => Tone::Neutral,
        AutomationState::On => Tone::Finished,
        AutomationState::Changed => Tone::Needs,
        AutomationState::Failing => Tone::Failed,
    }
}

/// When the next run is due and how the latest ended, each on a line of
/// its own; the line of a run that never was says so.
fn runs(automation: &AutomationView, now: i64, cx: &App) -> Vec<AnyElement> {
    let next = automation
        .next_due_at
        .map(|due| note(words::next_due(&compact_span(due - now)), cx).into_any_element());
    let latest = match &automation.latest {
        Some(run) => note(latest_line(run, now), cx),
        None => note(words::NEVER_RAN.get(), cx),
    };
    next.into_iter()
        .chain([latest.into_any_element()])
        .collect()
}

/// The latest run in one line: its outcome, how long ago, its exit code.
fn latest_line(run: &AutomationRunView, now: i64) -> String {
    let at = run.ended_at.or(run.started_at).unwrap_or(run.queued_at);
    words::latest_run(
        words::outcome(run.outcome),
        &compact_span(now - at),
        run.exit_code,
    )
}
