//! Pickup admission and retained work through the real daemon fixture.

use std::collections::BTreeSet;
use std::time::Duration;

use ensemblr_core::fleet::automations::{self, Held, TakesFrom};
use ensemblr_core::fleet::{Listen, ListenSetting, MachineKey};
use ensemblr_protocol::{AutomationFailure, AutomationRequest, FleetRequest};

use super::fixture::name;
use super::pickup::{PICKUP, picking, ready, run};
use crate::automation::{pickup::takes, store};
use crate::fleet::{requests, runner};

/// Joins the fixture's `shared` without opening a listening socket, returning its key.
pub(super) async fn join(shared: &std::sync::Arc<crate::shared::Shared>) -> MachineKey {
    requests::handle(
        shared,
        FleetRequest::SetListen {
            setting: ListenSetting {
                mode: Listen::Off,
                port: None,
            },
        },
    )
    .await
    .unwrap();
    requests::handle(shared, FleetRequest::Join).await.unwrap();
    shared.fleet.secret().unwrap().public()
}

/// Checks that a Session's captured domain survives a changed current pickup scope.
#[tokio::test]
async fn sources_stay_published_while_work_is_left() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(42, "Ready")]);
    let (_, report) = run(&fixture).await;
    assert_eq!(report.started.len(), 1);
    let me = join(&fixture.shared).await;
    fixture
        .request(AutomationRequest::Disable {
            project: fixture.project,
            automation: name("build"),
        })
        .await
        .unwrap();
    let replacement = TakesFrom::Forge {
        repository: "git.example/studio/new".to_owned(),
    };
    let repository = runner::repository(&fixture.shared, fixture.project).unwrap();
    let sources = BTreeSet::from([replacement.clone()]);
    takes::tests::put(
        &fixture.shared,
        fixture.project,
        repository.clone(),
        sources,
    )
    .await;
    assert!(takes::before_stop(&fixture.shared).await.unwrap());
    let list = fixture.shared.fleet.list();
    assert_eq!(
        list.takes[&me].1[repository.as_deref().unwrap_or_default()],
        BTreeSet::from([
            TakesFrom::Forge {
                repository: "github.com/o/r".to_owned()
            },
            replacement,
        ])
    );
    assert!(
        crate::automation::pickup::holds_an_issue(&fixture.shared, Some(&[fixture.project])).await
    );
}

/// Checks that enabling a pickup refuses the actual daemon approval before storing it.
#[tokio::test]
async fn turning_on_a_clashing_pickup_is_refused_while_waiting_for_a_stop() {
    let fixture = picking(PICKUP).await;
    let shown = fixture.refresh().await;
    let shown = shown.shown_of(&fixture.view("build").await.action);
    let me = join(&fixture.shared).await;
    let previous = MachineKey([8; 32]);
    let other = MachineKey([7; 32]);
    let mut list = fixture.shared.fleet.list();
    let mut member = list.members[&me].clone();
    member.key = other;
    list.members.insert(other, member.clone());
    member.key = previous;
    list.members.insert(previous, member);
    list = automations::select(&list, &[], Some(previous), me).unwrap();
    list = automations::select(&list, &[], Some(me), me).unwrap();
    list = automations::select(
        &list,
        &["git.example/studio/other".to_owned()],
        Some(other),
        me,
    )
    .unwrap();
    for (machine, pick) in automations::stopping(&automations::for_repository(
        &list,
        Some("git.example/studio/other"),
    )) {
        list = automations::stopped(&list, Some("git.example/studio/other"), machine, pick);
    }
    list.takes.insert(
        other,
        (
            1,
            std::collections::BTreeMap::from([(
                "git.example/studio/other".to_owned(),
                BTreeSet::from([TakesFrom::Forge {
                    repository: "github.com/o/r".to_owned(),
                }]),
            )]),
        ),
    );
    {
        let membership = runner::membership(&fixture.shared);
        let _change = runner::still(&fixture.shared, membership).await.unwrap();
        requests::commit(&fixture.shared, list).await.unwrap();
    }
    runner::up_for(&fixture.shared, Duration::from_secs(31));
    let result = fixture
        .request(AutomationRequest::Enable {
            project: fixture.project,
            automation: name("build"),
            shown,
        })
        .await;
    assert!(
        matches!(
            result,
            Err(AutomationFailure::Held {
                held: Held::SharedIssues { .. },
                ..
            })
        ),
        "{result:?}"
    );
    assert!(
        !store::enabled(&fixture.shared.state.store(), fixture.project)
            .unwrap()
            .contains_key(&name("build"))
    );
}

/// Checks that moved work publishes and drains through its current Project despite foreign lineage.
#[tokio::test]
async fn moved_pickup_work_uses_the_current_project_when_its_original_is_absent() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(42, "Ready")]);
    let (_, report) = run(&fixture).await;
    let session = report.started[0].session;
    let original = ensemblr_core::ProjectId::from_uuid(uuid::Uuid::now_v7());
    {
        let mut records = fixture.shared.state.records_mut();
        let entry = records
            .workspaces
            .values_mut()
            .find(|entry| entry.workspace.sessions.contains_key(&session))
            .unwrap();
        assert_eq!(entry.workspace.project, fixture.project);
        let mut record = entry.workspace.sessions[&session].clone();
        record.lineage.automation.as_mut().unwrap().project = original;
        entry.workspace.sessions.insert(session, record);
        assert!(!records.projects.contains_key(&original));
    }
    fixture
        .request(AutomationRequest::Disable {
            project: fixture.project,
            automation: name("build"),
        })
        .await
        .unwrap();
    fixture
        .shared
        .state
        .store()
        .local(|sql| {
            crate::automation::charge::charge(sql, original, Some("git.example/studio/previous"))
        })
        .unwrap();
    let me = join(&fixture.shared).await;
    let mut list = fixture.shared.fleet.list();
    assert!(takes::augment(&fixture.shared, &mut list).unwrap());
    assert!(
        list.takes[&me]
            .1
            .values()
            .any(|sources| sources.contains(&TakesFrom::Forge {
                repository: "github.com/o/r".to_owned(),
            }))
    );
    assert!(
        crate::automation::pickup::holds_an_issue(&fixture.shared, Some(&[fixture.project])).await
    );
    assert!(
        list.takes[&me]
            .1
            .contains_key("git.example/studio/previous")
    );
    assert!(crate::automation::pickup::holds_an_issue(&fixture.shared, Some(&[original])).await);
    super::pickup::labelled(&fixture, 42, &[]);
    tokio::time::timeout(crate::PATIENCE, async {
        loop {
            assert!(takes::before_stop(&fixture.shared).await.unwrap());
            if fixture
                .shared
                .fleet
                .list()
                .takes
                .get(&me)
                .is_none_or(|(_, sources)| sources.is_empty())
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    assert!(
        !crate::automation::pickup::holds_an_issue(&fixture.shared, Some(&[fixture.project])).await
    );
    assert_eq!(
        fixture
            .shared
            .state
            .records()
            .session(session)
            .unwrap()
            .1
            .lineage
            .automation
            .unwrap()
            .project,
        original
    );
}
