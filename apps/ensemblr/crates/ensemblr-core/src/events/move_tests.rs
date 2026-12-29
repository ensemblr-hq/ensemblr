//! How a Move's two events fold (ADR 0194).

use super::{WorkspaceEvent, fold_workspace};
use crate::{
    BaseBranch, BoardColumn, BranchName, EnvironmentId, Lifecycle, MoveId, MovedTo, NameState,
    Ownership, ProjectId, Source, Workspace, WorkspaceId, WorkspaceName,
};

const WORKSPACE: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f";

fn project(n: u8) -> ProjectId {
    format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{n:02x}")
        .parse()
        .unwrap()
}

fn environment(n: u8) -> EnvironmentId {
    format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5e{n:02x}")
        .parse()
        .unwrap()
}

fn mv(n: u8) -> MoveId {
    format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5f{n:02x}")
        .parse()
        .unwrap()
}

fn created(on: ProjectId) -> WorkspaceEvent {
    WorkspaceEvent::Created {
        pickup: None,
        project: on,
        name: WorkspaceName::new("poulenc").unwrap(),
        naming: NameState::default(),
        branch: BranchName::new("octocat/poulenc").unwrap(),
        ownership: Ownership::Cut,
        base: Some(BaseBranch::new("main").unwrap()),
        source: Source::DefaultBranch,
        column: BoardColumn::InProgress,
        issues: Vec::new(),
    }
}

fn archived() -> WorkspaceEvent {
    WorkspaceEvent::Archived {
        branch_deleted: false,
    }
}

fn moved_away(to: u8, by: u8) -> WorkspaceEvent {
    WorkspaceEvent::MovedAway {
        to: environment(to),
        machine: format!("machine {to}"),
        mv: mv(by),
    }
}

fn arrived(on: u8, from: u8, by: u8) -> WorkspaceEvent {
    WorkspaceEvent::Arrived {
        project: project(on),
        from: environment(from),
        mv: mv(by),
    }
}

fn fold(events: &[WorkspaceEvent]) -> Option<Workspace> {
    let id: WorkspaceId = WORKSPACE.parse().unwrap();
    events
        .iter()
        .fold(None, |state, event| fold_workspace(state, id, event))
}

#[test]
fn moved_away_names_where_the_archived_copy_went() {
    let workspace = fold(&[created(project(1)), archived(), moved_away(2, 1)]).unwrap();

    assert_eq!(workspace.lifecycle, Lifecycle::Archived);
    assert_eq!(
        workspace.moved_to,
        Some(MovedTo {
            environment: environment(2),
            machine: "machine 2".to_owned(),
            mv: mv(1),
        })
    );
}

#[test]
fn restoring_a_moved_away_copy_clears_where_it_went() {
    let workspace = fold(&[
        created(project(1)),
        archived(),
        moved_away(2, 1),
        WorkspaceEvent::Restored,
    ])
    .unwrap();

    assert_eq!(workspace.lifecycle, Lifecycle::Live);
    assert_eq!(workspace.moved_to, None);
}

#[test]
fn an_arrival_takes_the_new_project_and_goes_live() {
    // What the target's log holds: the source's events, then its own.
    let workspace = fold(&[
        created(project(1)),
        archived(),
        moved_away(2, 1),
        arrived(9, 1, 1),
    ])
    .unwrap();

    assert_eq!(workspace.project, project(9));
    assert_eq!(workspace.lifecycle, Lifecycle::Live);
    assert_eq!(workspace.moved_to, None);
}

#[test]
fn a_move_back_folds_live_with_the_sources_own_project() {
    // S's events, then T's `Arrived`, then work on T and the way back:
    // T archived and wrote `MovedAway` to S; S takes all of it in and
    // writes its own `Arrived`.
    let workspace = fold(&[
        created(project(1)),
        archived(),
        moved_away(2, 1),
        arrived(9, 1, 1),
        archived(),
        moved_away(1, 2),
        arrived(1, 2, 2),
    ])
    .unwrap();

    assert_eq!(workspace.project, project(1));
    assert_eq!(workspace.lifecycle, Lifecycle::Live);
    assert_eq!(workspace.moved_to, None);
}

#[test]
fn an_arrival_before_created_is_dropped() {
    assert_eq!(fold(&[arrived(9, 1, 1)]), None);
}

#[test]
fn the_two_events_keep_their_wire_form() {
    let events = [moved_away(2, 1), arrived(9, 1, 1)];

    for event in events {
        let json = serde_json::to_value(&event).unwrap();
        assert_eq!(
            serde_json::from_value::<WorkspaceEvent>(json).unwrap(),
            event
        );
    }
    let json = serde_json::to_value(arrived(9, 1, 1)).unwrap();
    assert_eq!(json["type"], "arrived");
    assert_eq!(json["project"], project(9).to_string());
    assert_eq!(json["from"], environment(1).to_string());
    assert_eq!(json["mv"], mv(1).to_string());
    assert_eq!(
        serde_json::to_value(moved_away(2, 1)).unwrap()["type"],
        "moved_away"
    );
}

#[test]
fn a_legacy_pickup_keeps_its_name_when_it_arrives_in_another_project() {
    let mut workspace = fold(&[created(project(1))]).unwrap();
    let automation = crate::AutomationName::new("implement").unwrap();
    let session: crate::SessionId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d02".parse().unwrap();
    let record = crate::SessionRecord {
        lineage: crate::control::Lineage {
            automation: Some(crate::automation::AutomationRef {
                project: project(1),
                automation,
                run: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d03".parse().unwrap(),
                pickup: true,
            }),
            ..crate::control::Lineage::ROOT
        },
        ..crate::SessionRecord::opened(crate::HarnessId::Fake, None)
    };
    workspace.sessions.insert(session, record);
    let arrived = fold_workspace(
        Some(workspace),
        WORKSPACE.parse().unwrap(),
        &arrived(9, 1, 1),
    )
    .unwrap();
    assert_eq!(arrived.project, project(9));
    assert_eq!(arrived.pickup, Some(automation));
}
