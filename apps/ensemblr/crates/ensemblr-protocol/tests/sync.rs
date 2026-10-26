//! Phase 16's wire: every `sync` request, answer, update and code survives
//! a round trip through its shared enum, under the tags step 0 froze.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken sample"
)]

use std::path::PathBuf;

use ensemblr_core::{
    AccountId, BoardColumn, BranchName, EmailAddress, MachineId, ProjectId, ProjectName, SessionId,
    WorkspaceId, WorkspaceName,
};
use ensemblr_protocol::{
    AccountView, Busy, CollaboratorView, Failure, LeaseView, MachineApp, MachineView, OrphanedRef,
    RemoteWorkspace, Request, Response, SyncFailure, SyncOverview, SyncRequest, SyncResponse,
    SyncStatus, SyncUpdate, Update, WorkspaceSyncView,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

fn id<T: std::str::FromStr>(last: u8) -> T
where
    T::Err: std::fmt::Debug,
{
    format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{last:02x}")
        .parse()
        .expect("a sample id")
}

fn email(text: &str) -> EmailAddress {
    EmailAddress::parse(text).expect("a sample address")
}

/// `value` as JSON, which reads back as itself.
fn round_trip<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(value: &T) -> Value {
    let written = serde_json::to_value(value).expect("it serializes");
    let read: T = serde_json::from_value(written.clone()).expect("it reads back");
    assert_eq!(&read, value);
    written
}

fn laptop() -> MachineView {
    MachineView {
        id: id::<MachineId>(0x01),
        name: "laptop (Ensemblr)".to_owned(),
        app: MachineApp::Ensemblr,
        email: None,
    }
}

fn workspace_view() -> WorkspaceSyncView {
    WorkspaceSyncView {
        workspace: id::<WorkspaceId>(0x6f),
        lease: LeaseView::Asking {
            holder: laptop(),
            busy: vec![
                Busy::Turn {
                    session: id::<SessionId>(0x71),
                },
                Busy::RunScript {
                    name: "dev".to_owned(),
                },
                Busy::Setup,
                Busy::Queued { count: 2 },
            ],
            parked: 1,
        },
        orphaned: vec![OrphanedRef {
            name: "refs/ensemblr/orphaned/w/m/20261026T101500Z".to_owned(),
            machine: laptop(),
            at: 1_761_400_000_000,
        }],
        collaborators: vec![CollaboratorView {
            account: id::<AccountId>(0x02),
            email: email("bob@example.com"),
            fingerprint: "ab12 cd34".to_owned(),
            removed: false,
            key_changed: false,
        }],
        remote: Some(RemoteWorkspace {
            project: id(0x60),
            project_name: ProjectName::new("hello").expect("a sample name"),
            name: WorkspaceName::new("poulenc").expect("a sample name"),
            branch: BranchName::new("octocat/poulenc").expect("a sample branch"),
            column: BoardColumn::InProgress,
        }),
    }
}

#[test]
fn every_sync_request_reads_back_under_its_tag() {
    let workspace = id::<WorkspaceId>(0x6f);
    let project = id::<ProjectId>(0x60);
    let server = "https://sync.example.com".to_owned();
    let requests = [
        (SyncRequest::Overview, "overview"),
        (SyncRequest::Subscribe, "subscribe"),
        (
            SyncRequest::RequestSignInCode {
                server: server.clone(),
                email: email("ada@example.com"),
            },
            "request_sign_in_code",
        ),
        (
            SyncRequest::SignIn {
                server,
                email: email("ada@example.com"),
                code: "123 456".to_owned(),
                recovery_key: None,
            },
            "sign_in",
        ),
        (
            SyncRequest::SignOut {
                this_machine_only: true,
            },
            "sign_out",
        ),
        (SyncRequest::SyncNow, "sync_now"),
        (
            SyncRequest::MoveHere {
                workspace,
                stop_work: true,
            },
            "move_here",
        ),
        (SyncRequest::KeepItThere { workspace }, "keep_it_there"),
        (
            SyncRequest::MapProject {
                project,
                path: PathBuf::from("/tmp/clone"),
            },
            "map_project",
        ),
        (
            SyncRequest::CloneProjectHere { project },
            "clone_project_here",
        ),
        (
            SyncRequest::InviteCollaborator {
                workspace,
                email: email("bob@example.com"),
            },
            "invite_collaborator",
        ),
        (
            SyncRequest::RemoveCollaborator {
                workspace,
                account: id(0x02),
            },
            "remove_collaborator",
        ),
    ];
    for (request, tag) in requests {
        assert_eq!(request.subscribes(), tag == "subscribe");
        let written = round_trip(&Request::Sync(request));
        assert_eq!(written["type"], "sync");
        assert_eq!(written["sync"], tag);
    }
}

#[test]
fn every_sync_answer_and_update_reads_back() {
    let account = AccountView {
        server: "https://sync.example.com".to_owned(),
        email: email("ada@example.com"),
        fingerprint: "ab12 cd34".to_owned(),
        this_machine: id(0x01),
        machines: vec![
            laptop(),
            MachineView {
                id: id(0x03),
                name: "desk".to_owned(),
                app: MachineApp::Concierge,
                email: None,
            },
        ],
    };
    let answers = [
        SyncResponse::Overview {
            overview: SyncOverview {
                status: SyncStatus::Synced { at: 1 },
                account: Some(account.clone()),
                workspaces: vec![workspace_view()],
            },
        },
        SyncResponse::CodeSent,
        SyncResponse::SignedIn {
            account: account.clone(),
            recovery_key: Some("RK-1".to_owned()),
        },
        SyncResponse::SignedOut {
            account_deleted: false,
        },
        SyncResponse::Workspace {
            workspace: workspace_view(),
        },
        SyncResponse::ProjectHere { project: id(0x60) },
    ];
    for answer in answers {
        assert_eq!(round_trip(&Response::Sync(answer))["type"], "sync");
    }
    for status in [
        SyncStatus::SignedOut,
        SyncStatus::Syncing,
        SyncStatus::Offline { since: 2 },
        SyncStatus::ClockAhead,
        SyncStatus::ServerTooOld,
        SyncStatus::RestoredFromBackup,
        SyncStatus::SignedOutElsewhere,
    ] {
        round_trip(&Update::Sync(SyncUpdate::StatusChanged {
            status,
            account: None,
        }));
    }
    for lease in [
        LeaseView::Unsynced,
        LeaseView::Here,
        LeaseView::Free,
        LeaseView::Elsewhere { machine: laptop() },
        LeaseView::Moving { from: None },
        LeaseView::Releasing { to: Some(laptop()) },
    ] {
        round_trip(&Update::Sync(SyncUpdate::WorkspacesChanged {
            workspaces: vec![WorkspaceSyncView {
                lease,
                ..workspace_view()
            }],
        }));
    }
}

#[test]
fn a_sync_failure_is_a_code_with_its_problem() {
    let written = round_trip(&Failure::Sync(SyncFailure::BundleTooLarge {
        size: 3,
        limit: 2,
    }));
    assert_eq!(
        written,
        json!({ "code": "sync", "problem": "bundle_too_large", "size": 3, "limit": 2 })
    );
    for failure in [
        SyncFailure::NotSignedIn,
        SyncFailure::ServerTooOld,
        SyncFailure::RecoveryKeyNeeded,
        SyncFailure::OtherAccountsStream,
        SyncFailure::WorkspaceElsewhere { machine: laptop() },
        SyncFailure::ProjectNotHere {
            project: id(0x60),
            remote: Some("octocat/hello".to_owned()),
        },
        SyncFailure::BundleBaseMissing {
            oid: "a".repeat(40),
        },
        SyncFailure::AccountNotFound {
            email: email("cy@example.com"),
        },
    ] {
        let read = round_trip(&Failure::Sync(failure.clone()));
        assert_eq!(read["code"], "sync");
        assert_ne!(failure.to_string(), "");
    }
}
