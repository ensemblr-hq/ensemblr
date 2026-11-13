//! Linked Ensemblr Projects driven through `concierge-client`: a Project's
//! links and a Task's own are kept and listed, a link that can't be one is
//! refused, and Ensemblr's Projects can't be listed while it isn't running.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use concierge_client::{ClientError, EnsemblrProjectInfo, FailureKind};
use concierge_core::{AccessLevel, ApprovalMode};
use support::Harness;

fn linked(id: &str, name: &str) -> EnsemblrProjectInfo {
    EnsemblrProjectInfo {
        id: id.to_owned(),
        name: name.to_owned(),
    }
}

fn refused_as(error: &ClientError, kind: FailureKind) -> bool {
    matches!(error, ClientError::Daemon(failure) if failure.kind == kind)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_projects_links_and_a_tasks_own_are_kept_apart() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let project = client.create_project("Shop", Vec::new()).await.unwrap();
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Ask,
            Some(project.id),
            Vec::new(),
        )
        .await
        .unwrap();

    client
        .set_project_ensemblr_projects(
            project.id,
            vec![linked("web", "Website"), linked("web", "Again")],
        )
        .await
        .unwrap();
    client
        .set_task_ensemblr_projects(task.id, vec![linked(" api ", "API")])
        .await
        .unwrap();

    let projects = client.list_projects().await.unwrap();
    assert_eq!(projects[0].ensemblr_projects, [linked("web", "Website")]);
    let tasks = client.list_tasks(false).await.unwrap();
    let info = tasks.iter().find(|info| info.id == task.id).unwrap();
    assert_eq!(info.ensemblr_projects, [linked("api", "API")]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_without_an_id_or_to_an_unknown_task_is_refused() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    let blank = client
        .set_task_ensemblr_projects(task.id, vec![linked("", "Website")])
        .await
        .unwrap_err();
    let unknown = client
        .set_task_ensemblr_projects(
            "00000000-0000-0000-0000-0000000000ff".parse().unwrap(),
            vec![linked("web", "Website")],
        )
        .await
        .unwrap_err();

    assert!(refused_as(&blank, FailureKind::InvalidRequest), "{blank}");
    assert!(refused_as(&unknown, FailureKind::UnknownTask), "{unknown}");
}

#[tokio::test(flavor = "multi_thread")]
async fn ensemblrs_projects_cant_be_listed_while_it_isnt_running() {
    let harness = Harness::start("");
    let client = harness.client().await;

    let error = client.ensemblr_projects().await.unwrap_err();

    assert!(
        refused_as(&error, FailureKind::EnsemblrUnavailable),
        "{error}"
    );
}
