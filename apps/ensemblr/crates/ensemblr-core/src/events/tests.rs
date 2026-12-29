//! The events' folds, and the log's older shapes.

use super::{NamedBy, ProjectEvent, WorkspaceEvent, fold_project, fold_workspace};
use crate::control::Lineage;
use crate::modes::{ModeEvent, SessionModes};
use crate::permission::PermissionMode;
use crate::review::merge::LinkedIssue;
use crate::timeline::TimelineSeq;
use crate::{
    BaseBranch, BoardColumn, BranchName, HarnessId, Lifecycle, NameState, Ownership, Project,
    ProjectId, ProjectName, SessionRecord, Source, Tracker, Workspace, WorkspaceId, WorkspaceName,
};

/// The Project and Workspace ids the events here name.
fn ids() -> (ProjectId, WorkspaceId) {
    (
        "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap(),
        "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f".parse().unwrap(),
    )
}

/// The event that creates the Workspace of `ids`.
fn created() -> WorkspaceEvent {
    WorkspaceEvent::Created {
        pickup: None,
        project: ids().0,
        name: WorkspaceName::new("poulenc").unwrap(),
        naming: NameState {
            placeholder: true,
            ..NameState::default()
        },
        branch: BranchName::new("octocat/poulenc").unwrap(),
        ownership: Ownership::Cut,
        base: Some(BaseBranch::new("main").unwrap()),
        source: Source::DefaultBranch,
        column: BoardColumn::InProgress,
        issues: Vec::new(),
    }
}

/// Returns the Workspace `events` fold into, if any.
fn fold(events: &[WorkspaceEvent]) -> Option<Workspace> {
    events
        .iter()
        .fold(None, |state, event| fold_workspace(state, ids().1, event))
}

#[test]
fn created_makes_a_live_unpinned_workspace() {
    let workspace = fold(&[created()]).unwrap();

    assert_eq!(workspace.id, ids().1);
    assert_eq!(workspace.project, ids().0);
    assert_eq!(workspace.name.as_str(), "poulenc");
    assert!(workspace.naming.placeholder);
    assert!(!workspace.pinned);
    assert_eq!(workspace.lifecycle, Lifecycle::Live);
}

#[test]
fn a_created_event_without_issues_reads_and_writes_the_same_bytes() {
    let written = concat!(
        r#"{"type":"created","project":"0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e","#,
        r#""name":"poulenc","naming":{"placeholder":true,"provisional":false,"named":false},"#,
        r#""branch":"octocat/poulenc","ownership":"cut","base":"main","#,
        r#""source":{"kind":"default_branch"},"column":"in_progress"}"#
    );
    let read: WorkspaceEvent = serde_json::from_str(written).unwrap();
    assert_eq!(read, created());
    assert_eq!(serde_json::to_string(&created()).unwrap(), written);
}

#[test]
fn a_batchs_issues_are_recorded_and_folded() {
    let issue = LinkedIssue {
        url: "https://github.com/acme/app/issues/3".to_owned(),
        tracker: Tracker::Github {
            number: 3,
            id: Some("I_3".to_owned()),
        },
    };
    let WorkspaceEvent::Created {
        project,
        name,
        naming,
        branch,
        ownership,
        base,
        source,
        column,
        ..
    } = created()
    else {
        panic!("not created")
    };
    let event = WorkspaceEvent::Created {
        pickup: None,
        project,
        name,
        naming,
        branch,
        ownership,
        base,
        source,
        column,
        issues: vec![issue.clone()],
    };
    let text = serde_json::to_string(&event).unwrap();
    let read: WorkspaceEvent = serde_json::from_str(&text).unwrap();
    assert_eq!(fold(&[read]).unwrap().issues, [issue]);
}

#[test]
fn an_event_before_created_is_dropped() {
    assert_eq!(fold(&[WorkspaceEvent::Restored]), None);
    assert_eq!(
        fold(&[WorkspaceEvent::PinChanged { pinned: true }, created()]).map(|w| w.pinned),
        Some(false)
    );
}

#[test]
fn a_second_created_changes_nothing() {
    let pinned = [created(), WorkspaceEvent::PinChanged { pinned: true }];
    let again = [&pinned[..], &[created()]].concat();

    assert_eq!(fold(&again), fold(&pinned));
}

#[test]
fn archive_and_restore_flip_the_lifecycle() {
    let archived = [
        created(),
        WorkspaceEvent::Archived {
            branch_deleted: false,
        },
    ];
    let restored = [&archived[..], &[WorkspaceEvent::Restored]].concat();

    assert_eq!(fold(&archived).unwrap().lifecycle, Lifecycle::Archived);
    assert_eq!(fold(&restored).unwrap().lifecycle, Lifecycle::Live);
}

/// Projects lock changes only while archived and clears the lock on Restore.
#[test]
fn archive_lock_follows_the_lifecycle() {
    let lock = WorkspaceEvent::LockChanged { locked: true };
    let unlock = WorkspaceEvent::LockChanged { locked: false };
    let archive = WorkspaceEvent::Archived {
        branch_deleted: false,
    };

    assert!(!fold(&[created(), lock.clone()]).unwrap().locked);
    assert!(
        fold(&[created(), archive.clone(), lock.clone()])
            .unwrap()
            .locked
    );
    assert!(
        !fold(&[created(), archive.clone(), lock.clone(), unlock])
            .unwrap()
            .locked
    );
    assert!(
        !fold(&[created(), archive, lock, WorkspaceEvent::Restored])
            .unwrap()
            .locked
    );
}

#[test]
fn deleted_ends_it() {
    assert_eq!(fold(&[created(), WorkspaceEvent::Deleted]), None);
}

#[test]
fn column_pin_and_base_changes_apply() {
    let workspace = fold(&[
        created(),
        WorkspaceEvent::ColumnChanged {
            column: BoardColumn::InReview,
            rank: "V".to_owned(),
        },
        WorkspaceEvent::PinChanged { pinned: true },
        WorkspaceEvent::BaseChanged { base: None },
    ])
    .unwrap();

    assert_eq!(workspace.column, BoardColumn::InReview);
    assert_eq!(workspace.rank, "V");
    assert!(workspace.pinned);
    assert_eq!(workspace.base, None);
}

#[test]
fn each_namer_leaves_its_own_name_state() {
    let named = |by| {
        fold(&[
            created(),
            WorkspaceEvent::Named {
                name: Some(WorkspaceName::new("Dark mode").unwrap()),
                branch: Some(BranchName::new("octocat/dark-mode").unwrap()),
                by,
            },
        ])
        .unwrap()
    };
    let state = |placeholder, provisional, named| NameState {
        placeholder,
        provisional,
        named,
    };

    assert_eq!(
        named(NamedBy::Provisional).naming,
        state(false, true, false)
    );
    assert_eq!(named(NamedBy::Agent).naming, state(false, false, true));
    assert_eq!(named(NamedBy::User).naming, state(false, false, false));
    assert_eq!(named(NamedBy::User).name.as_str(), "Dark mode");
    assert_eq!(named(NamedBy::User).branch.as_str(), "octocat/dark-mode");
}

#[test]
fn a_name_without_a_branch_keeps_the_branch() {
    let workspace = fold(&[
        created(),
        WorkspaceEvent::Named {
            name: Some(WorkspaceName::new("Dark mode").unwrap()),
            branch: None,
            by: NamedBy::User,
        },
    ])
    .unwrap();

    assert_eq!(workspace.branch.as_str(), "octocat/poulenc");
}

#[test]
fn an_opened_session_is_recorded_once() {
    let session = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap();
    let opened = |model: &str| WorkspaceEvent::SessionOpened {
        session,
        harness: HarnessId::Fake,
        model: Some(model.to_owned()),
        thinking: None,
        harness_session: None,
        branch_of: None,
        modes: SessionModes::OFF,
        lineage: Lineage::ROOT,
        worktree: None,
    };

    let workspace = fold(&[created(), opened("fake/mix-a"), opened("fake/mix-b")]).unwrap();

    assert_eq!(
        workspace.sessions.get(&session),
        Some(&SessionRecord::opened(
            HarnessId::Fake,
            Some("fake/mix-a".to_owned())
        ))
    );
    assert_eq!(workspace.sessions.len(), 1);
}

#[test]
fn a_promoted_sub_agent_becomes_a_root_of_its_own() {
    let parent = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap();
    let session = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d72".parse().unwrap();
    let leaf = Lineage::spawned(
        parent,
        Some(&Lineage::spawned(
            parent,
            Some(&Lineage::ROOT),
            true,
            crate::control::SpawnKind::Child,
        )),
        true,
        crate::control::SpawnKind::Child,
    );
    assert_eq!(leaf.depth, 2);
    let opened = WorkspaceEvent::SessionOpened {
        session,
        harness: HarnessId::Fake,
        model: None,
        thinking: None,
        harness_session: None,
        branch_of: None,
        modes: SessionModes::OFF,
        lineage: leaf,
        worktree: None,
    };

    let workspace = fold(&[
        created(),
        opened,
        WorkspaceEvent::SessionPromoted { session },
    ])
    .unwrap();

    assert_eq!(workspace.sessions[&session].lineage, Lineage::ROOT);
}

#[test]
fn a_sessions_later_events_change_its_record() {
    let session = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap();
    let thread = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d71".parse().unwrap();
    let opened = WorkspaceEvent::SessionOpened {
        session,
        harness: HarnessId::Codex,
        model: None,
        thinking: None,
        harness_session: None,
        branch_of: None,
        // A stale spawn that states both opens in Plan Mode.
        modes: SessionModes {
            plan: true,
            afk: true,
        },
        lineage: Lineage::ROOT,
        worktree: None,
    };

    let inherited = fold(&[created(), opened.clone()]).unwrap();
    assert_eq!(
        inherited.sessions[&session].modes,
        SessionModes {
            plan: true,
            afk: false
        }
    );
    let workspace = fold(&[
        created(),
        opened,
        WorkspaceEvent::Mode(ModeEvent::ModesChanged {
            session,
            modes: SessionModes {
                plan: false,
                afk: true,
            },
        }),
        WorkspaceEvent::SessionHarnessStarted {
            session,
            harness_session: thread,
        },
        WorkspaceEvent::SessionResumable { session },
        WorkspaceEvent::SessionRenamed {
            session,
            name: "Parser".to_owned(),
        },
        WorkspaceEvent::SessionRead {
            session,
            through: TimelineSeq(7),
        },
        WorkspaceEvent::SessionRead {
            session,
            through: TimelineSeq(3),
        },
        WorkspaceEvent::SessionMoved {
            session,
            rank: "V".to_owned(),
        },
        WorkspaceEvent::SessionClosed {
            session,
            at: Some(1_700_000_000_000),
        },
        WorkspaceEvent::PermissionModeChanged {
            mode: Some(PermissionMode::ReadOnly),
        },
    ])
    .unwrap();

    let record = &workspace.sessions[&session];
    assert_eq!(record.harness_session, Some(thread));
    assert!(record.resumable);
    assert_eq!(record.name.as_deref(), Some("Parser"));
    assert_eq!(record.read_through, TimelineSeq(7));
    assert_eq!(record.rank, "V");
    assert!(record.closed);
    assert_eq!(record.closed_at, Some(1_700_000_000_000));
    assert!(record.modes.afk && !record.modes.plan);
    assert_eq!(workspace.permission_mode, Some(PermissionMode::ReadOnly));
}

#[test]
fn a_project_is_registered_then_removed() {
    let (id, _) = ids();
    let registered = ProjectEvent::Registered {
        name: ProjectName::new("concierge").unwrap(),
        remote: Some("octocat/concierge".to_owned()),
    };

    let project = fold_project(None, id, &registered);

    assert_eq!(
        project,
        Some(Project {
            id,
            name: ProjectName::new("concierge").unwrap(),
            remote: Some("octocat/concierge".to_owned()),
        })
    );
    assert_eq!(fold_project(project, id, &ProjectEvent::Removed), None);
}

#[test]
fn an_event_is_written_tagged_by_its_type() {
    let json = serde_json::to_value(WorkspaceEvent::PinChanged { pinned: true }).unwrap();

    assert_eq!(
        json,
        serde_json::json!({ "type": "pin_changed", "pinned": true })
    );
}

#[test]
fn a_reopened_session_is_open_again_and_an_old_close_has_no_time() {
    let session = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap();
    let opened = WorkspaceEvent::SessionOpened {
        session,
        harness: HarnessId::Codex,
        model: None,
        thinking: None,
        harness_session: None,
        branch_of: None,
        modes: SessionModes::OFF,
        lineage: Lineage::ROOT,
        worktree: None,
    };
    // Written before the time was recorded.
    let old: WorkspaceEvent = serde_json::from_value(serde_json::json!({
        "type": "session_closed",
        "session": session,
    }))
    .unwrap();
    let closed = fold(&[created(), opened.clone(), old]).unwrap();
    assert!(closed.sessions[&session].closed);
    assert_eq!(closed.sessions[&session].closed_at, None);

    let reopened = fold(&[
        created(),
        opened,
        WorkspaceEvent::SessionClosed {
            session,
            at: Some(5),
        },
        WorkspaceEvent::SessionReopened { session },
    ])
    .unwrap();
    let record = &reopened.sessions[&session];
    assert!(!record.closed);
    assert_eq!(record.closed_at, None);
}

#[test]
fn a_worktree_event_folds_into_the_workspaces_children_and_an_old_open_is_in_the_root() {
    use crate::bundle::GitOid;
    use crate::worktree::{WorktreeEvent, WorktreeName, WorktreeState};

    let worktree = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d80".parse().unwrap();
    let cut = WorkspaceEvent::Worktree(WorktreeEvent::Cut {
        worktree,
        name: WorktreeName::new("Parser").unwrap(),
        slug: "parser".to_owned(),
        branch: BranchName::new("octocat/poulenc--parser").unwrap(),
        fork: GitOid::parse(&"a".repeat(40)).unwrap(),
        cut_by: None,
    });
    let discarded = WorkspaceEvent::Worktree(WorktreeEvent::Discarded { worktree });
    let workspace = fold(&[created(), cut.clone()]).unwrap();
    assert_eq!(workspace.live_children().count(), 1);
    let workspace = fold(&[created(), cut, discarded]).unwrap();
    assert_eq!(workspace.live_children().count(), 0);
    assert_eq!(
        workspace.children[&worktree].state,
        WorktreeState::Discarded
    );

    let session = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d71".parse().unwrap();
    let old: WorkspaceEvent = serde_json::from_value(serde_json::json!({
        "type": "session_opened",
        "session": session,
        "harness": "fake",
        "model": null,
    }))
    .unwrap();
    let opened = fold(&[created(), old]).unwrap();
    assert_eq!(opened.sessions[&session].worktree, None);
}
