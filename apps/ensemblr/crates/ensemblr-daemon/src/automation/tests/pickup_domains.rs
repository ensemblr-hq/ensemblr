//! Saved domains, snapshots, drained ids and charges, as turn-ons, runs,
//! archives and removals change them.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::automations::{Held, TakesFrom, select};
use ensemblr_core::{ProjectId, Source};
use ensemblr_protocol::{AutomationFailure, AutomationRequest};

use super::fixture::{Fixture, name, one, settings};
use super::pickup::{PICKUP, ended, picking, ready, run};
use super::pickup_interrupted::alone;
use super::pickup_publication_events::published;
use super::pickup_publications::join;
use crate::PATIENCE;
use crate::automation::pickup::takes;
use crate::fleet::runner;
use crate::shared::Shared;
use crate::state::lock;
use crate::store::put_local_setting;
use crate::workspaces;

/// Has `fixture`'s fake `gh` stop at each `call`, its first two arguments.
/// Returns the file it makes when it gets there and the one it waits for.
pub(super) fn block_gh(fixture: &Fixture, call: &str) -> (PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let bin = fixture.temp.path().join("bin");
    let (started, release) = (bin.join("started"), bin.join("release"));
    std::fs::rename(bin.join("gh"), bin.join("gh-real")).unwrap();
    let script = format!(
        "#!/bin/sh\nif [ \"$1 $2\" = '{call}' ]; then : > '{}'; while [ ! -e '{}' ]; do sleep 0.02; done; fi\nexec '{}' \"$@\"\n",
        started.display(),
        release.display(),
        bin.join("gh-real").display(),
    );
    std::fs::write(bin.join("gh"), script).unwrap();
    std::fs::set_permissions(bin.join("gh"), std::fs::Permissions::from_mode(0o755)).unwrap();
    (started, release)
}

/// Waits until `met` holds, failing with `why`.
pub(super) async fn until(why: &str, met: impl Fn() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !met() {
        assert!(Instant::now() < deadline, "{why}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Waits until no refresh and no drain of `fixture`'s daemon is under way.
async fn quiet(fixture: &Fixture) {
    let automations = &fixture.shared.automations;
    until("a refresh or a drain never ended", || {
        lock(&automations.takes_refreshing).is_empty()
            && lock(&automations.takes_draining).is_empty()
    })
    .await;
}

/// Sets the local setting `key` of `shared` to `value`.
fn set(shared: &Shared, key: &str, value: Option<&str>) {
    shared
        .state
        .store()
        .local(|sql| put_local_setting(sql, key, value))
        .unwrap();
}

/// Moves the clone of `fixture`'s Project away and has the daemon forget what it
/// read there, as a restart does.
fn without_clone(fixture: &Fixture) {
    let away = fixture.temp.path().join("unavailable-clone");
    std::fs::rename(fixture.users_checkout(), away).unwrap();
    runner::forget_origins(&fixture.shared);
}

/// Whether `source` is the one published for work nobody can attribute.
fn is_unknown(source: &TakesFrom) -> bool {
    matches!(source, TakesFrom::Forge { repository } if repository.is_empty())
}

#[tokio::test]
async fn a_failed_prune_never_fails_a_finished_archive() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One")]);
    let (_, report) = run(&fixture).await;
    set(&fixture.shared, "fleet.pickup_sources", Some("broken"));

    let event = WorkspaceEvent::Deleted;
    let workspace = report.started[0].workspace;
    let recorded = workspaces::record(&fixture.shared, workspace, &event, |_sql| Ok(()));

    assert!(recorded.is_ok(), "{recorded:?}");
}

#[tokio::test]
async fn a_run_turned_off_while_it_searches_publishes_nothing_again() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One")]);
    fixture.enable_declared("build").await;
    alone(&fixture).await;
    let (started, release) = block_gh(&fixture, "issue list");
    fixture.run_now("build").await.unwrap();
    until("the run never searched", || started.exists()).await;

    fixture
        .request(AutomationRequest::Disable {
            project: fixture.project,
            automation: name("build"),
        })
        .await
        .unwrap();
    until("turning it off withdrew nothing", || {
        published(&fixture).is_empty()
    })
    .await;
    std::fs::write(release, "").unwrap();
    let (_, report) = ended(&fixture).await;

    assert_eq!(report.started, []);
    assert_eq!(published(&fixture), std::collections::BTreeMap::new());
}

#[tokio::test]
async fn a_run_keeps_the_domains_of_a_tracker_that_is_disconnected() {
    let fixture = picking(&format!("{PICKUP}[linear]\nteams = [\"ENG\"]\n")).await;
    fixture.enable_declared("build").await;
    alone(&fixture).await;
    let team = TakesFrom::LinearTeam {
        organization: "fable".to_owned(),
        id: "eng".to_owned(),
        name: "ENG".to_owned(),
    };
    takes::tests::put(
        &fixture.shared,
        fixture.project,
        runner::repository(&fixture.shared, fixture.project).unwrap(),
        BTreeSet::from([team.clone()]),
    )
    .await;

    fixture.run_now("build").await.unwrap();
    ended(&fixture).await;

    let rows = published(&fixture);
    assert!(
        rows.values().any(|sources| sources.contains(&team)),
        "{rows:?}"
    );
}

#[tokio::test]
async fn saved_work_is_told_by_its_stored_repository_when_the_clone_and_charge_are_gone() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One")]);
    run(&fixture).await;
    join(&fixture.shared).await;
    takes::refresh(&fixture.shared, fixture.project)
        .await
        .unwrap();
    let repository = runner::repository(&fixture.shared, fixture.project).unwrap();
    fixture
        .shared
        .state
        .store()
        .local(|sql| Ok(sql.execute("DELETE FROM automation_charges", [])?))
        .unwrap();

    without_clone(&fixture);
    let mut list = fixture.shared.fleet.list();
    let covered = takes::augment(&fixture.shared, &mut list).unwrap();

    let me = fixture.shared.fleet.secret().unwrap().public();
    let rows = &list.takes[&me].1;
    assert!(covered, "{rows:?}");
    assert!(rows.contains_key(&repository.unwrap_or_default()));
    assert!(!rows.values().flatten().any(is_unknown), "{rows:?}");
}

#[tokio::test]
async fn a_refused_turn_on_takes_its_sources_back() {
    let fixture = picking(PICKUP).await;
    alone(&fixture).await;
    let list = fixture.refresh().await;
    let shown = list.shown_of(&fixture.view("build").await.action);
    fixture.merge(&PICKUP.replace("/build", "/changed"));

    let refused = fixture
        .request(AutomationRequest::Enable {
            project: fixture.project,
            automation: name("build"),
            shown,
        })
        .await;

    assert!(
        matches!(refused, Err(AutomationFailure::CommandChanged { .. })),
        "{refused:?}"
    );
    assert!(
        published(&fixture).is_empty()
            || !lock(&fixture.shared.automations.takes_refreshing).is_empty(),
        "nothing takes the refused pickup's sources back"
    );
    until("the refused pickup kept its sources", || {
        published(&fixture).is_empty()
    })
    .await;
}

#[tokio::test]
async fn turning_on_with_a_missing_clone_says_so_and_so_does_the_list() {
    let fixture = picking(PICKUP).await;
    join(&fixture.shared).await;
    let list = fixture.refresh().await;
    let shown = list.shown_of(&fixture.view("build").await.action);
    without_clone(&fixture);

    let refused = fixture
        .request(AutomationRequest::Enable {
            project: fixture.project,
            automation: name("build"),
            shown,
        })
        .await;

    assert!(
        matches!(
            refused,
            Err(AutomationFailure::Held {
                held: Held::RepositoryUnreadable,
                ..
            })
        ),
        "{refused:?}"
    );
    assert!(fixture.list().await.repository_unreadable);
}

#[tokio::test]
async fn a_session_without_a_snapshot_is_not_polled_while_its_pickup_is_on() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One")]);
    run(&fixture).await;
    alone(&fixture).await;
    takes::refresh(&fixture.shared, fixture.project)
        .await
        .unwrap();
    set(&fixture.shared, "fleet.pickup_sources", None);

    assert!(takes::before_stop(&fixture.shared).await.unwrap());

    assert!(lock(&fixture.shared.automations.takes_draining).is_empty());
}

#[tokio::test]
async fn work_nobody_can_attribute_is_named_by_its_workspace() {
    let (log, _logging) = super::pickup::logging();
    let fixture = picking(&format!("{PICKUP}max_active = 2\n")).await;
    ready(&fixture, &[(1, "One"), (2, "Two")]);
    let (_, report) = run(&fixture).await;
    let me = join(&fixture.shared).await;
    set(&fixture.shared, "fleet.pickup_sources", None);
    let workspaces: Vec<_> = report.started.iter().map(|one| one.workspace).collect();
    assert_eq!(workspaces.len(), 2);
    let called = {
        let mut records = fixture.shared.state.records_mut();
        let called = records.workspaces[&workspaces[0]].workspace.name.clone();
        for workspace in &workspaces {
            let entry = records.workspaces.get_mut(workspace).unwrap();
            entry.workspace.source = Source::DefaultBranch;
            entry.workspace.issues.clear();
            entry.workspace.name = called.clone();
        }
        called.to_string()
    };

    assert!(!takes::before_stop(&fixture.shared).await.unwrap());
    assert!(!takes::before_stop(&fixture.shared).await.unwrap());

    let list = fixture.shared.fleet.list();
    assert!(list.takes[&me].1[&called].iter().any(is_unknown));
    let logged = log.text();
    let warned: Vec<_> = logged
        .lines()
        .filter(|line| line.contains("can't tell which issues"))
        .collect();
    assert_eq!(warned.len(), 2, "{logged}");
    for workspace in workspaces {
        let of = |line: &&&str| {
            line.contains(&workspace.to_string()) && line.contains(&format!("name={called}"))
        };
        assert_eq!(warned.iter().filter(of).count(), 1, "{warned:?}");
    }
}

#[tokio::test]
async fn a_pickup_turned_off_is_drained_while_a_command_stays_on() {
    let command = settings(&[("job", "1h", "true", "1m")]);
    let fixture = picking(&format!("{PICKUP}{command}")).await;
    ready(&fixture, &[(1, "One")]);
    fixture.enable("job", "true").await.unwrap();
    run(&fixture).await;
    alone(&fixture).await;
    fixture
        .request(AutomationRequest::Disable {
            project: fixture.project,
            automation: name("build"),
        })
        .await
        .unwrap();
    quiet(&fixture).await;
    set(&fixture.shared, "fleet.pickup_sources", None);

    takes::before_stop(&fixture.shared).await.unwrap();

    assert!(!lock(&fixture.shared.automations.takes_draining).is_empty());
}

#[tokio::test]
async fn work_of_a_repository_that_owes_nothing_is_not_polled() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One")]);
    run(&fixture).await;
    let me = alone(&fixture).await;
    takes::refresh(&fixture.shared, fixture.project)
        .await
        .unwrap();
    quiet(&fixture).await;
    set(&fixture.shared, "fleet.pickup_sources", None);
    let other = MachineKey([9; 32]);
    let moved = ["example.test/studio/api".to_owned()];
    let mut list = fixture.shared.fleet.list();
    let mut member = list.members[&me].clone();
    member.key = other;
    member.environment = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::now_v7());
    list.members.insert(other, member);
    let list = select(&list, &moved, Some(me), me).unwrap();
    let list = select(&list, &moved, Some(other), me).unwrap();
    crate::fleet::requests::commit(&fixture.shared, list)
        .await
        .unwrap();

    takes::before_stop(&fixture.shared).await.unwrap();

    assert!(lock(&fixture.shared.automations.takes_draining).is_empty());
}

#[tokio::test]
async fn drained_ids_go_with_their_workspace() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One")]);
    let (_, report) = run(&fixture).await;
    lock(&fixture.shared.automations.pickup_drained).insert(report.started[0].session);
    let event = WorkspaceEvent::Deleted;
    workspaces::record(
        &fixture.shared,
        report.started[0].workspace,
        &event,
        |_sql| Ok(()),
    )
    .unwrap();

    assert!(takes::before_stop(&fixture.shared).await.unwrap());

    assert!(lock(&fixture.shared.automations.pickup_drained).is_empty());
    assert_eq!(fixture.rows("automation_charges"), 0);
}

#[tokio::test]
async fn an_idle_commands_charge_goes_without_a_fleet_or_a_tracker() {
    let fixture = Fixture::new(&one("true")).await;
    fixture.enable("job", "true").await.unwrap();
    fixture.run_now("job").await.unwrap();
    fixture.wait_ended("job").await;
    assert_eq!(fixture.rows("automation_charges"), 1);

    assert!(takes::before_stop(&fixture.shared).await.unwrap());

    assert_eq!(fixture.rows("automation_charges"), 0);
}

#[tokio::test]
async fn a_removed_projects_domains_go_and_never_come_back() {
    let fixture = picking(PICKUP).await;
    join(&fixture.shared).await;
    let gone = ProjectId::from_uuid(uuid::Uuid::now_v7());
    let source = TakesFrom::Forge {
        repository: "git.example/fable/gone".to_owned(),
    };
    let repository = Some("git.example/fable/gone".to_owned());
    takes::tests::put(&fixture.shared, gone, repository, BTreeSet::from([source])).await;

    assert!(takes::before_stop(&fixture.shared).await.unwrap());

    assert_eq!(published(&fixture), std::collections::BTreeMap::new());
}
