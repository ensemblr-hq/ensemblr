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
/// Returns an Ensemblr Project fixture for the supplied identifiers.
fn linked(id: &str, name: &str) -> EnsemblrProjectInfo {
    EnsemblrProjectInfo {
        origin: None,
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
async fn a_tasks_links_cannot_push_its_effective_projects_over_the_limit() {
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
    let projects: Vec<_> = (0..64).map(|n| linked(&n.to_string(), "P")).collect();
    client
        .set_project_ensemblr_projects(project.id, projects)
        .await
        .unwrap();
    client
        .set_task_ensemblr_projects(task.id, vec![linked("0", "Shared")])
        .await
        .unwrap();

    let error = client
        .set_task_ensemblr_projects(task.id, vec![linked("extra", "Extra")])
        .await
        .unwrap_err();

    assert!(refused_as(&error, FailureKind::InvalidRequest), "{error}");
    let tasks = client.list_tasks(false).await.unwrap();
    assert_eq!(
        tasks
            .iter()
            .find(|info| info.id == task.id)
            .unwrap()
            .ensemblr_projects,
        [linked("0", "Shared")]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn filing_a_task_respects_the_effective_link_limit() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let project = client.create_project("Shop", Vec::new()).await.unwrap();
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let projects = (0..64).map(|n| linked(&n.to_string(), "P")).collect();
    client
        .set_project_ensemblr_projects(project.id, projects)
        .await
        .unwrap();
    client
        .set_task_ensemblr_projects(task.id, vec![linked("extra", "Extra")])
        .await
        .unwrap();

    let error = client
        .move_task(task.id, Some(project.id))
        .await
        .unwrap_err();

    assert!(refused_as(&error, FailureKind::InvalidRequest), "{error}");
    let tasks = client.list_tasks(false).await.unwrap();
    let unchanged = tasks.iter().find(|info| info.id == task.id).unwrap();
    assert_eq!(unchanged.project, None);
    assert_eq!(unchanged.ensemblr_projects, [linked("extra", "Extra")]);

    client
        .set_task_ensemblr_projects(task.id, vec![linked("0", "Shared")])
        .await
        .unwrap();
    client.move_task(task.id, Some(project.id)).await.unwrap();
    let tasks = client.list_tasks(false).await.unwrap();
    let filed = tasks.iter().find(|info| info.id == task.id).unwrap();
    assert_eq!(filed.project, Some(project.id));
    assert_eq!(filed.ensemblr_projects, [linked("0", "Shared")]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_projects_links_cannot_push_any_tasks_effective_projects_over_the_limit() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let project = client.create_project("Shop", Vec::new()).await.unwrap();
    let _empty = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Ask,
            Some(project.id),
            Vec::new(),
        )
        .await
        .unwrap();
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
        .set_task_ensemblr_projects(task.id, vec![linked("0", "Shared")])
        .await
        .unwrap();
    let projects: Vec<_> = (0..64).map(|n| linked(&n.to_string(), "P")).collect();
    client
        .set_project_ensemblr_projects(project.id, projects.clone())
        .await
        .unwrap();
    let disjoint = (1..=64).map(|n| linked(&n.to_string(), "P")).collect();

    let error = client
        .set_project_ensemblr_projects(project.id, disjoint)
        .await
        .unwrap_err();

    assert!(refused_as(&error, FailureKind::InvalidRequest), "{error}");
    assert_eq!(
        client.list_projects().await.unwrap()[0].ensemblr_projects,
        projects
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn all_64_effective_links_reach_token_minting_without_truncation() {
    use concierge_client::{ConnectorChangeSpec, ConnectorScope};
    use concierge_core::ConnectorSetting;
    use support::ensemblr::FakeEnsemblr;
    use support::{Fake, HANDSHAKE, REPLY, turn_finished, updates_until};

    let ensemblr = FakeEnsemblr::start().await;
    let ids: Vec<_> = (0..64).map(|n| n.to_string()).collect();
    let known: Vec<_> = ids.iter().map(|id| (id.as_str(), "P")).collect();
    ensemblr.set_projects(&known);
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    let project = client.create_project("Shop", Vec::new()).await.unwrap();
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project.id),
            Vec::new(),
        )
        .await
        .unwrap()
        .id;
    client
        .set_project_ensemblr_projects(
            project.id,
            ids[..32].iter().map(|id| linked(id, "P")).collect(),
        )
        .await
        .unwrap();
    client
        .set_task_ensemblr_projects(task, ids[31..].iter().map(|id| linked(id, "P")).collect())
        .await
        .unwrap();
    client
        .set_connectors(
            ConnectorScope::Task { task },
            false,
            vec![ConnectorChangeSpec {
                connector: Some("ensemblr".into()),
                setting: Some(ConnectorSetting::Allowed),
            }],
        )
        .await
        .unwrap();
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message(task, "start", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    assert_eq!(ensemblr.mint_scopes(), [ids]);
    assert_ne!(harness.ensemblr_tokens().last().unwrap(), "unset");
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
