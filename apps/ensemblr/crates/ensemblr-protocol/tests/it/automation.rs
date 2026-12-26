//! ADR 0250's wire tags: a Project's automations, listed, enabled, disabled,
//! run now and logged, read back as they were written under the tags clients
//! and daemons of this version agree on.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken sample"
)]

use ensemblr_core::automation::declaration::{Action, Shown};
use ensemblr_core::automation::interval::{Cause, Span};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId};
use ensemblr_protocol::{
    AutomationFailure, AutomationList, AutomationRequest, AutomationResponse, AutomationRunView,
    AutomationUpdate, AutomationView, Failure, Request, Response, RunOutcome, Update,
};
use serde_json::Value;

const ID: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";

/// Serializes `value`, reads it back and checks it equals `value`.
///
/// # Arguments
///
/// * `value` - what to round-trip.
///
/// # Returns
///
/// The JSON `value` serialized to.
///
/// # Panics
///
/// When `value` doesn't serialize, its JSON doesn't read back, or what reads
/// back differs from `value`.
fn round_trip<T>(value: &T) -> Value
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let json = serde_json::to_value(value).unwrap();
    let back: T = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(&back, value);
    json
}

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
        }],
        busy: true,
        fetch_error: None,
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
