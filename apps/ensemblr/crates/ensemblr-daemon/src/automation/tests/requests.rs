//! The socket's requests: what each answers, and the update pushed when a
//! Project's automations change.

use ensemblr_core::AutomationRunId;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_protocol::{
    AutomationFailure, AutomationRequest, AutomationResponse, AutomationUpdate, LOG_MAX,
    RunOutcome, Update,
};

use super::fixture::{Fixture, MINUTE, T0, name, settings};
use crate::automation::places;
use crate::hub::tests::{subscriber, updates};

/// A settings file with one automation, `job`, every minute.
fn one(command: &str) -> String {
    settings(&[("job", "1m", command, "30s")])
}

#[tokio::test]
async fn enable_refuses_a_command_the_user_was_not_shown() {
    let fixture = Fixture::new(&one("echo shown")).await;

    assert_eq!(
        fixture.enable("job", "echo something else").await.unwrap_err(),
        AutomationFailure::CommandChanged {
            automation: name("job")
        }
    );
    assert_eq!(
        fixture.enable("nope", "echo shown").await.unwrap_err(),
        AutomationFailure::Unknown {
            automation: name("nope")
        }
    );
    assert_eq!(fixture.view("job").await.state, AutomationState::Off);
    assert!(matches!(
        fixture.enable("job", "echo shown").await,
        Ok(AutomationResponse::Enabled { .. })
    ));
}

#[tokio::test]
async fn enable_without_a_reachable_remote_says_there_is_no_checkout() {
    let fixture = Fixture::new(&one("echo shown")).await;
    std::fs::rename(fixture.remote(), fixture.temp.path().join("gone.git")).unwrap();

    let refused = fixture.enable("job", "echo shown").await.unwrap_err();

    assert!(matches!(refused, AutomationFailure::NoCheckout { .. }), "{refused:?}");
}

#[tokio::test]
async fn list_reports_off_on_changed_failing_next_due_and_latest_run() {
    let fixture = Fixture::new(&one("exit 1")).await;
    let off = fixture.refresh().await;
    assert_eq!(off.automations[0].state, AutomationState::Off);
    assert_eq!(off.automations[0].next_due_at, None);
    assert!(off.automations[0].latest.is_none());

    fixture.enable_declared("job").await;
    let on = fixture.view("job").await;
    assert_eq!(on.state, AutomationState::On);
    assert_eq!(on.enabled_at, Some(T0));
    assert_eq!(on.next_due_at, Some(T0 + MINUTE));

    fixture.tick(T0 + MINUTE + 5_000).await;
    let run = fixture.wait_ended("job").await;
    let failing = fixture.view("job").await;
    assert_eq!(run.outcome, RunOutcome::Failed);
    assert_eq!(run.exit_code, Some(1));
    assert_eq!(failing.state, AutomationState::Failing);
    assert_eq!(failing.next_due_at, Some(T0 + 2 * MINUTE + 5_000));
    assert_eq!(failing.latest.map(|latest| latest.id), Some(run.id));

    fixture.merge(&one("exit 2"));
    fixture.refresh().await;
    let changed = fixture.view("job").await;
    assert_eq!(changed.state, AutomationState::Changed);
    assert_eq!(changed.next_due_at, None);
}

#[tokio::test]
async fn logs_returns_the_latest_or_a_named_run() {
    let fixture = Fixture::new(&one("echo from-a-run")).await;
    fixture.enable_declared("job").await;
    fixture.tick(T0 + MINUTE + 1_000).await;
    let first = fixture.wait_ended("job").await;
    fixture.tick(T0 + 2 * MINUTE + 2_000).await;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let second = loop {
        let run = fixture.wait_ended("job").await;
        if run.id != first.id || std::time::Instant::now() > deadline {
            break run;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    };

    let latest = fixture.log_text("job").await;
    let named = fixture
        .request(AutomationRequest::Logs {
            project: fixture.project,
            automation: name("job"),
            run: Some(first.id),
        })
        .await;
    let unknown = fixture
        .request(AutomationRequest::Logs {
            project: fixture.project,
            automation: name("job"),
            run: Some(AutomationRunId::from_uuid(uuid::Uuid::now_v7())),
        })
        .await;

    assert_ne!(first.id, second.id);
    assert!(latest.contains("from-a-run"));
    let Ok(AutomationResponse::Log { run, truncated, .. }) = named else {
        panic!("{named:?}");
    };
    assert_eq!(run.id, first.id);
    assert!(!truncated);
    assert_eq!(unknown.unwrap_err(), AutomationFailure::UnknownRun);
}

#[tokio::test]
async fn logs_returns_the_last_bytes_of_a_long_log() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    fixture.tick(T0 + MINUTE + 1_000).await;
    let run = fixture.wait_ended("job").await;
    let path = places::run_log(&fixture.shared.config.places, fixture.project, run.id);
    let long = format!("{}END", "x".repeat(LOG_MAX + 100));
    std::fs::write(&path, long).unwrap();

    let Ok(AutomationResponse::Log {
        text, truncated, ..
    }) = fixture
        .request(AutomationRequest::Logs {
            project: fixture.project,
            automation: name("job"),
            run: None,
        })
        .await
    else {
        panic!("no log");
    };

    assert!(truncated);
    assert_eq!(text.len(), LOG_MAX);
    assert!(text.ends_with("END"));
}

#[tokio::test]
async fn a_change_is_pushed_to_a_summaries_subscriber() {
    let fixture = Fixture::new(&one("echo hello")).await;
    let (subscription, mut received) = subscriber(1, 1, 16);
    fixture.shared.live.hub.subscribe_summaries(subscription);

    fixture.enable_declared("job").await;
    fixture.shared.live.hub.flush();

    let pushed: Vec<_> = updates(&mut received)
        .into_iter()
        .filter_map(|update| match update {
            Update::Automation(AutomationUpdate::Changed(list)) => Some(list),
            _ => None,
        })
        .collect();
    let last = pushed.last().expect("an automation update");
    assert_eq!(last.project, fixture.project);
    assert_eq!(last.automations[0].state, AutomationState::On);
}

#[tokio::test]
async fn a_subscriber_that_is_behind_hears_only_the_newest_list_of_a_project() {
    let hub = crate::hub::Hub::new();
    let (subscription, mut received) = subscriber(1, 1, 16);
    hub.subscribe_summaries(subscription);
    let project = ensemblr_core::ProjectId::from_uuid(uuid::Uuid::from_u128(7));
    let list = |busy| ensemblr_protocol::AutomationList {
        project,
        automations: Vec::new(),
        busy,
        fetch_error: None,
    };

    hub.automations_changed(&list(false));
    hub.automations_changed(&list(true));
    hub.flush();

    let pushed = updates(&mut received);
    assert_eq!(pushed.len(), 1, "{pushed:?}");
    let Update::Automation(AutomationUpdate::Changed(newest)) = &pushed[0] else {
        panic!("{pushed:?}");
    };
    assert!(newest.busy);
}
