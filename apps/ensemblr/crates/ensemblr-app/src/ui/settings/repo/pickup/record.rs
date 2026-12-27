//! The latest run of one pickup: what it started, what it left out and why,
//! and what it couldn't read. The record holds identifiers, never titles.

use ensemblr_client::{
    AutomationRunView, PickedUp, PickedUpState, PickupIssue, PickupReport, RunOutcome,
    StartProblem, WorkspaceSummary,
};
use ensemblr_core::{AutomationName, Lifecycle, WorkspaceId};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{group, note};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement as _, ParentElement as _, SharedString,
    Styled as _, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::link::Link;
use gpui_component::{h_flex, v_flex};

use super::{Page, PickupSection};
use crate::model::pickup::{LeftGroup, Why, left_groups};
use crate::state::automations::Automations;
use crate::strings::automations as automation_words;
use crate::strings::failures;
use crate::strings::pickup as words;

/// The width a started issue's identifier takes at least, which holds a key
/// such as `WEB-1402`, so the Workspaces after them line up.
const IDENTIFIER_WIDTH: f32 = 72.;

impl PickupSection {
    /// The open run's panel; `None` when none is open or its pickup is gone.
    pub(super) fn record(&self, page: &Page<'_>, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let name = self.automations.read(cx).log()?.automation;
        let run = page
            .list
            .automations
            .iter()
            .find(|view| view.name == name && view.pickup.is_some())?
            .latest
            .as_ref()?;
        Some(
            v_flex()
                .gap_2()
                .child(heading(name, cx))
                .child(group(vec![self.lines(run, cx)], cx))
                .into_any_element(),
        )
    }

    /// The record's lines, in one card: why the run failed, when it did, then
    /// what its report lists.
    fn lines(&self, run: &AutomationRunView, cx: &Context<'_, Self>) -> AnyElement {
        let report = run.pickup.as_ref();
        let nothing = report.is_none_or(|report| {
            report.started.is_empty()
                && report.left_out.is_empty()
                && report.more_left_out == 0
                && report.notices.is_empty()
        });
        let why = why_ended(run, cx);
        let idle = (nothing && why.is_none()).then(|| idle(run.outcome, cx));
        let notices = report.iter().flat_map(|report| &report.notices);
        v_flex()
            .gap_3()
            .px_4()
            .py_3()
            .children(why)
            .children(idle)
            .children(report.and_then(|report| self.started(report, cx)))
            .children(report.and_then(|report| left_out(report, cx)))
            .children(notices.map(|notice| note(words::run_notice(notice), cx)))
            .into_any_element()
    }

    /// The issues a Workspace was made for, with its name and how its agent
    /// fared.
    fn started(&self, report: &PickupReport, cx: &Context<'_, Self>) -> Option<AnyElement> {
        (!report.started.is_empty()).then(|| {
            v_flex()
                .gap_1()
                .child(subheading(words::STARTED.get()))
                .children(
                    report
                        .started
                        .iter()
                        .enumerate()
                        .map(|(at, picked)| self.started_line(at, picked, cx)),
                )
                .into_any_element()
        })
    }

    /// One started issue.
    fn started_line(&self, at: usize, picked: &PickedUp, cx: &Context<'_, Self>) -> AnyElement {
        let fared = match &picked.state {
            PickedUpState::Started => None,
            PickedUpState::Starting => Some(words::STARTING.get().to_owned()),
            PickedUpState::NotStarted {
                why: StartProblem::Failed { failure },
            } => Some(words::not_started(&failures::refused(failure))),
            PickedUpState::NotStarted {
                why: StartProblem::Interrupted,
            } => Some(words::INTERRUPTED.get().to_owned()),
        };
        h_flex()
            .flex_wrap()
            .items_center()
            .gap_x_3()
            .child(div().min_w(gpui::px(IDENTIFIER_WIDTH)).child(identifier(
                "pickup-started",
                at,
                &picked.issue,
            )))
            .child(self.workspace(at, picked.workspace, cx))
            .children(fared.map(|fared| note(fared, cx)))
            .into_any_element()
    }

    /// The Workspace `id` of the started issue on line `at`: its name, which
    /// opens it, or a line saying it is archived or gone, padded as the
    /// button's label is, so the names share one left edge.
    fn workspace(&self, at: usize, id: WorkspaceId, cx: &Context<'_, Self>) -> AnyElement {
        let app = self.settings.read(cx).app().clone();
        let line: SharedString = match Named::of(app.read(cx).store().workspace(id)) {
            Named::Opens(name) => {
                return Button::new(("pickup-workspace", at))
                    .dense()
                    .ghost()
                    .label(SharedString::from(name))
                    .on_click(move |_, _, cx| {
                        app.update(cx, |app, cx| app.select(id, cx));
                    })
                    .into_any_element();
            }
            Named::Archived(name) => words::archived(&name).into(),
            Named::Gone => words::GONE.get().into(),
        };
        div().px_2().child(note(line, cx)).into_any_element()
    }
}

/// What the record can say of a Workspace it names.
#[derive(Debug, PartialEq, Eq)]
enum Named {
    /// Its name, which opens it.
    Opens(String),
    /// Its name; it is archived, so there is nothing to open.
    Archived(String),
    /// It was deleted.
    Gone,
}

impl Named {
    /// What `summary`, the app's of that Workspace, has to say of it.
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

/// The panel's title and Close.
fn heading(name: AutomationName, cx: &Context<'_, PickupSection>) -> AnyElement {
    h_flex()
        .justify_between()
        .items_center()
        .px(gpui::px(ensemblr_ui::space::CARD))
        .child(div().text_body().child(words::run_title(name.as_str())))
        .child(
            Button::new("pickup-run-close")
                .dense()
                .outline()
                .probe("pickup-run-close")
                .label(automation_words::LOG_CLOSE)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.automations.update(cx, Automations::close_log);
                })),
        )
        .into_any_element()
}

/// Shows how `run` ended and its reason in `cx`, including a successful archive
/// check's explanation; returns no element while running or without detail.
fn why_ended(run: &AutomationRunView, cx: &App) -> Option<AnyElement> {
    if matches!(run.outcome, RunOutcome::Queued | RunOutcome::Running)
        || (run.outcome == RunOutcome::Succeeded && run.reason.is_none())
    {
        return None;
    }
    let outcome = automation_words::outcome(run.outcome);
    Some(
        v_flex()
            .gap_1()
            .child(note(outcome, cx))
            .children(
                run.reason
                    .as_deref()
                    .map(|reason| note(words::run_reason(reason), cx)),
            )
            .into_any_element(),
    )
}

/// What a run with nothing to list says while it goes and once it succeeded.
fn idle(outcome: RunOutcome, cx: &App) -> AnyElement {
    let line = if outcome.ended() {
        words::NONE_READY
    } else {
        words::LOOKING
    };
    note(line.get(), cx).into_any_element()
}

/// A part's heading inside the card.
fn subheading(text: &'static str) -> gpui::Div {
    div()
        .text_small()
        .font_weight(FontWeight::MEDIUM)
        .child(text)
}

/// An issue's identifier, which opens its page.
fn identifier(prefix: &'static str, at: usize, issue: &PickupIssue) -> Link {
    Link::new((prefix, at))
        .href(issue.url.clone())
        .child(issue.identifier.clone())
}

/// The issues left out, a line per reason.
fn left_out(report: &PickupReport, cx: &App) -> Option<AnyElement> {
    let groups = left_groups(&report.left_out);
    let more = report.more_left_out;
    (!groups.is_empty() || more > 0).then(|| {
        v_flex()
            .gap_2()
            .child(subheading(words::LEFT_OUT.get()))
            .children(
                groups
                    .iter()
                    .enumerate()
                    .map(|(at, group)| reason_line(at, group, cx)),
            )
            .children((more > 0).then(|| note(words::more_left_out(more), cx)))
            .into_any_element()
    })
}

/// A reason over the identifiers it took, so every line starts at one edge.
fn reason_line(group_at: usize, group: &LeftGroup<'_>, cx: &App) -> AnyElement {
    let reason = match &group.why {
        Why::Taken => words::TAKEN.get().to_owned(),
        Why::OverLimit => words::OVER_LIMIT.get().to_owned(),
        Why::NotCreated(failure) => words::not_created(&failures::refused(failure)),
        Why::Interrupted => words::INTERRUPTED.get().to_owned(),
    };
    let issues = h_flex()
        .flex_wrap()
        .items_center()
        .gap_x_2()
        .children(
            group
                .issues
                .iter()
                .enumerate()
                .map(|(at, issue)| identifier("pickup-left-out", group_at * 1000 + at, issue)),
        )
        .children((group.more > 0).then(|| note(words::more(group.more), cx)));
    v_flex()
        .child(note(reason, cx))
        .child(issues)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use ensemblr_core::Lifecycle;

    use super::Named;
    use crate::model::workspaces::testing::workspace;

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
