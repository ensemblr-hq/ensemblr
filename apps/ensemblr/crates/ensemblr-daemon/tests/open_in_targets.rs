//! Open in through the daemon (phase 15 plan §1.12): the targets list
//! answers from what this session's desktop files offer, editors first,
//! with a primary among them; a target or a Workspace it doesn't know is
//! refused, and nothing is launched. The discovery itself is tested on
//! fixture folders beside its code.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use ensemblr_core::WorkspaceId;
use ensemblr_core::desktop_entry::TargetKind;
use ensemblr_protocol::settings::{LaunchEnv, SettingsFailure, SettingsRequest, SettingsResponse};
use ensemblr_protocol::{Failure, Request, Response, SourceRequest};
use support::{Fixture, add_project, create, new_workspace};

fn open(workspace: WorkspaceId, target: &str) -> Request {
    Request::Settings(SettingsRequest::OpenIn {
        workspace,
        path: None,
        target: target.to_owned(),
        launch: LaunchEnv::default(),
    })
}

#[tokio::test]
async fn an_unknown_target_or_workspace_is_refused_and_the_list_puts_editors_first() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let (workspace, _) = create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    let nowhere = WorkspaceId::from_uuid(uuid::Uuid::now_v7());

    let listed = daemon
        .request(Request::Settings(SettingsRequest::ListOpenTargets {
            rescan: true,
        }))
        .await
        .unwrap();
    let unknown_target = daemon
        .request(open(workspace.id, "no-such-app.desktop"))
        .await;
    let unknown_workspace = daemon.request(open(nowhere, "no-such-app.desktop")).await;

    let Response::Settings(SettingsResponse::OpenTargets { targets, primary }) = listed else {
        panic!("{listed:?}");
    };
    let kinds: Vec<TargetKind> = targets.iter().map(|target| target.kind).collect();
    assert!(kinds.is_sorted(), "{targets:?}");
    assert_eq!(primary.is_some(), !targets.is_empty());
    assert_eq!(
        unknown_target,
        Err(Failure::Settings(SettingsFailure::UnknownOpenTarget {
            id: "no-such-app.desktop".to_owned()
        }))
    );
    assert_eq!(
        unknown_workspace,
        Err(Failure::UnknownWorkspace { workspace: nowhere })
    );
    daemon.close();
}
