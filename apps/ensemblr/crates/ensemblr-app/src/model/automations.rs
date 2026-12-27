//! A Project's automations as plain data (ADR 0250): what the Automations
//! section decides to show from the daemon's list, with no I/O. Whether
//! Run now may be pressed and why not, how long ago or from now a time is,
//! and the open log's three states live here; the entity that asks the
//! daemon is `state::automations`, the section that draws them
//! `ui::settings::repo::automations`.

use ensemblr_client::{AutomationList, AutomationView, SessionSummary};
use ensemblr_core::AutomationName;
use ensemblr_core::automation::state::AutomationState;

/// Whether Run now may be pressed for an automation, and if not, why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunNow {
    /// It is on and the Project is idle.
    Ready,
    /// The automation is off.
    Off,
    /// The declared command is not the one the user turned on.
    Changed,
    /// One of the Project's runs is queued or running.
    Busy,
}

impl RunNow {
    /// Whether the button works.
    pub(crate) const fn enabled(self) -> bool {
        matches!(self, Self::Ready)
    }
}

/// Whether `automation` of `list` may be run now: off and changed
/// automations never, an on or failing one only while no run holds the
/// Project. The daemon decides again when asked and refuses the same way.
pub(crate) fn run_now(list: &AutomationList, automation: &AutomationView) -> RunNow {
    match automation.state {
        AutomationState::Off => RunNow::Off,
        AutomationState::Changed
        | AutomationState::LinksChanged
        | AutomationState::RepositoryChanged => RunNow::Changed,
        AutomationState::On | AutomationState::Failing if list.busy => RunNow::Busy,
        AutomationState::On | AutomationState::Failing => RunNow::Ready,
    }
}

/// `list` with `automation` in place of the one of its name; unchanged when
/// the list has none by that name.
pub(crate) fn with_view(list: &AutomationList, automation: &AutomationView) -> AutomationList {
    AutomationList {
        automations: list
            .automations
            .iter()
            .map(|shown| {
                if shown.name == automation.name {
                    automation.clone()
                } else {
                    shown.clone()
                }
            })
            .collect(),
        ..list.clone()
    }
}

/// How far `ms` milliseconds are, as a span that needs no language: `<1m`,
/// `12m`, `3h`, `2d`. A negative span reads as none.
pub(crate) fn compact_span(ms: i64) -> String {
    let minutes = ms.max(0) / 60_000;
    match minutes {
        0 => "<1m".to_owned(),
        1..60 => format!("{minutes}m"),
        60..1440 => format!("{}h", minutes / 60),
        _ => format!("{}d", minutes / 1440),
    }
}

/// What a root Session says of how it started when an automation's run
/// started it (ADR 0251): `Started by automation <name>`. A Session the user
/// opened, or an agent spawned, says nothing.
///
/// `summary` is the Session's, as the daemon publishes it.
pub(crate) fn started_by(summary: &SessionSummary) -> Option<String> {
    summary
        .started_by_automation
        .map(|started| crate::strings::automations::started_by(started.automation.as_str()))
}

/// Where the open log stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LogState {
    /// Asked, not answered.
    Loading,
    /// The run's log; `truncated` when only its end came.
    Shown {
        /// The log's text.
        text: String,
        /// The daemon cut it to its limit.
        truncated: bool,
    },
    /// The daemon refused, in words.
    Failed(String),
}

/// The log panel: whose latest run it shows, and where it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OpenLog {
    /// The automation.
    pub(crate) automation: AutomationName,
    /// Where it stands.
    pub(crate) state: LogState,
}

#[cfg(test)]
pub(crate) mod testing {
    //! Lists and views for the tests of this module and of the entity that
    //! holds them.

    use ensemblr_client::{AutomationList, AutomationView};
    use ensemblr_core::AutomationName;
    use ensemblr_core::automation::declaration::Action;
    use ensemblr_core::automation::interval::Span;
    use ensemblr_core::automation::state::AutomationState;

    use crate::model::workspaces::testing::project_id;

    /// A view of the automation `name` running `command`, in `state`.
    pub(crate) fn view(name: &str, command: &str, state: AutomationState) -> AutomationView {
        AutomationView {
            name: AutomationName::new(name).expect("a valid name"),
            action: Action::Command {
                command: command.to_owned(),
                timeout: Span::parse("1h").expect("a valid span"),
            },
            every: Span::parse_every("15m").expect("a valid span"),
            state,
            enabled_at: None,
            last_fired_at: None,
            next_due_at: None,
            latest: None,
            pickup: None,
        }
    }

    /// Project 1's list of `automations`, `busy` or idle.
    pub(crate) fn list(automations: Vec<AutomationView>, busy: bool) -> AutomationList {
        AutomationList {
            project: project_id(1),
            automations,
            busy,
            fetch_error: None,
            active_pickups: 0,
            links: Vec::new(),
            links_shown: [0; 32],
            repository: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::automation::state::AutomationState;

    use super::testing::{list, view};
    use super::{RunNow, compact_span, run_now, started_by, with_view};
    use ensemblr_client::{SessionState, SessionSummary};
    use ensemblr_core::AutomationRef;

    #[test]
    fn run_now_is_disabled_with_the_reason_while_off() {
        let off = view("nightly", "just nightly", AutomationState::Off);
        let list = list(vec![off.clone()], false);

        assert_eq!(run_now(&list, &off), RunNow::Off);
        assert!(!RunNow::Off.enabled());
    }

    #[test]
    fn run_now_is_disabled_with_the_reason_while_changed() {
        let changed = view("nightly", "just nightly", AutomationState::Changed);
        let list = list(vec![changed.clone()], false);

        assert_eq!(run_now(&list, &changed), RunNow::Changed);
    }

    #[test]
    fn run_now_is_disabled_with_the_reason_while_the_project_has_a_run_going() {
        let on = view("nightly", "just nightly", AutomationState::On);
        let list = list(vec![on.clone()], true);

        assert_eq!(run_now(&list, &on), RunNow::Busy);
    }

    #[test]
    fn run_now_is_enabled_for_an_on_automation_when_idle() {
        let on = view("nightly", "just nightly", AutomationState::On);
        let failing = view("weekly", "just weekly", AutomationState::Failing);
        let list = list(vec![on.clone(), failing.clone()], false);

        assert_eq!(run_now(&list, &on), RunNow::Ready);
        assert_eq!(run_now(&list, &failing), RunNow::Ready);
    }

    #[test]
    fn an_off_automation_says_off_even_while_the_project_is_busy() {
        let off = view("nightly", "just nightly", AutomationState::Off);
        let list = list(vec![off.clone()], true);

        assert_eq!(run_now(&list, &off), RunNow::Off);
    }

    #[test]
    fn a_view_replaces_the_one_of_its_name_only() {
        let off = view("nightly", "just nightly", AutomationState::Off);
        let other = view("weekly", "just weekly", AutomationState::Off);
        let list = list(vec![off, other.clone()], false);

        let next = with_view(&list, &view("nightly", "just nightly", AutomationState::On));

        assert_eq!(next.automations[0].state, AutomationState::On);
        assert_eq!(next.automations[1], other);
    }

    /// A Session summary with nothing set.
    fn summary() -> SessionSummary {
        use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
        SessionSummary::new(
            SessionId::from_uuid(uuid::Uuid::from_u128(1)),
            WorkspaceId::from_uuid(uuid::Uuid::from_u128(2)),
            HarnessId::Fake,
            None,
            SessionState::Idle,
        )
    }

    #[test]
    fn a_root_an_automation_started_says_so() {
        let mut summary = summary();
        summary.started_by_automation = Some(AutomationRef {
            project: crate::model::workspaces::testing::project_id(1),
            automation: ensemblr_core::AutomationName::new("factory-dispatch").unwrap(),
            run: ensemblr_core::AutomationRunId::from_uuid(uuid::Uuid::from_u128(1)),
            pickup: false,
        });

        assert_eq!(
            started_by(&summary).as_deref(),
            Some("Started by automation factory-dispatch")
        );
    }

    #[test]
    fn spans_read_in_the_largest_unit_that_fits() {
        assert_eq!(compact_span(-5), "<1m");
        assert_eq!(compact_span(59_999), "<1m");
        assert_eq!(compact_span(12 * 60_000), "12m");
        assert_eq!(compact_span(3 * 3_600_000), "3h");
        assert_eq!(compact_span(2 * 86_400_000), "2d");
    }
}
