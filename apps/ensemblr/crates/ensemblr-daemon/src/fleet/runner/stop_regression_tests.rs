//! Local stop safety and the Fleet merges that must remain possible while draining.

use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::fleet::automations::{for_repository, select, stopped, stopping};
use ensemblr_core::fleet::{FleetMember, MachineKey};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::review::merge::LinkedIssue;
use ensemblr_core::{HarnessId, ProjectId, SessionId, SessionRecord, Tracker};
use ensemblr_fleet::MachineSecret;
use ensemblr_protocol::{AutomationFailure, AutomationRequest, Failure, SessionState};

use super::{answer, settle};
use crate::automation::charge;
use crate::control::ops::workspace::tests::fixture::{Fixture, picked_up_lineage};
use crate::fleet::requests;
use crate::hub::sessions::SessionFeed;
use crate::state::lock;

/// Installs a two-member Fleet on `fixture`, moving its default away from this
/// Machine. Returns the local and remote keys; no background tasks are started.
fn leaving(fixture: &Fixture) -> (MachineKey, MachineKey) {
    let secret = MachineSecret::generate().unwrap();
    let me = secret.public();
    let other = MachineKey([9; 32]);
    let mut list = fixture.shared.fleet.list();
    for key in [me, other] {
        list.members.insert(
            key,
            FleetMember {
                key,
                environment: ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::now_v7()),
                name: format!("{key:?}"),
                added_by: me,
                revision: 1,
                addresses: Vec::new(),
                hostnames: Vec::new(),
                port: 0,
            },
        );
    }
    let list = select(&list, &[], Some(me), me).unwrap();
    let list = select(&list, &[], Some(other), me).unwrap();
    *lock(&fixture.shared.fleet.secret) = Some(Arc::new(secret));
    *lock(&fixture.shared.fleet.list) = list;
    (me, other)
}

/// Returns the fixture Workspace's Project id.
fn project(fixture: &Fixture) -> ProjectId {
    fixture.shared.state.records().workspaces[&fixture.workspace]
        .workspace
        .project
}

/// Records an idle pickup Session in `fixture`, optionally linking a GitHub issue.
/// Returns the Session, whose lineage belongs to the Workspace's actual Project.
fn pickup_session(fixture: &Fixture, issue: bool) -> SessionId {
    let mut lineage = picked_up_lineage();
    lineage.automation.as_mut().unwrap().project = project(fixture);
    let session = fixture.session(lineage, SessionModes::default());
    if issue {
        let mut records = fixture.shared.state.records_mut();
        let entry = records.workspaces.get_mut(&fixture.workspace).unwrap();
        entry.workspace.issues = vec![LinkedIssue {
            url: "https://github.com/acme/app/issues/3".to_owned(),
            tracker: Tracker::Github {
                number: 3,
                id: Some("I_3".to_owned()),
            },
        }];
    }
    session
}

/// A peer's give-up and membership updates remain mergeable with unattributed work.
#[tokio::test]
async fn unknown_work_refuses_self_stop_but_accepts_a_peers_give_up() {
    let fixture = Fixture::new().await;
    pickup_session(&fixture, false);
    assert!(crate::automation::pickup::holds_an_issue(&fixture.shared, None).await);
    let (me, other) = leaving(&fixture);
    let shown = answer(&fixture.shared, AutomationRequest::Host)
        .await
        .unwrap();
    let scopes = shown
        .give_up
        .iter()
        .find(|row| row.machine.key == me)
        .unwrap()
        .scopes
        .clone();
    let result = answer(
        &fixture.shared,
        AutomationRequest::GiveUpMachine { key: me, scopes },
    )
    .await;
    assert!(matches!(
        result,
        Err(Failure::Automation(AutomationFailure::Held {
            held: ensemblr_core::fleet::automations::Held::WaitingFor { machines },
            ..
        })) if machines == vec![me]
    ));
    assert!(settle::settle(&fixture.shared).await);
    let before = fixture.shared.fleet.list();
    assert!(stopping(&before).iter().any(|(key, _)| *key == me));
    let pick = stopping(&before)
        .into_iter()
        .find(|(key, _)| *key == me)
        .unwrap()
        .1;
    let mut remote = stopped(&before, None, me, pick);
    let member = remote.members.get_mut(&other).unwrap();
    member.revision += 1;
    member.name = "updated peer".to_owned();
    requests::merge(&fixture.shared, &remote).await.unwrap();
    let merged = fixture.shared.fleet.list();
    assert!(!stopping(&merged).iter().any(|(key, _)| *key == me));
    assert_eq!(merged.members[&other].name, "updated peer");
    assert!(
        merged.takes[&me]
            .1
            .values()
            .any(|sources| !sources.is_empty())
    );
}

/// A slow tracker does not hold the change lock; a concurrent merge invalidates
/// the pending confirmation instead of allowing it to pay a stale scope set.
#[tokio::test]
async fn give_up_releases_the_change_lock_while_waiting_for_a_tracker() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::with_config(|config| {
        let script = config.places.root.join("blocking-gh");
        std::fs::create_dir_all(&config.places.root).unwrap();
        std::fs::write(&script, "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)).unwrap();
        config.gh = script;
    })
    .await;
    std::fs::write(&fixture.shared.config.gh, "#!/bin/sh\ntouch \"$0.started\"\nwhile [ ! -f \"$0.release\" ]; do sleep 0.02; done\nexit 1\n").unwrap();
    pickup_session(&fixture, true);
    let (me, other) = leaving(&fixture);
    let shown = answer(&fixture.shared, AutomationRequest::Host)
        .await
        .unwrap();
    let scopes = shown
        .give_up
        .iter()
        .find(|row| row.machine.key == me)
        .unwrap()
        .scopes
        .clone();
    let shared = Arc::clone(&fixture.shared);
    let request = tokio::spawn(async move {
        answer(
            &shared,
            AutomationRequest::GiveUpMachine { key: me, scopes },
        )
        .await
    });
    let started = fixture.shared.config.gh.with_extension("started");
    tokio::time::timeout(crate::PATIENCE, async {
        while !started.exists() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let changing = tokio::time::timeout(crate::PATIENCE, fixture.shared.fleet.change.lock()).await;
    std::fs::write(fixture.shared.config.gh.with_extension("release"), "").unwrap();
    let guard = changing.expect("tracker lookup held the Fleet change lock");
    let mut next = fixture.shared.fleet.list();
    let member = next.members.get_mut(&other).unwrap();
    member.revision += 1;
    member.name = "changed during tracker read".to_owned();
    requests::commit(&fixture.shared, next).await.unwrap();
    drop(guard);
    let result = tokio::time::timeout(crate::PATIENCE, request)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        result,
        Err(Failure::Automation(AutomationFailure::SelectionChanged))
    );
    assert!(
        stopping(&fixture.shared.fleet.list())
            .iter()
            .any(|(key, _)| *key == me)
    );
}

/// A Session that works again while its tracker is asked keeps the stop owed,
/// though the tracker says the issue is closed.
#[tokio::test]
async fn a_session_resumed_during_the_tracker_read_keeps_the_stop_owed() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::with_config(|config| {
        let script = config.places.root.join("blocking-gh");
        std::fs::create_dir_all(&config.places.root).unwrap();
        std::fs::write(&script, "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)).unwrap();
        config.gh = script;
    })
    .await;
    let closed = r#"{"number":3,"title":"One","url":"https://github.com/acme/app/issues/3","body":"","state":"CLOSED","assignees":[],"labels":[]}"#;
    std::fs::write(&fixture.shared.config.gh, format!("#!/bin/sh\ntouch \"$0.started\"\nwhile [ ! -f \"$0.release\" ]; do sleep 0.02; done\necho '{closed}'\n")).unwrap();
    let session = pickup_session(&fixture, true);
    let hub = &fixture.shared.live.hub;
    let feed = Arc::new(SessionFeed::new(
        session,
        fixture.workspace,
        SessionRecord::opened(HarnessId::Fake, None),
        SessionState::Idle,
        false,
    ));
    hub.put_session(Arc::clone(&feed));
    let (me, _) = leaving(&fixture);
    let owes = |fixture: &Fixture| {
        let list = fixture.shared.fleet.list();
        stopping(&list).iter().any(|(key, _)| *key == me)
    };
    let shared = Arc::clone(&fixture.shared);
    let round = tokio::spawn(async move { settle::settle(&shared).await });
    let started = fixture.shared.config.gh.with_extension("started");
    tokio::time::timeout(crate::PATIENCE, async {
        while !started.exists() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();

    feed.set_state(hub, SessionState::Running);
    std::fs::write(fixture.shared.config.gh.with_extension("release"), "").unwrap();

    assert!(round.await.unwrap(), "it paid under a working Session");
    assert!(owes(&fixture));
    feed.set_state(hub, SessionState::Idle);
    assert!(!settle::settle(&fixture.shared).await);
    assert!(!owes(&fixture));
}

/// Waits until `paying` holds the change lock of `fixture`, and so, the test
/// holding the items lock, waits for that one.
async fn at_the_items_lock<T>(fixture: &Fixture, paying: &tokio::task::JoinHandle<T>) {
    while fixture.shared.fleet.change.try_lock().is_ok() {
        assert!(!paying.is_finished(), "it never waited for the items lock");
        tokio::task::yield_now().await;
    }
}

/// A Session that resumes after the last look at it, while the stop waits for
/// the items lock, keeps the stop owed, for Give up and for the round.
#[tokio::test]
async fn a_session_resumed_while_the_stop_waits_to_be_installed_keeps_it_owed() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::with_config(|config| {
        let script = config.places.root.join("closed-gh");
        std::fs::create_dir_all(&config.places.root).unwrap();
        let closed = r#"{"number":3,"title":"One","url":"https://github.com/acme/app/issues/3","body":"","state":"CLOSED","assignees":[],"labels":[]}"#;
        let answer = format!("#!/bin/sh\n[ \"$1\" = issue ] || exit 1\necho '{closed}'\n");
        std::fs::write(&script, answer).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)).unwrap();
        config.gh = script;
    })
    .await;
    let session = pickup_session(&fixture, true);
    let hub = &fixture.shared.live.hub;
    let feed = Arc::new(SessionFeed::new(
        session,
        fixture.workspace,
        SessionRecord::opened(HarnessId::Fake, None),
        SessionState::Idle,
        false,
    ));
    hub.put_session(Arc::clone(&feed));
    let (me, _) = leaving(&fixture);
    let owes = || {
        let list = fixture.shared.fleet.list();
        stopping(&list).iter().any(|(key, _)| *key == me)
    };
    let shown = answer(&fixture.shared, AutomationRequest::Host)
        .await
        .unwrap();
    let mine = shown.give_up.into_iter().find(|row| row.machine.key == me);
    let scopes = mine.unwrap().scopes;

    let items = fixture.shared.fleet.items.lock().await;
    let shared = Arc::clone(&fixture.shared);
    let given = tokio::spawn(async move {
        let request = AutomationRequest::GiveUpMachine { key: me, scopes };
        answer(&shared, request).await
    });
    at_the_items_lock(&fixture, &given).await;
    feed.set_state(hub, SessionState::Running);
    drop(items);

    assert!(
        given.await.unwrap().is_err(),
        "it gave up under a working Session"
    );
    assert!(owes());

    feed.set_state(hub, SessionState::Idle);
    let items = fixture.shared.fleet.items.lock().await;
    let shared = Arc::clone(&fixture.shared);
    let round = tokio::spawn(async move { settle::settle(&shared).await });
    at_the_items_lock(&fixture, &round).await;
    feed.set_state(hub, SessionState::Running);
    drop(items);

    assert!(round.await.unwrap(), "it paid under a working Session");
    assert!(owes());

    feed.set_state(hub, SessionState::Idle);
    assert!(!settle::settle(&fixture.shared).await);
    assert!(!owes());
}

/// A tracker's cache that changes wakes no settlement round; a Workspace that
/// goes does.
#[tokio::test]
async fn a_tracker_change_wakes_no_round_and_a_workspace_that_goes_does() {
    use futures_util::FutureExt as _;
    let fixture = Fixture::new().await;
    let wake = &fixture.shared.fleet.runner.settle;
    let _stored = wake.notified().now_or_never();

    crate::automation::pickup::takes::changed(&fixture.shared);

    assert!(wake.notified().now_or_never().is_none());
    let gone = ensemblr_core::events::WorkspaceEvent::Deleted;
    crate::workspaces::record(&fixture.shared, fixture.workspace, &gone, |_sql| Ok(())).unwrap();
    assert!(wake.notified().now_or_never().is_some());
}

/// Changing a real origin cannot release the old scope while its captured
/// command is running; settlement pays it after completion.
#[tokio::test]
async fn a_changed_origin_keeps_its_old_stop_until_the_charged_run_ends() {
    let fixture = Fixture::new().await;
    let (me, other) = leaving(&fixture);
    let old = "example.test/studio/old";
    let new = "example.test/studio/new";
    let project = project(&fixture);
    let root = fixture.shared.state.records().projects[&project]
        .place
        .path
        .clone();
    let set_origin = |url: String| {
        crate::git::read::tests::git(&root, &["config", "remote.origin.url", &url]);
    };
    set_origin(format!("https://{old}.git"));
    assert_eq!(
        super::repository(&fixture.shared, project)
            .unwrap()
            .as_deref(),
        Some(old)
    );
    let list = select(
        &fixture.shared.fleet.list(),
        &[old.to_owned()],
        Some(other),
        me,
    )
    .unwrap();
    *lock(&fixture.shared.fleet.list) = list;
    fixture.shared.state.store().local(|sql| {
        charge::charge(sql, project, Some(old))?;
        sql.execute("INSERT INTO automation_runs (id, project, automation, cause, outcome, queued_at) VALUES (?1, ?2, 'build', 'interval', 'running', 1)", rusqlite::params!["0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d02", project.to_string()])?;
        Ok(())
    }).unwrap();
    set_origin(format!("https://{new}.git"));
    assert_eq!(
        super::repository(&fixture.shared, project)
            .unwrap()
            .as_deref(),
        Some(new)
    );
    assert!(settle::settle(&fixture.shared).await);
    assert!(
        stopping(&for_repository(&fixture.shared.fleet.list(), Some(old)))
            .iter()
            .any(|(key, _)| *key == me)
    );
    fixture
        .shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "UPDATE automation_runs SET outcome = 'succeeded', ended_at = 2",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    settle::settle(&fixture.shared).await;
    assert!(
        !stopping(&for_repository(&fixture.shared.fleet.list(), Some(old)))
            .iter()
            .any(|(key, _)| *key == me)
    );
    assert_eq!(
        super::repository(&fixture.shared, project)
            .unwrap()
            .as_deref(),
        Some(new)
    );
}

/// The unreadable clone belongs to the emitting Machine, even when the default is elsewhere.
#[tokio::test]
async fn an_unreadable_refusal_names_the_machine_with_the_clone() {
    let fixture = Fixture::with_config(|_| {}).await;
    let (me, other) = leaving(&fixture);
    let AutomationFailure::Held {
        machines, selected, ..
    } = super::refusal(
        &fixture.shared,
        ensemblr_core::fleet::automations::Held::RepositoryUnreadable,
    )
    else {
        panic!("held refusal");
    };
    assert_eq!(selected.unwrap().key, other);
    assert_eq!(
        machines
            .iter()
            .map(|machine| machine.key)
            .collect::<Vec<_>>(),
        vec![me]
    );
}
