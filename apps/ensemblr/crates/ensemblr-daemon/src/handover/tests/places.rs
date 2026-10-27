//! A Project another Machine opened, here (plan §2.5.3 #1).

use std::sync::Arc;

use ensemblr_core::ProjectId;
use ensemblr_protocol::{Failure, Response, SyncFailure, SyncResponse};

use super::super::rows;
use super::super::{clone_project, map_project};
use super::{HandoverError, Machine, PartReason, Server, git, origin, round};

#[tokio::test]
async fn a_project_from_another_machine_is_mapped_to_a_clone_of_its_remote_or_cloned() {
    let temp = tempfile::tempdir().unwrap();
    let top = temp.path();
    let server = Arc::new(Server::default());
    let origin = origin(top);
    let (one, two, three) = (
        Machine::new(top, "one", &origin, &server),
        Machine::new(top, "two", &origin, &server),
        Machine::new(top, "three", &origin, &server),
    );
    let project = one.add_project().await;
    let workspace = one.create(project).await;
    one.store(workspace, PartReason::Release)
        .await
        .unwrap()
        .unwrap();
    round(&one, &two);
    round(&one, &three);

    let not_here = two.apply(workspace).await;
    let elsewhere = top.join("elsewhere");
    super::clone_of(&origin, &elsewhere);
    git(
        &elsewhere,
        &[
            "remote",
            "set-url",
            "origin",
            "https://github.com/someone/else.git",
        ],
    );
    let wrong = map_project(&two.shared, project, elsewhere).await;
    let unknown = map_project(
        &two.shared,
        ProjectId::from_uuid(uuid::Uuid::now_v7()),
        two.root.clone(),
    )
    .await;
    let mapped = map_project(&two.shared, project, two.root.clone()).await;
    let again = map_project(&two.shared, project, two.root.clone()).await;
    let cloned = clone_project(&three.shared, project).await;

    assert!(
        matches!(&not_here, Err(HandoverError::ProjectNotHere { remote }) if remote.as_deref() == Some("octocat/demo")),
        "{not_here:?}"
    );
    assert!(
        matches!(wrong, Err(Failure::InvalidRequest { .. })),
        "{wrong:?}"
    );
    assert!(
        matches!(unknown, Err(Failure::Sync(SyncFailure::Unknown { .. }))),
        "{unknown:?}"
    );
    for answer in [mapped, again, cloned] {
        assert!(
            matches!(answer, Ok(Response::Sync(SyncResponse::ProjectHere { project: here })) if here == project),
            "{answer:?}"
        );
    }
    assert_eq!(
        two.shared.state.records().projects[&project].place.path,
        std::fs::canonicalize(&two.root).unwrap()
    );
    let place = three.shared.state.records().projects[&project]
        .place
        .clone();
    assert!(place.cloned);
    // Canonical on both sides: macOS's temporary directory is behind a link.
    let repos = std::fs::canonicalize(three.top.join("dirs/root/repos")).unwrap();
    assert!(
        std::fs::canonicalize(&place.path)
            .unwrap()
            .starts_with(&repos),
        "{}",
        place.path.display()
    );
    assert!(two.apply(workspace).await.is_ok());
    assert!(three.apply(workspace).await.is_ok());
    assert!(
        rows::row(&three.shared, workspace)
            .unwrap()
            .digest
            .is_some()
    );
}
