//! The runs dialog of an automation: every run that is kept, by day. A
//! pickup's says what it started and left out, a command's its outcome, its
//! length and its log; pickup runs in a row that found nothing are one line.

use std::collections::BTreeSet;

use chrono::{DateTime, Local, NaiveDate, NaiveDateTime};

use ensemblr_client::{
    AutomationRunView, PickedUp, PickedUpState, PickupIssue, PickupReport, RunOutcome,
    StartProblem, WorkspaceSummary,
};
use ensemblr_core::{AutomationName, AutomationRunId, Lifecycle, WorkspaceId};
use ensemblr_ui::commands::output_box_tracking;
use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{alert, disclosure, note};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _,
    Render, ScrollHandle, SharedString, Styled as _, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::link::Link;
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use crate::model::automations::LogState;
use crate::model::automations::runs::{Day, Entry, LeftGroup, Why, began, days, left_groups};
use crate::model::automations::status::begun;
use crate::state::automations::{Automations, RunsState};
use crate::state::repo_settings::RepoSettings;
use crate::strings::automations as words;
use crate::strings::automations_page as page_words;
use crate::strings::failures;
use crate::strings::pickup as pickup_words;

const IDENTIFIER_WIDTH: f32 = 72.;

/// The column a run's time stands in.
const TIME_WIDTH: f32 = 128.;

/// Opens the runs dialog of `name` over `window`; the runs are read, and a
/// command's latest log.
pub(super) fn open(
    settings: &Entity<RepoSettings>,
    automations: &Entity<Automations>,
    name: AutomationName,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Runs> {
    let command = automations
        .read(cx)
        .list()
        .and_then(|list| list.automations.iter().find(|view| view.name == name))
        .is_some_and(|view| view.pickup.is_none() && view.latest.is_some());
    automations.update(cx, |state, cx| {
        state.show_runs(name, cx);
        if command {
            state.show_log(name, cx);
        }
    });
    let (settings, automations) = (settings.clone(), automations.clone());
    let view = cx.new(|cx| Runs::new(settings, automations, name, cx));
    dialog::open(Size::Large, &view, window, cx);
    view
}

/// The runs dialog.
pub(super) struct Runs {
    settings: Entity<RepoSettings>,
    automations: Entity<Automations>,
    name: AutomationName,
    /// The runs whose left out issues are shown.
    unfolded: BTreeSet<AutomationRunId>,
    log_scroll: ScrollHandle,
    log_pinned: bool,
}

/// The open log and the run it belongs to.
struct OpenRunLog {
    run: AutomationRunId,
    element: Option<AnyElement>,
}

impl Runs {
    /// The dialog of `name`, redrawn as `automations` change.
    fn new(
        settings: Entity<RepoSettings>,
        automations: Entity<Automations>,
        name: AutomationName,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        cx.observe(&automations, |_, _, cx| cx.notify()).detach();
        Self {
            settings,
            automations,
            name,
            unfolded: BTreeSet::new(),
            log_scroll: ScrollHandle::new(),
            log_pinned: false,
        }
    }

    /// Where the list of this automation's runs stands.
    fn listed(&self, cx: &App) -> RunsState {
        self.automations
            .read(cx)
            .runs()
            .filter(|open| open.automation == self.name)
            .map_or(RunsState::Reading, |open| open.state.clone())
    }

    /// The kept runs by day, the open log under its run.
    fn history(&mut self, runs: &[AutomationRunView], cx: &mut Context<'_, Self>) -> gpui::Div {
        let log_of = self.automations.read(cx).log_of();
        let element = self.log(cx);
        let mut log = log_of
            .or_else(|| runs.first().map(|run| run.id))
            .map(|run| OpenRunLog { run, element });
        let today = local(i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX))
            .map(|now| now.date());
        v_flex()
            .gap_4()
            .children(
                days(runs, &Local)
                    .iter()
                    .enumerate()
                    .map(|(at, day)| self.day(at, day, today, &mut log, cx)),
            )
            .child(note(page_words::RUNS_KEPT.get(), cx))
    }

    /// One day's heading and lines.
    fn day(
        &self,
        day_at: usize,
        day: &Day<'_>,
        today: Option<NaiveDate>,
        log: &mut Option<OpenRunLog>,
        cx: &mut Context<'_, Self>,
    ) -> gpui::Div {
        v_flex()
            .gap_2()
            .child(subheading(heading(day.date, today)))
            .children(day.entries.iter().enumerate().map(|(at, entry)| {
                let at = day_at * 1000 + at;
                match entry {
                    Entry::Run(run) => timed(clock_of(began(run)), self.run(at, run, log, cx), cx),
                    Entry::Empty {
                        newest,
                        oldest,
                        count,
                    } => timed(
                        page_words::runs_span(&clock_of(*oldest), &clock_of(*newest)),
                        note(page_words::runs_empty(*count), cx).into_any_element(),
                        cx,
                    ),
                }
            }))
    }

    /// What one run did.
    fn run(
        &self,
        at: usize,
        run: &AutomationRunView,
        log: &mut Option<OpenRunLog>,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let line = v_flex()
            .gap_2()
            .child(div().text_body().child(SharedString::from(said(run))));
        match &run.pickup {
            Some(report) => line
                .children(self.started(at, report, cx))
                .children(self.left_out(run.id, at, report, cx))
                .children(
                    report
                        .notices
                        .iter()
                        .map(|notice| note(pickup_words::run_notice(notice), cx)),
                )
                .into_any_element(),
            None => line
                .child(self.command_log(at, run.id, log, cx))
                .into_any_element(),
        }
    }

    /// A command run's log when it is the open one, else the button that
    /// opens it.
    fn command_log(
        &self,
        at: usize,
        run: AutomationRunId,
        log: &mut Option<OpenRunLog>,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        if let Some(open) = log.as_mut().filter(|open| open.run == run)
            && let Some(element) = open.element.take()
        {
            return element;
        }
        let (automations, name) = (self.automations.clone(), self.name);
        h_flex()
            .child(
                Button::new(("automation-run-log", at))
                    .dense()
                    .outline()
                    .label(page_words::RUNS_LOG.get())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.log_pinned = false;
                        automations.update(cx, |state, cx| state.show_run_log(name, run, cx));
                    })),
            )
            .into_any_element()
    }

    /// What the run started; nothing when that is none.
    fn started(
        &self,
        run_at: usize,
        report: &PickupReport,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        (!report.started.is_empty()).then(|| {
            v_flex()
                .gap_1()
                .children(
                    report
                        .started
                        .iter()
                        .enumerate()
                        .map(|(at, picked)| self.started_line(run_at * 100 + at, picked, cx)),
                )
                .into_any_element()
        })
    }

    /// The issues the run left out behind their disclosure; nothing when there
    /// are none.
    fn left_out(
        &self,
        run: AutomationRunId,
        at: usize,
        report: &PickupReport,
        cx: &mut Context<'_, Self>,
    ) -> Option<AnyElement> {
        let count = report.left_out.len() + usize::try_from(report.more_left_out).unwrap_or(0);
        let open = self.unfolded.contains(&run);
        (count > 0).then(|| {
            let toggle = disclosure(
                ("automation-left-toggle", at),
                open,
                page_words::runs_left_out(count),
                cx,
            )
            .probe(format!("automation-left-{at}"))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.unfolded.remove(&run) {
                    this.unfolded.insert(run);
                }
                cx.notify();
            }));
            v_flex()
                .items_start()
                .gap_2()
                .child(toggle)
                .children(open.then(|| reasons(at, report, cx)))
                .into_any_element()
        })
    }

    /// One started issue: its link, its Workspace and what went wrong.
    fn started_line(&self, at: usize, picked: &PickedUp, cx: &Context<'_, Self>) -> AnyElement {
        let fared = match &picked.state {
            PickedUpState::Started => None,
            PickedUpState::Starting => Some(pickup_words::STARTING.get().to_owned()),
            PickedUpState::NotStarted {
                why: StartProblem::Failed { failure },
            } => Some(pickup_words::not_started(&failures::refused(failure))),
            PickedUpState::NotStarted {
                why: StartProblem::Interrupted,
            } => Some(pickup_words::INTERRUPTED.get().to_owned()),
        };
        h_flex()
            .flex_wrap()
            .items_center()
            .gap_x_3()
            .child(div().min_w(gpui::px(IDENTIFIER_WIDTH)).child(identifier(
                "automation-started",
                at,
                &picked.issue,
            )))
            .child(self.workspace(at, picked.workspace, cx))
            .children(fared.map(|fared| note(fared, cx)))
            .into_any_element()
    }

    /// The Workspace `id`: a button while it is live, else its name in words.
    ///
    /// # Arguments
    ///
    /// * `at` - Makes the button's id.
    /// * `id` - The Workspace.
    /// * `cx` - The dialog's context.
    ///
    /// # Returns
    ///
    /// The element.
    fn workspace(&self, at: usize, id: WorkspaceId, cx: &Context<'_, Self>) -> AnyElement {
        let app = self.settings.read(cx).app().clone();
        let line: SharedString = match Named::of(self.automations.read(cx).workspace(id, cx)) {
            Named::Opens(name) => {
                return Button::new(("automation-workspace", at))
                    .dense()
                    .ghost()
                    .label(SharedString::from(name))
                    .on_click(move |_, window, cx| {
                        dialog::dismiss(window, cx);
                        app.update(cx, |app, cx| app.select(id, cx));
                    })
                    .into_any_element();
            }
            Named::Archived(name) => pickup_words::archived(&name).into(),
            Named::Gone => pickup_words::GONE.get().into(),
        };
        div().px_2().child(note(line, cx)).into_any_element()
    }

    /// The command's log.
    fn log(&mut self, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        let open = self.automations.read(cx).log()?.clone();
        if open.automation != self.name {
            return None;
        }
        let shown = matches!(open.state, LogState::Shown { .. });
        if shown && !self.log_pinned {
            self.log_scroll.scroll_to_bottom();
        }
        self.log_pinned = shown;
        Some(match &open.state {
            LogState::Loading => note(words::LOG_LOADING.get(), cx).into_any_element(),
            LogState::Failed(reason) => {
                alert(IconName::CircleX, cx.theme().danger, reason.clone(), cx)
            }
            LogState::Shown { text, truncated } => v_flex()
                .gap_2()
                .child(output_box_tracking(
                    "automation-log-text",
                    text.lines().map(str::to_owned),
                    words::LOG_EMPTY.get(),
                    Some(&self.log_scroll),
                    cx,
                ))
                .children(truncated.then(|| note(words::LOG_TRUNCATED.get(), cx)))
                .into_any_element(),
        })
    }
}

impl Render for Runs {
    /// The runs, by day, or why there are none.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let body = v_flex().gap_3().probe("automation-runs");
        match self.listed(cx) {
            RunsState::Reading => body.child(note(page_words::RUNS_READING.get(), cx)),
            RunsState::Failed(why) => {
                body.child(alert(IconName::CircleX, cx.theme().danger, why, cx))
            }
            RunsState::Shown(runs) if runs.is_empty() => {
                body.child(note(words::NEVER_RAN.get(), cx))
            }
            RunsState::Shown(runs) => body.child(self.history(&runs, cx)),
        }
    }
}

impl Dialog for Runs {
    /// The automation's name.
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(page_words::runs_title(self.name.as_str()).into())
    }

    /// Close: there is nothing to confirm.
    fn decline(&self, _cx: &Context<'_, Self>) -> SharedString {
        words::LOG_CLOSE.get().into()
    }

    /// Lets go of what was read for the dialog.
    fn dismissed(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        self.automations.update(cx, |state, cx| {
            state.close_log(cx);
            state.close_runs(cx);
        });
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Named {
    Opens(String),
    Archived(String),
    Gone,
}

impl Named {
    /// How the Workspace of `summary` is named; `None` when it is gone.
    fn of(summary: Option<&WorkspaceSummary>) -> Self {
        summary.map_or(Self::Gone, |summary| {
            let name = summary.name.as_str().to_owned();
            match summary.lifecycle {
                Lifecycle::Live => Self::Opens(name),
                Lifecycle::Archived => Self::Archived(name),
            }
        })
    }
}

/// The line that says what `run` did. A pickup run that ended without
/// succeeding says that before how many issues it had started by then.
///
/// # Arguments
///
/// * `run` - The run.
///
/// # Returns
///
/// The line, in words.
fn said(run: &AutomationRunView) -> String {
    let reason = run.reason.as_deref().map(pickup_words::run_reason);
    if let Some(report) = &run.pickup {
        if !report.started.is_empty() {
            let started = page_words::runs_started(begun(report), report.started.len());
            if !run.outcome.ended() || run.outcome == RunOutcome::Succeeded {
                return started;
            }
            let outcome = words::outcome(run.outcome);
            let ended = reason.map_or_else(
                || outcome.to_owned(),
                |reason| page_words::runs_ended(outcome, &reason),
            );
            return [ended, started].join(" · ");
        }
        if run.outcome == RunOutcome::Succeeded {
            return reason.unwrap_or_else(|| pickup_words::NONE_READY.get().to_owned());
        }
        if !run.outcome.ended() {
            return pickup_words::LOOKING.get().to_owned();
        }
    }
    let outcome = words::outcome(run.outcome);
    if let Some(reason) = reason {
        return page_words::runs_ended(outcome, &reason);
    }
    let took = run
        .ended_at
        .zip(run.started_at)
        .map(|(ended, started)| page_words::took(ended - started));
    std::iter::once(outcome.to_owned())
        .chain(took)
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The wall clock of this computer at `ms` milliseconds since the Unix epoch.
fn local(ms: i64) -> Option<NaiveDateTime> {
    DateTime::from_timestamp_millis(ms).map(|at| at.with_timezone(&Local).naive_local())
}

/// The time of day at `ms`, as the system writes it.
fn clock_of(ms: i64) -> String {
    local(ms).map(ensemblr_ui::clock::time).unwrap_or_default()
}

/// What heads the runs of `date`.
fn heading(date: NaiveDate, today: Option<NaiveDate>) -> SharedString {
    if today == Some(date) {
        page_words::TODAY.get().into()
    } else if today.and_then(|today| today.pred_opt()) == Some(date) {
        page_words::YESTERDAY.get().into()
    } else {
        ensemblr_ui::clock::date(date).into()
    }
}

/// One line of a day: when, then what.
fn timed(when: String, what: AnyElement, cx: &App) -> AnyElement {
    h_flex()
        .items_start()
        .gap_3()
        .child(note(when, cx).w(gpui::px(TIME_WIDTH)).flex_none())
        .child(div().flex_1().min_w_0().child(what))
        .into_any_element()
}

/// A heading over a day.
fn subheading(text: SharedString) -> gpui::Div {
    div()
        .text_small()
        .font_weight(FontWeight::MEDIUM)
        .child(text)
}

/// The link to `issue`, at the size of the Workspace name beside it.
///
/// `prefix` and `at` make the element's id.
fn identifier(prefix: &'static str, at: usize, issue: &PickupIssue) -> Link {
    Link::new((prefix, at))
        .text_small()
        .href(issue.url.clone())
        .child(issue.identifier.clone())
}

/// The issues the run left out, by reason, and how many more there are.
fn reasons(run_at: usize, report: &PickupReport, cx: &App) -> gpui::Div {
    let more = report.more_left_out;
    v_flex()
        .gap_2()
        .children(
            left_groups(&report.left_out)
                .iter()
                .enumerate()
                .map(|(at, group)| reason_line(run_at * 100 + at, group, cx)),
        )
        .children((more > 0).then(|| note(pickup_words::more_left_out(more), cx)))
}

/// One reason and the issues left out for it.
fn reason_line(group_at: usize, group: &LeftGroup<'_>, cx: &App) -> AnyElement {
    let reason = match &group.why {
        Why::Taken => pickup_words::TAKEN.get().to_owned(),
        Why::OverLimit => pickup_words::OVER_LIMIT.get().to_owned(),
        Why::NotCreated(failure) => pickup_words::not_created(&failures::refused(failure)),
        Why::Interrupted => pickup_words::INTERRUPTED.get().to_owned(),
    };
    let issues =
        h_flex()
            .flex_wrap()
            .items_center()
            .gap_x_2()
            .children(
                group.issues.iter().enumerate().map(|(at, issue)| {
                    identifier("automation-left-out", group_at * 1000 + at, issue)
                }),
            )
            .children((group.more > 0).then(|| note(pickup_words::more(group.more), cx)));
    v_flex()
        .child(note(reason, cx))
        .child(issues)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{
        AutomationRunView, PickedUp, PickedUpState, PickupIssue, PickupReport, RunOutcome,
    };
    use ensemblr_core::automation::interval::Cause;
    use ensemblr_core::integrations::IssueSource;
    use ensemblr_core::{AutomationRunId, Lifecycle, SessionId, WorkspaceId};

    use super::{Named, said};
    use crate::model::automations::testing::name;
    use crate::model::workspaces::testing::workspace;
    use crate::strings::automations as words;
    use crate::strings::automations_page as page_words;

    /// A pickup run in `outcome` that started one issue.
    fn started_one(outcome: RunOutcome) -> AutomationRunView {
        let picked = PickedUp {
            issue: PickupIssue {
                source: IssueSource::Linear,
                identifier: "WEB-1".to_owned(),
                url: "https://linear.app/acme/issue/WEB-1".to_owned(),
            },
            workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(1)),
            session: SessionId::from_uuid(uuid::Uuid::from_u128(2)),
            state: PickedUpState::Started,
        };
        AutomationRunView {
            id: AutomationRunId::from_uuid(uuid::Uuid::from_u128(1)),
            automation: name("implement"),
            cause: Cause::Interval,
            outcome,
            queued_at: 1,
            started_at: Some(2),
            ended_at: Some(3),
            exit_code: None,
            reason: None,
            pickup: Some(PickupReport {
                marker: "Ready for agent".to_owned(),
                started: vec![picked],
                left_out: Vec::new(),
                more_left_out: 0,
                notices: Vec::new(),
            }),
        }
    }

    #[test]
    fn a_run_that_did_not_succeed_says_so_before_what_it_started() {
        let count = page_words::runs_started(1, 1);
        for outcome in [
            RunOutcome::Failed,
            RunOutcome::TimedOut,
            RunOutcome::Cancelled,
        ] {
            assert_eq!(
                said(&started_one(outcome)),
                format!("{} · {count}", words::outcome(outcome))
            );
        }
        for outcome in [RunOutcome::Succeeded, RunOutcome::Running] {
            assert_eq!(said(&started_one(outcome)), count);
        }
    }

    #[test]
    fn an_archived_workspace_is_named_as_archived_and_offers_nothing_to_open() {
        let mut summary = workspace(1, 1, "triage");
        assert_eq!(Named::of(Some(&summary)), Named::Opens("triage".to_owned()));

        summary.lifecycle = Lifecycle::Archived;

        assert_eq!(
            Named::of(Some(&summary)),
            Named::Archived("triage".to_owned())
        );
        assert_eq!(Named::of(None), Named::Gone);
    }
}
