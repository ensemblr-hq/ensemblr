//! Repository → Scripts' Automations section (ADR 0250): the command
//! automations the Project's `.ensemblr/settings.toml` declares on its Base
//! branch, one row each, as the Machine that would run them has them
//! (ADR 0276). A row has the switch that turns it on with the command as
//! shown, the whole command in its command box, how often and how long, the
//! state, when it is next due and how its latest run ended, Show log and
//! Run now. The row is also the Project's automation list: there is no
//! second view of it. The daemon decides what may run; Run now is off, with
//! the reason in its tooltip, only so the user sees the refusal coming.

use ensemblr_client::{AutomationRunView, AutomationView};
use ensemblr_core::automation::declaration::{Action, Shown};
use ensemblr_core::automation::interval::Span;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_ui::commands::{command_chip, output_box_tracking};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::pill::{Tone, pill};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{alert, group, marked_row, note, section};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, ScrollHandle, Styled as _, Window, div,
};
use gpui_component::button::Button;
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use super::refused;
use crate::model::automation_machines::Runner;
use crate::model::automations::{LogState, OpenLog, RunNow, compact_span, run_now};
use crate::state::automations::Automations;
use crate::strings::automation_machines::off as off_words;
use crate::strings::automations as words;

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
    /// The section over the page's `state`.
    pub(in super::super) fn new(state: Entity<Automations>, cx: &mut Context<'_, Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self {
            state,
            log_scroll: ScrollHandle::new(),
            log_pinned: false,
        }
    }
}

/// What the page says once over its automation sections, of both kinds: the
/// automation that changed under the user, what the daemon refused and why the
/// checkout couldn't be fetched. `None` while there is nothing to say.
pub(super) fn notices(state: &Automations, cx: &App) -> Option<AnyElement> {
    let mut alerts: Vec<AnyElement> = state
        .changed()
        .map(|changed| {
            alert(
                IconName::TriangleAlert,
                cx.theme().warning,
                words::command_changed_notice(changed.as_str()),
                cx,
            )
        })
        .collect();
    if let Some(failure) = state.failure() {
        alerts.push(refused(failure, cx));
    }
    if let Some(reason) = state.list().and_then(|list| list.fetch_error.as_deref()) {
        alerts.push(alert(
            IconName::TriangleAlert,
            cx.theme().warning,
            words::fetch_error(reason),
            cx,
        ));
    }
    (!alerts.is_empty()).then(|| {
        v_flex()
            .gap_3()
            .children(alerts)
            .probe("automation-notices")
            .into_any_element()
    })
}

impl Render for AutomationsSection {
    /// The section: a row per command automation, then the log panel when a
    /// command's is open. A pickup's run is its record, which the Issue
    /// pickup section shows.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let mut body = v_flex().gap_3();
        let commands: Vec<CommandRow<'_>> = state
            .list()
            .iter()
            .flat_map(|list| &list.automations)
            .filter_map(CommandRow::of)
            .collect();
        let only_pickups = commands.is_empty()
            && state
                .list()
                .is_some_and(|list| !list.automations.is_empty());
        body = body.children(match (state.project(), state.list()) {
            (Some(_), Some(_)) if !commands.is_empty() => Some(self.rows(&commands, cx)),
            (Some(_), Some(_)) => (!only_pickups).then(|| quiet_card(words::EMPTY.get(), cx)),
            _ => Some(quiet_card(words::LOADING.get(), cx)),
        });
        let log = state.log().filter(|open| {
            commands
                .iter()
                .any(|command| command.view.name == open.automation)
        });
        let shown = log.is_some_and(|open| matches!(open.state, LogState::Shown { .. }));
        if shown && !self.log_pinned {
            self.log_scroll.scroll_to_bottom();
        }
        self.log_pinned = shown;
        if let Some(open) = log {
            body = body.child(Self::log_panel(open, &self.log_scroll, cx));
        }
        let whole = if only_pickups {
            div().child(body)
        } else {
            div().child(section(
                words::TITLE.get(),
                Some(words::INTRO.get()),
                body,
                cx,
            ))
        };
        whole.probe("automations-section")
    }
}

/// Draws `text` as the one row of a card, on the inset the section's title and
/// rows share; `cx` reads the theme.
pub(super) fn quiet_card(text: &'static str, cx: &App) -> AnyElement {
    let line = h_flex().px_4().py_2().child(note(text, cx));
    group(vec![line.into_any_element()], cx).into_any_element()
}

/// A command automation and what only a command has: its text and how long a
/// run of it may take.
struct CommandRow<'a> {
    view: &'a AutomationView,
    command: &'a str,
    timeout: Span,
}

impl<'a> CommandRow<'a> {
    /// `view`'s row; `None` for a pickup.
    fn of(view: &'a AutomationView) -> Option<Self> {
        match &view.action {
            Action::Command { command, timeout } => Some(Self {
                view,
                command,
                timeout: *timeout,
            }),
            Action::Pickup { .. } => None,
        }
    }
}

impl AutomationsSection {
    /// The rows of `commands`, in one group.
    fn rows(&self, commands: &[CommandRow<'_>], cx: &Context<'_, Self>) -> AnyElement {
        let now = ensemblr_ui::clock::now_ms(cx);
        let now = i64::try_from(now).unwrap_or(i64::MAX);
        let rows = commands
            .iter()
            .enumerate()
            .map(|(index, command)| self.row(index, command, now, cx))
            .collect();
        group(rows, cx).into_any_element()
    }

    /// One automation's row. While the runner's own list isn't known, the
    /// row shows the texts alone: no state, no run, and its switch off.
    fn row(
        &self,
        index: usize,
        command: &CommandRow<'_>,
        now: i64,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let automation = command.view;
        let name = automation.name;
        let state = self.state.read(cx);
        let known = state.of_runner(cx);
        let switch = self.switch(index, command, known, cx);
        let mut extra = v_flex()
            .gap_2()
            .child(command_chip(
                ("automation-command", index),
                command.command.to_owned(),
                cx,
            ))
            .child(note(facts(command, known, now), cx));
        if known && automation.state == AutomationState::Changed {
            extra = extra.child(note(words::CHANGED_REASON.get(), cx));
        }
        if known {
            extra = extra.child(self.buttons(index, automation, cx));
        }
        let chip = known.then(|| state_chip(automation.state, cx)).flatten();
        marked_row(
            name.to_string(),
            chip,
            None,
            switch,
            Some(extra.into_any_element()),
            true,
            cx,
        )
    }

    /// The row's switch: on while the automation runs, turning it on with
    /// what the row shows of it. Held off, with why in its tooltip, while
    /// nothing can be turned on at the runner.
    fn switch(
        &self,
        index: usize,
        command: &CommandRow<'_>,
        known: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let automation = command.view;
        let name = automation.name;
        let shown = Shown::Command {
            command: command.command.to_owned(),
        };
        let on = known
            && matches!(
                automation.state,
                AutomationState::On | AutomationState::Failing
            );
        let state = self.state.read(cx);
        let off = state.runner().and_then(held_off);
        let disabled = state.pending() || off.is_some();
        let tip = off.unwrap_or_else(|| words::switch_label(name.as_str()));
        let state = self.state.clone();
        div()
            .id(("automation-switch-tip", index))
            .tip(tip)
            .probe(format!("automation-switch-{index}"))
            .child(
                Switch::new(("automation-switch", index))
                    .checked(on)
                    .disabled(disabled)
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

    /// Show log and Run now. Run now is off while nothing may start on the
    /// runner, or the automation is off or changed, or the Project has a run
    /// going; its tooltip says which.
    fn buttons(
        &self,
        index: usize,
        automation: &AutomationView,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let name = automation.name;
        let (enabled, tip) = run_availability(self.state.read(cx), automation);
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
            .disabled(!enabled)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.state.update(cx, |state, cx| state.run_now(name, cx));
            }));
        h_flex()
            .gap_2()
            .children(show)
            .child(
                div()
                    .id(("automation-run-tip", index))
                    .tip(tip)
                    .probe(format!("automation-run-{index}"))
                    .child(run),
            )
            .into_any_element()
    }

    /// The log panel for `open`: the latest run's log in a box that scrolls
    /// with `scroll` and opens at its end, with its truncation said, and the
    /// way out. Its bare lines, the heading included, take the section's
    /// inset. `cx` is the section's context.
    fn log_panel(open: &OpenLog, scroll: &ScrollHandle, cx: &Context<'_, Self>) -> AnyElement {
        let inset = gpui::px(ensemblr_ui::space::CARD);
        let body = match &open.state {
            LogState::Loading => note(words::LOG_LOADING.get(), cx)
                .px(inset)
                .into_any_element(),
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
                .children(truncated.then(|| note(words::LOG_TRUNCATED.get(), cx).px(inset)))
                .into_any_element(),
        };
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .px(inset)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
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

/// Whether Run now may be pressed for `automation`, and what its tooltip says:
/// what the runner lacks or holds it for, else what the automation's state is.
pub(super) fn run_availability(state: &Automations, automation: &AutomationView) -> (bool, String) {
    let availability = state.list().map(|list| run_now(list, automation));
    let refused = state.runner().and_then(|runner| {
        held_off(runner).or_else(|| {
            let held = runner.held.as_ref()?;
            let named = if runner.turned_away.is_empty() {
                &runner.stopping
            } else {
                &runner.turned_away
            };
            Some(words::held(held, &runner.name, named))
        })
    });
    let enabled = refused.is_none() && availability.is_some_and(RunNow::enabled);
    let tip = refused
        .or_else(|| availability.map(|now| words::run_now_tip(now).to_owned()))
        .unwrap_or_default();
    (enabled, tip)
}

/// Why nothing can be turned on at `runner`, in words.
pub(super) fn held_off(runner: &Runner) -> Option<String> {
    runner.off.map(|off| off_words(off, &runner.name))
}

/// How often a command runs and how long a run may take, then, while the
/// runner's state is `known`, when the next run is due and how the latest
/// ended.
fn facts(command: &CommandRow<'_>, known: bool, now: i64) -> String {
    let automation = command.view;
    let mut facts = vec![
        words::every(&automation.every.to_string()),
        words::timeout(&command.timeout.to_string()),
    ];
    if known {
        facts.extend(next_run(automation, now));
        facts.push(automation.latest.as_ref().map_or_else(
            || words::NEVER_RAN.get().to_owned(),
            |run| latest_line(run, now),
        ));
    }
    facts.join(" · ")
}

/// When `automation` is next due, seen from `now`; none while it isn't.
pub(super) fn next_run(automation: &AutomationView, now: i64) -> Option<String> {
    automation
        .next_due_at
        .map(|due| words::next_due(&compact_span(due - now)))
}

/// The chip after a row's name for a state its switch can't show; on and off
/// have none.
pub(super) fn state_chip(state: AutomationState, cx: &App) -> Option<AnyElement> {
    let tone = match state {
        AutomationState::Off | AutomationState::On => return None,
        AutomationState::Changed
        | AutomationState::LinksChanged
        | AutomationState::RepositoryChanged => Tone::Needs,
        AutomationState::Failing => Tone::Failed,
    };
    Some(pill(tone, words::state(state), cx).into_any_element())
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
