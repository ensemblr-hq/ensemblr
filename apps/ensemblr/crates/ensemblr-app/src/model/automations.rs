//! A repository's automations as plain data (ADR 0250, 0275, 0315): the page's
//! rows ([`rows`]), what each one says and offers ([`status`]), the Add and
//! Edit dialog's fields ([`draft`]), a run's record ([`runs`]) and the open
//! command log. No I/O; the entity that asks the daemon is
//! `state::automations`, the page that draws them
//! `ui::settings::repo::automations`.

pub(crate) mod draft;
pub(crate) mod notices;
pub(crate) mod overview;
pub(crate) mod rows;
pub(crate) mod runs;
pub(crate) mod status;

use ensemblr_client::{AutomationList, AutomationView, SessionSummary};
use ensemblr_core::AutomationName;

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

#[cfg(any(test, feature = "ui-snapshots"))]
#[cfg_attr(
    any(test, feature = "ui-snapshots"),
    expect(clippy::expect_used, reason = "literal snapshot fixtures are valid")
)]
pub(crate) mod testing {
    //! Lists, views and links for tests and scenes.

    use ensemblr_client::integrations::{LinkRow, LinkState};
    use ensemblr_client::{AutomationList, AutomationView, PickupLinks, PickupStatus};
    use ensemblr_core::AutomationName;
    use ensemblr_core::automation::declaration::{Action, Automation};
    use ensemblr_core::automation::interval::Span;
    use ensemblr_core::automation::pickup::{PickupLimit, PickupScope};
    use ensemblr_core::automation::state::AutomationState;
    use ensemblr_core::integrations::{LinkKind, LinkTracker};

    use crate::model::workspaces::testing::project_id;

    /// A view of the automation `name` running `command`, in `state`.
    #[cfg(test)]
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
            repository_unreadable: false,
            fetch_error: None,
            active_pickups: 0,
            links: Vec::new(),
            links_shown: [0; 32],
            repository: None,
        }
    }

    /// The name `text`; panics when it isn't one.
    pub(crate) fn name(text: &str) -> AutomationName {
        AutomationName::new(text).expect("a valid automation name")
    }

    /// The links `rows` of `tracker`, picked in the app.
    pub(crate) fn picked(tracker: LinkTracker, rows: Vec<LinkRow>) -> PickupLinks {
        PickupLinks {
            tracker,
            picked: true,
            rows: Some(rows),
        }
    }

    /// The link to the `kind` that `name` is the id and name of, in Acme and
    /// narrowed to `teams`.
    pub(crate) fn link(kind: LinkKind, name: &str, teams: &[&str]) -> LinkRow {
        LinkRow {
            kind,
            id: name.to_owned(),
            name: Some(name.to_owned()),
            key: String::new(),
            teams: teams.iter().map(|team| (*team).to_owned()).collect(),
            organizations: vec!["Acme".to_owned()],
            state: LinkState::Found,
        }
    }

    /// Eleven links with long names, a project narrowed to many teams among
    /// them.
    pub(crate) fn long_links() -> Vec<LinkRow> {
        let teams = [
            "ENG", "WEB", "API", "OPS", "DATA", "DOCS", "MOBILE", "DESIGN",
        ];
        let narrowed = link(
            LinkKind::Project,
            "Everything the website needs before the relaunch in the second quarter",
            &teams,
        );
        let team = |n| {
            let name = format!("Platform and developer experience working group {n}");
            link(LinkKind::Container, &name, &[])
        };
        std::iter::once(narrowed)
            .chain((1..=10).map(team))
            .collect()
    }

    /// A pickup block that runs every `every`, marked `issues`.
    pub(crate) fn pickup(issues: &str, prompt: &str, every: &str) -> Automation {
        Automation {
            every: Span::parse_every(every).expect("a valid interval"),
            action: Action::Pickup {
                issues: issues.to_owned(),
                prompt: prompt.to_owned(),
                max_active: PickupLimit::DEFAULT,
                batch: false,
            },
        }
    }

    /// A command block that runs `command` every `every`.
    pub(crate) fn command(command: &str, every: &str) -> Automation {
        Automation {
            every: Span::parse_every(every).expect("a valid interval"),
            action: Action::Command {
                command: command.to_owned(),
                timeout: Span::parse("1h").expect("a valid span"),
            },
        }
    }

    /// The daemon's view of `block` under `text`, in `state`.
    pub(crate) fn declared(
        text: &str,
        block: &Automation,
        state: AutomationState,
    ) -> AutomationView {
        let pickup = matches!(block.action, Action::Pickup { .. }).then(|| PickupStatus {
            scope: PickupScope::default(),
            limit: PickupLimit::DEFAULT,
            notices: Vec::new(),
        });
        AutomationView {
            name: name(text),
            action: block.action.clone(),
            every: block.every,
            state,
            enabled_at: None,
            last_fired_at: None,
            next_due_at: None,
            latest: None,
            pickup,
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::automation::state::AutomationState;

    use super::testing::{list, view};
    use super::{compact_span, started_by, with_view};
    use ensemblr_client::{SessionState, SessionSummary};
    use ensemblr_core::AutomationRef;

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
