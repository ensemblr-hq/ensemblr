//! The socket's requests: what each answers, and the update pushed when a
//! Project's automations change.

use ensemblr_core::AutomationRunId;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_protocol::{
    AutomationFailure, AutomationRequest, AutomationResponse, AutomationUpdate, Failure, LOG_MAX,
    RunOutcome, Update, UpdateState,
};
use ensemblr_update::daemon::InstallAction;

use super::fixture::{Fixture, MINUTE, T0, command_of, git, name, one, settle};
use crate::automation::{handle, places};
use crate::hub::tests::{subscriber, updates};

#[tokio::test]
async fn enable_refuses_a_command_the_user_was_not_shown() {
    let fixture = Fixture::new(&one("echo shown")).await;

    assert_eq!(
        fixture
            .enable("job", "echo something else")
            .await
            .unwrap_err(),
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

    assert!(
        matches!(refused, AutomationFailure::NoCheckout { .. }),
        "{refused:?}"
    );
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
async fn a_fetch_that_changes_only_the_pickup_scope_pushes_the_list() {
    let pickup = "[automations.build]\nevery = \"1m\"\nissues = \"Ready\"\nprompt = \"/build\"\n";
    let fixture = Fixture::new(pickup).await;
    fixture.refresh().await;
    let (subscription, mut received) = subscriber(1, 1, 16);
    fixture.shared.live.hub.subscribe_summaries(subscription);

    fixture.merge(&format!("{pickup}[linear]\nteams = [\"ENG\"]\n"));
    let listed = fixture.refresh().await;
    fixture.shared.live.hub.flush();

    let mut pushed = updates(&mut received)
        .into_iter()
        .filter_map(|update| match update {
            Update::Automation(AutomationUpdate::Changed(list)) => Some(list),
            _ => None,
        });
    assert_eq!(pushed.next_back(), Some(listed));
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
        repository_unreadable: false,
        fetch_error: None,
        active_pickups: 0,
        links: Vec::new(),
        links_shown: [0; 32],
        repository: None,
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

#[tokio::test]
async fn disable_waits_for_the_projects_gate_so_it_cannot_land_inside_an_admission() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    let gate = fixture.shared.automations.gate(fixture.project);
    let held = gate.lock().await;

    let disabling = tokio::spawn({
        let shared = std::sync::Arc::clone(&fixture.shared);
        let project = fixture.project;
        async move {
            handle(
                &shared,
                AutomationRequest::Disable {
                    project,
                    automation: name("job"),
                },
            )
            .await
        }
    });
    settle().await;
    assert!(!disabling.is_finished(), "disable didn't wait for the gate");
    assert_eq!(fixture.view("job").await.state, AutomationState::On);

    drop(held);
    disabling.await.unwrap().unwrap();

    assert_eq!(fixture.view("job").await.state, AutomationState::Off);
}

#[tokio::test]
async fn a_run_now_queued_behind_a_disable_is_refused_and_records_nothing() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    let gate = fixture.shared.automations.gate(fixture.project);
    let held = gate.lock().await;
    let shared = std::sync::Arc::clone(&fixture.shared);
    let project = fixture.project;
    let disabling = tokio::spawn({
        let shared = std::sync::Arc::clone(&shared);
        async move {
            handle(
                &shared,
                AutomationRequest::Disable {
                    project,
                    automation: name("job"),
                },
            )
            .await
        }
    });
    settle().await;
    let running = tokio::spawn(async move {
        handle(
            &shared,
            AutomationRequest::RunNow {
                project,
                automation: name("job"),
            },
        )
        .await
    });
    settle().await;

    drop(held);
    disabling.await.unwrap().unwrap();
    let refused = running.await.unwrap();

    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(fixture.runs("job"), 0);
}

#[tokio::test]
async fn a_command_reverted_after_a_change_stays_changed_until_the_user_enables_it_again() {
    let fixture = Fixture::new(&one("echo one")).await;
    fixture.enable_declared("job").await;

    fixture.merge(&one("echo two"));
    assert_eq!(
        fixture.refresh().await.automations[0].state,
        AutomationState::Changed
    );
    fixture.merge(&one("echo one"));
    let reverted = fixture.refresh().await;

    assert_eq!(reverted.automations[0].state, AutomationState::Changed);
    assert_eq!(
        fixture.run_now("job").await.unwrap_err(),
        AutomationFailure::Changed {
            automation: name("job")
        }
    );
    fixture.enable_declared("job").await;
    assert_eq!(fixture.view("job").await.state, AutomationState::On);
}

#[tokio::test]
async fn run_now_while_an_update_installs_names_the_update() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    let updates = &fixture.shared.updates;
    updates.set_enabled(true);
    updates.set_state_for_test(UpdateState::Ready {
        version: "0.3.1".into(),
    });
    let restart = InstallAction::Restart {
        approved: 0,
        desktop: None,
    };
    assert_eq!(updates.reserve_for_test("0.3.1", restart, || 0), Ok(true));

    let refused = handle(
        &fixture.shared,
        AutomationRequest::RunNow {
            project: fixture.project,
            automation: name("job"),
        },
    )
    .await;

    assert!(
        matches!(refused, Err(Failure::UpdateInProgress)),
        "{refused:?}"
    );
}

#[tokio::test]
async fn run_now_with_the_remote_down_records_a_failed_fetch_and_shows_failing() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    fixture.at(T0 + 5 * MINUTE);
    git(
        &fixture.users_checkout(),
        &["remote", "set-url", "origin", "/nonexistent/remote.git"],
    );

    let refused = fixture.run_now("job").await.unwrap_err();

    assert!(
        matches!(refused, AutomationFailure::NoCheckout { .. }),
        "{refused:?}"
    );
    let run = fixture.latest("job").unwrap();
    assert_eq!(run.outcome, RunOutcome::FetchFailed);
    assert_eq!(
        run.cause,
        ensemblr_core::automation::interval::Cause::RunNow
    );
    assert_eq!(
        fixture.view("job").await.last_fired_at,
        Some(T0 + 5 * MINUTE)
    );
    assert_eq!(fixture.view("job").await.state, AutomationState::Failing);
}

#[tokio::test]
async fn a_failing_automation_stays_failing_while_a_retry_waits_or_is_cancelled() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    git(
        &fixture.users_checkout(),
        &["remote", "set-url", "origin", "/nonexistent/remote.git"],
    );
    fixture.tick(T0 + MINUTE + 1_000).await;
    assert_eq!(fixture.view("job").await.state, AutomationState::Failing);

    let retry = ensemblr_protocol::AutomationRunView {
        id: AutomationRunId::from_uuid(uuid::Uuid::now_v7()),
        automation: name("job"),
        cause: ensemblr_core::automation::interval::Cause::RunNow,
        outcome: RunOutcome::Queued,
        queued_at: T0 + 2 * MINUTE,
        started_at: None,
        ended_at: None,
        exit_code: None,
        reason: None,
        pickup: None,
    };
    crate::automation::run::record(&fixture.shared, fixture.project, &retry, T0 + 2 * MINUTE)
        .unwrap_or_else(|_| panic!("record"));

    assert_eq!(fixture.view("job").await.state, AutomationState::Failing);
}

#[tokio::test]
async fn turning_a_failing_automation_off_and_on_still_shows_failing_until_a_run_succeeds() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    git(
        &fixture.users_checkout(),
        &["remote", "set-url", "origin", "/nonexistent/remote.git"],
    );
    fixture.tick(T0 + MINUTE + 1_000).await;
    assert_eq!(fixture.view("job").await.state, AutomationState::Failing);

    fixture
        .request(AutomationRequest::Disable {
            project: fixture.project,
            automation: name("job"),
        })
        .await
        .unwrap();
    let off = fixture.view("job").await;
    assert_eq!(off.state, AutomationState::Off);
    assert_eq!(off.last_fired_at, None, "an old firing is shown while off");
    fixture.enable("job", command_of(&off)).await.unwrap();
    assert_eq!(
        fixture.view("job").await.state,
        AutomationState::Failing,
        "turning it off and on cleared the failure"
    );

    git(
        &fixture.users_checkout(),
        &[
            "remote",
            "set-url",
            "origin",
            fixture.remote().to_str().unwrap(),
        ],
    );
    fixture.tick(T0 + 2 * MINUTE + 2_000).await;
    fixture.wait_ended("job").await;

    assert_eq!(fixture.view("job").await.state, AutomationState::On);
}

#[tokio::test]
async fn a_fetch_error_says_only_the_operation_the_branch_and_the_exit_status() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    git(
        &fixture.users_checkout(),
        &[
            "remote",
            "set-url",
            "origin",
            "/nonexistent/hunter2-remote-key.git",
        ],
    );

    fixture.tick(T0 + MINUTE + 1_000).await;

    let reason = fixture.latest("job").unwrap().reason.unwrap();
    let shown = fixture.list().await.fetch_error.unwrap();
    for text in [&reason, &shown] {
        assert!(!text.contains("hunter2-remote-key"), "{text}");
        assert!(!text.contains("nonexistent"), "{text}");
        assert!(text.contains("couldn't fetch the branch main"), "{text}");
        assert!(text.contains("git fetch exited with"), "{text}");
    }
}

#[tokio::test]
async fn a_fetch_error_never_carries_a_remote_url_with_userinfo() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    fixture.merge(&format!(
        "[git]\nremote_origin = \"http://deploy:hunter2@127.0.0.1:1/team/repo.git\"\nbranch_from = \"main\"\n\n{}",
        one("echo hello")
    ));
    fixture.refresh().await;

    fixture.tick(T0 + MINUTE + 1_000).await;

    let reason = fixture.latest("job").unwrap().reason.unwrap();
    let shown = fixture.list().await.fetch_error.unwrap();
    for text in [&reason, &shown] {
        assert!(!text.contains("hunter2"), "{text}");
        assert!(!text.contains("127.0.0.1"), "{text}");
        assert!(text.contains("couldn't fetch the branch main"), "{text}");
    }
}

#[tokio::test]
async fn a_run_now_that_fetches_a_changed_command_tells_the_subscribers() {
    let fixture = Fixture::new(&one("echo one")).await;
    fixture.enable_declared("job").await;
    let (subscription, mut received) = subscriber(1, 1, 16);
    fixture.shared.live.hub.subscribe_summaries(subscription);
    fixture.shared.live.hub.flush();
    updates(&mut received);

    fixture.merge(&one("echo two"));
    let refused = fixture.run_now("job").await.unwrap_err();
    fixture.shared.live.hub.flush();

    assert!(
        matches!(refused, AutomationFailure::Changed { .. }),
        "{refused:?}"
    );
    let last = updates(&mut received)
        .into_iter()
        .filter_map(|update| match update {
            Update::Automation(AutomationUpdate::Changed(list)) => Some(list),
            _ => None,
        })
        .next_back()
        .expect("the changed command was never pushed");
    assert_eq!(last.automations[0].state, AutomationState::Changed);
    assert_eq!(command_of(&last.automations[0]), "echo two");
}

#[tokio::test]
async fn a_fetch_whose_settings_cannot_be_kept_fails_and_changes_nothing() {
    let fixture = Fixture::new(&one("echo one")).await;
    fixture.enable_declared("job").await;
    fixture
        .shared
        .state
        .store()
        .local(|sql| {
            sql.execute("DROP TABLE automation_checkout", [])?;
            Ok(())
        })
        .unwrap();

    fixture.merge(&one("echo two"));
    let list = fixture.refresh().await;

    assert!(list.fetch_error.is_some(), "{list:?}");
    assert_eq!(command_of(&list.automations[0]), "echo one");
    let approved =
        crate::automation::store::enabled(&fixture.shared.state.store(), fixture.project).unwrap();
    assert!(!approved[&name("job")].invalidated);
}

#[tokio::test]
async fn settings_that_are_not_utf8_are_refused_and_declare_nothing_new() {
    let fixture = Fixture::new(&one("echo one")).await;
    fixture.enable_declared("job").await;

    let mut bytes = one("echo one").into_bytes();
    bytes.extend_from_slice(
        b"[automations.other]\nevery = \"1m\"\ncommand = \"echo \xff\"\ntimeout = \"30s\"\n",
    );
    fixture.merge_bytes(&bytes);
    let list = fixture.refresh().await;

    assert!(
        list.fetch_error
            .is_some_and(|error| error.contains("UTF-8")),
        "the invalid bytes were accepted"
    );
    assert_eq!(list.automations.len(), 1);
}

#[tokio::test]
async fn the_verified_settings_are_kept_exactly_as_the_blob_holds_them() {
    let text = format!("{}\n\n", one("echo one"));
    let fixture = Fixture::new(&text).await;

    fixture.refresh().await;

    let (_, kept) =
        crate::automation::store::checkout(&fixture.shared.state.store(), fixture.project)
            .unwrap()
            .unwrap();
    assert_eq!(kept, text);
}

#[tokio::test]
async fn a_ref_lookup_that_never_answers_is_a_fetch_failure() {
    let fixture = Fixture::with_git(&one("echo one"), true).await;
    fixture.enable_declared("job").await;
    fixture.hang_lookups();

    let started = std::time::Instant::now();
    let list = fixture.refresh().await;

    assert!(started.elapsed() < std::time::Duration::from_secs(20));
    assert!(
        list.fetch_error
            .is_some_and(|error| error.contains("couldn't read")),
        "the lookup was waited for"
    );
}
