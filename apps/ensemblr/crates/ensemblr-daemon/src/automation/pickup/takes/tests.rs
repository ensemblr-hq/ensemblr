//! Publication identity, repair and persistence checks.

use super::*;
use crate::config::Config;
use ensemblr_core::fleet::{Listen, ListenSetting};
use ensemblr_core::paths::Places;
use ensemblr_protocol::FleetRequest;

/// Saves `sources` under `repository` as what `project` of `shared` takes.
pub(crate) async fn put(
    shared: &Shared,
    project: ProjectId,
    repository: Option<String>,
    sources: BTreeSet<TakesFrom>,
) {
    let turn = Arc::clone(&shared.fleet.change).lock_owned().await;
    store::edit(shared, &turn, |projects| {
        projects.insert(
            project,
            Resolved {
                repository,
                sources,
            },
        );
    })
    .unwrap();
}

/// A prune waits for a Session that is opening, which holds the change lock.
#[tokio::test]
async fn a_prune_waits_for_a_session_that_is_opening() {
    let temp = tempfile::tempdir().unwrap();
    let shared = Shared::open(Config {
        harnesses: false,
        ..Config::new(Places::under(temp.path())).without_file_watching()
    })
    .unwrap();
    let session = SessionId::from_uuid(uuid::Uuid::now_v7());
    let turn = runner::still(&shared, runner::membership(&shared)).await;
    let domains = BTreeSet::from([TakesFrom::Forge {
        repository: "git.example/fable/library".into(),
    }]);
    shared
        .state
        .store()
        .local(|sql| capture(sql, session, &domains))
        .unwrap();

    let mut round = Box::pin(before_stop(&shared));
    let first = futures_util::poll!(round.as_mut());

    assert!(first.is_pending());
    let kept = shared.state.store().read(captures).unwrap();
    assert_eq!(kept.get(&session), Some(&domains));
    drop(turn);
    round.await.unwrap();
    assert!(shared.state.store().read(captures).unwrap().is_empty());
}

/// Checks that persisted issue pages identify the original forge repository.
#[test]
fn old_forge_work_uses_the_issue_page_including_gitlab_parents() {
    let github = Tracker::Github {
        number: 42,
        id: None,
    };
    let gitlab = Tracker::Gitlab { iid: 42, id: None };
    assert_eq!(
        issue_source(&github, "https://github.com/Studio/Build/issues/42"),
        Some(TakesFrom::Forge {
            repository: "github.com/studio/build".to_owned()
        })
    );
    assert_eq!(
        issue_source(&gitlab, "https://git.example/studio/parent/-/issues/42"),
        Some(TakesFrom::Forge {
            repository: "git.example/studio/parent".to_owned()
        })
    );
}

/// Checks that unknown trackers and ambiguous pages provide no publication identity.
#[test]
fn unknown_old_work_and_ambiguous_pages_stay_uncovered() {
    assert_eq!(
        issue_source(&Tracker::Other, "https://example.test/issue/42"),
        None
    );
    assert_eq!(
        issue_source(
            &Tracker::Github {
                number: 42,
                id: None
            },
            "https://github.com/studio/build/issues/42?different=1"
        ),
        None
    );
}

/// Checks that withdrawing one clone preserves another clone in the same repository.
#[tokio::test]
async fn withdrawing_one_clone_keeps_the_other_clones_sources() {
    let temp = tempfile::tempdir().unwrap();
    let shared = Shared::open(Config {
        harnesses: false,
        ..Config::new(Places::under(temp.path())).without_file_watching()
    })
    .unwrap();
    requests::handle(
        &shared,
        FleetRequest::SetListen {
            setting: ListenSetting {
                mode: Listen::Off,
                port: None,
            },
        },
    )
    .await
    .unwrap();
    requests::handle(&shared, FleetRequest::Join).await.unwrap();
    let a = ProjectId::from_uuid(uuid::Uuid::now_v7());
    let b = ProjectId::from_uuid(uuid::Uuid::now_v7());
    let first = TakesFrom::Forge {
        repository: "git.example/studio/first".to_owned(),
    };
    let second = TakesFrom::Forge {
        repository: "git.example/studio/second".to_owned(),
    };
    for (project, source) in [(a, first.clone()), (b, second.clone())] {
        let repository = Some("git.example/studio/clone".to_owned());
        put(&shared, project, repository, BTreeSet::from([source])).await;
    }
    let me = shared.fleet.secret().unwrap().public();
    let mut next = shared.fleet.list();
    assert!(augment(&shared, &mut next).unwrap());
    assert_eq!(
        next.takes[&me].1["git.example/studio/clone"],
        BTreeSet::from([first, second.clone()])
    );
    let turn = Arc::clone(&shared.fleet.change).lock_owned().await;
    store::edit(&shared, &turn, |projects| projects.remove(&a)).unwrap();
    assert!(augment(&shared, &mut next).unwrap());
    assert_eq!(
        next.takes[&me].1["git.example/studio/clone"],
        BTreeSet::from([second])
    );
}
/// Checks that replacing an idle source releases the shared-issue hold.
#[tokio::test]
async fn a_repaired_idle_source_replaces_the_conflict() {
    let temp = tempfile::tempdir().unwrap();
    let shared = Shared::open(Config {
        harnesses: false,
        ..Config::new(Places::under(temp.path())).without_file_watching()
    })
    .unwrap();
    requests::handle(
        &shared,
        FleetRequest::SetListen {
            setting: ListenSetting {
                mode: Listen::Off,
                port: None,
            },
        },
    )
    .await
    .unwrap();
    requests::handle(&shared, FleetRequest::Join).await.unwrap();
    let project = ProjectId::from_uuid(uuid::Uuid::now_v7());
    let me = shared.fleet.secret().unwrap().public();
    let other = ensemblr_core::fleet::MachineKey([7; 32]);
    let mut next = shared.fleet.list();
    let mut member = next.members[&me].clone();
    member.key = other;
    next.members.insert(other, member);
    let repository = "git.example/studio/clone";
    let team = |id: &str| TakesFrom::LinearTeam {
        organization: "organization".to_owned(),
        id: id.to_owned(),
        name: id.to_owned(),
    };
    next = ensemblr_core::fleet::automations::select(&next, &[], Some(me), me).unwrap();
    next = ensemblr_core::fleet::automations::select(
        &next,
        &["git.example/studio/other".to_owned()],
        Some(other),
        me,
    )
    .unwrap();
    next.takes.insert(
        other,
        (
            1,
            BTreeMap::from([(
                "git.example/studio/other".to_owned(),
                BTreeSet::from([team("T")]),
            )]),
        ),
    );
    for (id, conflicts) in [("T", true), ("U", false)] {
        let sources = BTreeSet::from([team(id)]);
        put(&shared, project, Some(repository.to_owned()), sources).await;
        assert!(augment(&shared, &mut next).unwrap());
        let permission = ensemblr_core::fleet::automations::may_fire(
            &next,
            Some(repository),
            Some(me),
            true,
            &BTreeSet::new(),
        );
        assert_eq!(permission.is_err(), conflicts);
    }
}

/// Checks that Session source snapshots retain exact project domains across restart.
#[test]
fn normal_linear_work_keeps_its_precise_domains_after_restart() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("db");
    let session = SessionId::from_uuid(uuid::Uuid::now_v7());
    let domains = BTreeSet::from([TakesFrom::LinearProject {
        organization: "organization".to_owned(),
        id: "project-a".to_owned(),
        name: "Project A".to_owned(),
        teams: BTreeSet::new(),
    }]);
    {
        let mut store = crate::store::Store::open(&path).unwrap();
        store.local(|sql| capture(sql, session, &domains)).unwrap();
    }
    let store = crate::store::Store::open(&path).unwrap();
    assert_eq!(store.read(captures).unwrap()[&session], domains);
}

/// Snapshot cleanup also applies outside a Fleet after its Workspace has gone.
#[tokio::test]
async fn source_snapshots_go_when_the_session_has_no_live_workspace() {
    let temp = tempfile::tempdir().unwrap();
    let shared = Shared::open(Config {
        harnesses: false,
        ..Config::new(Places::under(temp.path())).without_file_watching()
    })
    .unwrap();
    let session = SessionId::from_uuid(uuid::Uuid::now_v7());
    shared
        .state
        .store()
        .local(|sql| {
            capture(
                sql,
                session,
                &BTreeSet::from([TakesFrom::Forge {
                    repository: "git.example/fable/library".into(),
                }]),
            )
        })
        .unwrap();
    assert!(
        shared
            .state
            .store()
            .read(captures)
            .unwrap()
            .contains_key(&session)
    );
    assert!(before_stop(&shared).await.unwrap());
    assert_eq!(
        shared.state.store().read(captures).unwrap(),
        BTreeMap::new()
    );
}
