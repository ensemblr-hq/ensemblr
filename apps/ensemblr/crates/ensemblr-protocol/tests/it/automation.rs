//! ADR 0250's wire tags: a Project's automations, listed, enabled, disabled,
//! run now and logged, read back as they were written under the tags clients
//! and daemons of this version agree on.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken sample"
)]

use ensemblr_core::automation::declaration::{Action, Shown};
use ensemblr_core::automation::interval::{Cause, Span};
use ensemblr_core::automation::pickup::{PickupLimit, PickupScope};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::automations::{Held, Pick};
use ensemblr_core::integrations::IssueSource;
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId, WorkspaceId};
use ensemblr_protocol::{
    AutomationFailure, AutomationHost, AutomationList, AutomationRequest, AutomationResponse,
    AutomationRunView, AutomationUpdate, AutomationView, Failure, LeftOut, LeftOutReason,
    MachineRef, PickedUp, PickedUpState, PickupIssue, PickupNotice, PickupReport, PickupStatus,
    Request, Response, RunOutcome, SourceProblem, StartProblem, Stopping, Update,
};

use super::agent::round_trip;

const ID: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";

/// The Project id the tests use.
///
/// # Returns
///
/// The id.
///
/// # Panics
///
/// When the fixed id text doesn't parse.
fn project() -> ProjectId {
    ID.parse().unwrap()
}

/// The automation name the tests use.
///
/// # Returns
///
/// The name.
///
/// # Panics
///
/// When the fixed name isn't a valid automation name.
fn name() -> AutomationName {
    AutomationName::new("factory-dispatch").unwrap()
}

/// A run for the round-trip tests.
///
/// # Returns
///
/// The view.
///
/// # Panics
///
/// When the fixed run id doesn't parse.
fn run() -> AutomationRunView {
    AutomationRunView {
        id: ID.parse::<AutomationRunId>().unwrap(),
        automation: name(),
        cause: Cause::CatchUp,
        outcome: RunOutcome::FetchFailed,
        queued_at: 1,
        started_at: None,
        ended_at: Some(2),
        exit_code: None,
        reason: Some("couldn't reach origin".to_owned()),
        pickup: Some(report()),
    }
}

/// An issue named for the pickup samples.
fn issue() -> PickupIssue {
    PickupIssue {
        source: IssueSource::Linear,
        identifier: "ENG-1".to_owned(),
        url: "https://linear.app/acme/issue/ENG-1".to_owned(),
    }
}

/// A run's record holding every state, reason and notice.
fn report() -> PickupReport {
    let workspace: WorkspaceId = ID.parse().unwrap();
    let picked = |state| PickedUp {
        issue: issue(),
        workspace,
        session: ID.parse().unwrap(),
        state,
    };
    let left = |reason| LeftOut {
        issue: issue(),
        reason,
    };
    PickupReport {
        marker: "Ready for agent".to_owned(),
        started: vec![
            picked(PickedUpState::Starting),
            picked(PickedUpState::Started),
            picked(PickedUpState::NotStarted {
                why: StartProblem::Failed {
                    failure: Failure::Internal,
                },
            }),
            picked(PickedUpState::NotStarted {
                why: StartProblem::Interrupted,
            }),
        ],
        left_out: vec![
            left(LeftOutReason::Taken { workspace }),
            left(LeftOutReason::OverLimit),
            left(LeftOutReason::NotCreated {
                failure: Failure::NoLiveWorkspace,
            }),
            left(LeftOutReason::Interrupted),
        ],
        more_left_out: 3,
        notices: notices(),
    }
}

/// One of every notice.
fn notices() -> Vec<PickupNotice> {
    let tracker = IssueSource::Github;
    vec![
        PickupNotice::NoScope { tracker },
        PickupNotice::NotConnected { tracker },
        PickupNotice::Ambiguous {
            tracker,
            key: "ENG".to_owned(),
        },
        PickupNotice::Unread {
            tracker,
            problem: SourceProblem::GhNotAuthenticated,
        },
        PickupNotice::Truncated { tracker },
    ]
}

/// A member of the Fleet, for the host samples.
fn machine() -> MachineRef {
    MachineRef {
        key: MachineKey([7; 32]),
        environment: ID.parse().unwrap(),
        name: "Studio".to_owned(),
    }
}

/// The pick the host samples name.
fn pick() -> Pick {
    Pick {
        revision: 2,
        by: MachineKey([7; 32]),
    }
}

/// Who runs automations, with every part set.
fn host() -> AutomationHost {
    AutomationHost {
        repositories: vec![ensemblr_protocol::RepositoryHost {
            repository: "git.test/acme/website".to_owned(),
            selected: Some(machine()),
            follows: false,
            stopping: vec![Stopping {
                machine: machine(),
                pick: pick(),
            }],
            held: Some(Held::Unasked),
        }],
        give_up: vec![ensemblr_protocol::MachineGiveUp {
            machine: machine(),
            scopes: vec![ensemblr_protocol::GiveUpScope {
                repository: Some("git.test/acme/website".to_owned()),
                stopping: pick(),
                newest: pick(),
            }],
        }],
        environment: ID.parse().unwrap(),
        fleet: true,
        selected: Some(machine()),
        stopping: vec![Stopping {
            machine: machine(),
            pick: pick(),
        }],
        held: Some(Held::WaitingFor {
            machines: vec![MachineKey([7; 32])],
        }),
        turned_away: vec![machine()],
        limit: PickupLimit::new(6),
        needs_selection: false,
    }
}

/// An automation list for the round-trip tests.
///
/// # Returns
///
/// The list.
fn list() -> AutomationList {
    AutomationList {
        project: project(),
        automations: vec![AutomationView {
            name: name(),
            action: Action::Command {
                command: "node cli.mjs dispatch --json".to_owned(),
                timeout: Span::parse("10m").unwrap(),
            },
            every: Span::parse_every("15m").unwrap(),
            state: AutomationState::Failing,
            enabled_at: Some(1),
            last_fired_at: Some(2),
            next_due_at: Some(3),
            latest: Some(run()),
            pickup: Some(PickupStatus {
                scope: PickupScope::default(),
                limit: PickupLimit::DEFAULT,
                notices: notices(),
            }),
        }],
        busy: true,
        repository_unreadable: false,
        fetch_error: None,
        active_pickups: 1,
        links: vec![ensemblr_protocol::PickupLinks {
            tracker: ensemblr_core::integrations::LinkTracker::Linear,
            picked: true,
            rows: None,
        }],
        links_shown: [7; 32],
        repository: None,
    }
}

#[test]
fn every_automation_request_reads_back_under_its_op() {
    let requests = [
        (AutomationRequest::List { project: project() }, "list"),
        (AutomationRequest::Refresh { project: project() }, "refresh"),
        (
            AutomationRequest::Enable {
                project: project(),
                automation: name(),
                shown: Shown::Command {
                    command: "echo hi".to_owned(),
                },
            },
            "enable",
        ),
        (
            AutomationRequest::Disable {
                project: project(),
                automation: name(),
            },
            "disable",
        ),
        (
            AutomationRequest::RunNow {
                project: project(),
                automation: name(),
            },
            "run_now",
        ),
        (
            AutomationRequest::Logs {
                project: project(),
                automation: name(),
                run: None,
            },
            "logs",
        ),
        (
            AutomationRequest::Runs {
                project: project(),
                automation: name(),
                before: Some(run().id),
            },
            "runs",
        ),
        (AutomationRequest::Overview, "overview"),
        (AutomationRequest::Host, "host"),
        (
            AutomationRequest::SetLimit {
                limit: PickupLimit::new(6),
            },
            "set_limit",
        ),
        (
            AutomationRequest::SelectMachine {
                repositories: vec!["github.com/acme/website".to_owned()],
                key: Some(MachineKey([7; 32])),
                shown: Some(ensemblr_protocol::ShownMachines::default()),
            },
            "select_machine",
        ),
        (
            AutomationRequest::GiveUpMachine {
                key: MachineKey([7; 32]),
                scopes: vec![ensemblr_protocol::GiveUpScope {
                    repository: None,
                    stopping: pick(),
                    newest: pick(),
                }],
            },
            "give_up_machine",
        ),
        (
            AutomationRequest::ForgeLabels { project: project() },
            "forge_labels",
        ),
    ];
    for (request, op) in requests {
        assert_eq!(round_trip(&request)["op"], op);
        let framed = round_trip(&Request::Automation(request));
        assert_eq!(framed["type"], "automation");
        assert_eq!(framed["op"], op);
    }
}

#[test]
fn every_automation_answer_reads_back_under_its_name() {
    let view = list().automations.remove(0);
    let answers = [
        (AutomationResponse::Listed(list()), "listed"),
        (
            AutomationResponse::Runs {
                runs: vec![run()],
                next: Some(run().id),
            },
            "runs",
        ),
        (
            AutomationResponse::Enabled {
                automation: Box::new(view.clone()),
            },
            "enabled",
        ),
        (
            AutomationResponse::Disabled {
                automation: Box::new(view),
            },
            "disabled",
        ),
        (AutomationResponse::Started { run: run() }, "started"),
        (
            AutomationResponse::Log {
                run: run(),
                text: "hello\n".to_owned(),
                truncated: false,
            },
            "log",
        ),
        (
            AutomationResponse::Overview {
                projects: vec![list()],
            },
            "overview",
        ),
        (AutomationResponse::Host(host()), "host"),
        (
            AutomationResponse::Labels {
                names: vec!["ready".to_owned()],
                truncated: true,
            },
            "labels",
        ),
    ];
    for (answer, tag) in answers {
        assert_eq!(round_trip(&answer)["answer"], tag);
        let framed = round_trip(&Response::Automation(answer));
        assert_eq!(framed["type"], "automation");
        assert_eq!(framed["answer"], tag);
    }
}

#[test]
fn an_automation_update_and_its_refusals_read_back() {
    let framed = round_trip(&Update::Automation(AutomationUpdate::Changed(list())));
    assert_eq!(framed["type"], "automation");
    assert_eq!(framed["automation"], "changed");
    let framed = round_trip(&Update::Automation(AutomationUpdate::Host(host())));
    assert_eq!(framed["type"], "automation");
    assert_eq!(framed["automation"], "host");

    for failure in [
        AutomationFailure::Unknown { automation: name() },
        AutomationFailure::NoCheckout {
            reason: "offline".to_owned(),
        },
        AutomationFailure::CommandChanged { automation: name() },
        AutomationFailure::Off { automation: name() },
        AutomationFailure::Changed { automation: name() },
        AutomationFailure::Busy { running: name() },
        AutomationFailure::UnknownRun,
        AutomationFailure::StoreFailed,
        AutomationFailure::Updating,
        AutomationFailure::Held {
            held: Held::Elsewhere {
                machine: MachineKey([7; 32]),
            },
            selected: Some(Box::new(machine())),
            machines: vec![machine()],
        },
        AutomationFailure::SelectionChanged,
        AutomationFailure::NotAMember,
    ] {
        let framed = round_trip(&Failure::Automation(failure));
        assert_eq!(framed["code"], "automation");
    }
}

#[test]
fn a_state_and_an_outcome_are_snake_case_words() {
    assert_eq!(round_trip(&AutomationState::Changed), "changed");
    assert_eq!(round_trip(&RunOutcome::TimedOut), "timed_out");
    assert_eq!(round_trip(&Cause::RunNow), "run-now");
}
