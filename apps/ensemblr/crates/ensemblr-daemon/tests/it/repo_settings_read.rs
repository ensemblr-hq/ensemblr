//! A Project's settings for the Repo panes (phase 15 §1.10): every key in
//! every layer, the personal ones phase 15 adds set through
//! `SetPersonalSetting` and kept across a restart, a Workspace's own file
//! read when one is named, and the checkout never written.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;

use crate::support::{Fixture, add_project, create, new_workspace};
use ensemblr_core::integrations::{IssueLink, LinkChange, LinkKind, LinkTracker};
use ensemblr_core::layers::prompts::PromptKey;
use ensemblr_core::layers::{PersonalSetting, Provenance};
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::settings::{FILE, RunIcon};
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::settings::{
    LayerValue, RepoFile, RepoKey, RepoKeyView, RepoSettingsView, SettingsRequest, SettingsResponse,
};
use ensemblr_protocol::{
    IntegrationsRequest, IntegrationsResponse, LinkSource, Request, Response, SourceRequest,
    TrackerLinksInfo,
};
use serde_json::json;

const CONCIERGE: &str =
    include_str!("../../../ensemblr-core/tests/fixtures/concierge.settings.toml");

async fn view(
    daemon: &InProcess,
    project: ProjectId,
    workspace: Option<WorkspaceId>,
) -> RepoSettingsView {
    match daemon
        .request(Request::Settings(SettingsRequest::ReadRepoSettings {
            project,
            workspace,
        }))
        .await
        .unwrap()
    {
        Response::Settings(SettingsResponse::RepoSettings { view }) => *view,
        other => panic!("{other:?}"),
    }
}

fn key(view: &RepoSettingsView, key: RepoKey) -> &RepoKeyView {
    view.keys.iter().find(|shown| shown.key == key).unwrap()
}

async fn set(daemon: &InProcess, project: ProjectId, setting: PersonalSetting) {
    let answer = daemon
        .request(Request::SetPersonalSetting { project, setting })
        .await;
    assert_eq!(answer, Ok(Response::Done));
}

#[tokio::test]
async fn personal_keys_are_kept_and_read_in_their_layers() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await.id;
    for setting in [
        PersonalSetting::RemoteOrigin(Some("upstream".to_owned())),
        PersonalSetting::ArchiveAfterMerge(Some(true)),
        PersonalSetting::PermissionMode(Some(PermissionMode::ReadOnly)),
        PersonalSetting::PromptCreatePr(Some("Add a test plan.".to_owned())),
    ] {
        set(&daemon, project, setting).await;
    }
    daemon.close();

    let daemon = fixture.open();
    let shown = view(&daemon, project, None).await;

    let personal = |value| {
        Some(LayerValue {
            provenance: Provenance::Personal,
            value,
        })
    };
    assert_eq!(
        key(&shown, RepoKey::RemoteOrigin).effective,
        personal(json!("upstream"))
    );
    assert_eq!(
        key(&shown, RepoKey::ArchiveAfterMerge).effective,
        personal(json!(true))
    );
    assert_eq!(
        key(&shown, RepoKey::PermissionMode).effective,
        personal(json!("read-only"))
    );
    assert_eq!(
        key(&shown, RepoKey::Prompt(PromptKey::CreatePr)).effective,
        personal(json!("Add a test plan."))
    );
    assert_eq!(shown.file, RepoFile::Parsed);
    assert_eq!(shown.workspace, None);
    daemon.close();
}

#[tokio::test]
async fn a_named_workspaces_file_is_the_one_read() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await.id;
    let (workspace, _) = create(
        &daemon,
        new_workspace(project, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    let worktree = fixture.worktree(&workspace);
    fs::write(worktree.join(FILE), CONCIERGE).unwrap();
    let checkout_before = fs::read_to_string(fixture.root.join(FILE)).unwrap();

    let shown = view(&daemon, project, Some(workspace.id)).await;

    assert_eq!(shown.path, worktree.join(FILE));
    assert_eq!(shown.diagnostics, []);
    let names: Vec<&str> = shown
        .scripts
        .run
        .iter()
        .map(|script| script.name.as_str())
        .collect();
    assert_eq!(names.len(), 8, "{names:?}");
    assert_eq!(shown.scripts.run[0].icon, RunIcon::ShieldCheck);
    assert!(shown.infisical.is_some());
    assert_eq!(
        key(&shown, RepoKey::SetupScript).effective,
        Some(LayerValue {
            provenance: Provenance::Committed,
            value: json!("nix develop -c just setup"),
        })
    );
    assert_eq!(
        fs::read_to_string(fixture.root.join(FILE)).unwrap(),
        checkout_before
    );
    daemon.close();
}

#[tokio::test]
async fn a_device_at_the_settings_path_reads_as_missing() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await.id;
    // The fixture's checkout holds a settings file already: swap it for the device.
    fs::remove_file(fixture.root.join(FILE)).unwrap();
    std::os::unix::fs::symlink("/dev/zero", fixture.root.join(FILE)).unwrap();

    let view = view(&daemon, project, None).await;

    assert_eq!(view.file, RepoFile::Missing);
    daemon.close();
}

#[tokio::test]
async fn a_workspace_without_a_worktreeinclude_shows_the_checkouts() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await.id;
    let (workspace, _) = create(
        &daemon,
        new_workspace(project, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    fs::write(fixture.root.join(".worktreeinclude"), "local.env\n").unwrap();

    let shown = view(&daemon, project, Some(workspace.id)).await;

    assert_eq!(
        key(&shown, RepoKey::FilesToCopy).effective,
        Some(LayerValue {
            provenance: Provenance::WorktreeInclude,
            value: json!(["local.env"]),
        })
    );
    daemon.close();
}

#[tokio::test]
async fn picked_issue_links_win_over_the_file_and_survive_a_restart() {
    let fixture = Fixture::new();
    fs::create_dir_all(fixture.root.join(".ensemblr")).unwrap();
    let file = "[linear]\nteams = [\"ENG\"]\n\n[kaneo]\nprojects = [\"web\"]\n";
    fs::write(fixture.root.join(FILE), file).unwrap();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await.id;
    let next = IssueLink {
        kind: LinkKind::Project,
        id: "next".to_owned(),
        name: "Ensemblr Next".to_owned(),
        teams: Vec::new(),
    };
    let answer = daemon
        .request(Request::Integrations(
            IntegrationsRequest::ChangeIssueLinks {
                project,
                tracker: LinkTracker::Linear,
                change: LinkChange::Add { link: next },
            },
        ))
        .await;
    assert_eq!(answer, Ok(Response::Done));
    daemon.close();

    let daemon = fixture.open();
    let answer = daemon
        .request(Request::Integrations(IntegrationsRequest::IssueLinks {
            project,
        }))
        .await;

    let Ok(Response::Integrations(IntegrationsResponse::IssueLinks { info })) = answer else {
        panic!("not the links: {answer:?}")
    };
    let ids = |part: &TrackerLinksInfo| -> Vec<String> {
        part.rows.iter().map(|row| row.id.clone()).collect()
    };
    assert_eq!(info.linear.source, LinkSource::PickedOverFile);
    assert_eq!(ids(&info.linear), ["ENG", "next"]);
    assert_eq!(info.kaneo.source, LinkSource::File);
    assert_eq!(ids(&info.kaneo), ["web"]);
    daemon.close();
}
