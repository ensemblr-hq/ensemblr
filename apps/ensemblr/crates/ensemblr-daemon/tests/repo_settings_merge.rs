//! The three-way merge that publishes the root checkout's stranded
//! `.ensemblr/settings.toml` edits onto a live Workspace (phase 15 §2.6,
//! plan §5 A11), and Restore, over the real files of the concierge and
//! ensemblr repositories (ADR 0107).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;
use std::path::{Path, PathBuf};

use ensemblr_core::ProjectId;
use ensemblr_core::settings::FILE;
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::settings::{
    DiffLineKind, MergePreview, MergeToken, SettingsFailure, SettingsRequest, SettingsResponse,
};
use ensemblr_protocol::{Failure, Request, Response, SourceRequest, WorkspaceSummary};
use support::{Fixture, add_project, create, git, new_workspace};

const CONCIERGE: &str = include_str!("../../ensemblr-core/tests/fixtures/concierge.settings.toml");
const ENSEMBLR: &str =
    include_str!("../../ensemblr-core/tests/fixtures/ensemblr-0.2.settings.toml");

/// A daemon with the fixture's Project, its checkout's `HEAD` holding
/// `committed`, and one live Workspace whose file holds `committed` too.
struct World {
    fixture: Fixture,
    daemon: InProcess,
    project: ProjectId,
    workspace: WorkspaceSummary,
    worktree: PathBuf,
}

async fn world(committed: &str) -> World {
    let fixture = Fixture::new();
    write(&fixture.root, committed);
    git(&fixture.root, &["add", "--all"]);
    git(
        &fixture.root,
        &["commit", "--quiet", "--message", "settings"],
    );
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await.id;
    let (workspace, _) = create(
        &daemon,
        new_workspace(project, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    let worktree = fixture.worktree(&workspace);
    write(&worktree, committed);
    World {
        fixture,
        daemon,
        project,
        workspace,
        worktree,
    }
}

fn write(dir: &Path, text: &str) {
    fs::create_dir_all(dir.join(".ensemblr")).unwrap();
    fs::write(dir.join(FILE), text).unwrap();
}

fn read(dir: &Path) -> String {
    fs::read_to_string(dir.join(FILE)).unwrap()
}

async fn settings(
    daemon: &InProcess,
    request: SettingsRequest,
) -> Result<SettingsResponse, Failure> {
    match daemon.request(Request::Settings(request)).await? {
        Response::Settings(response) => Ok(response),
        other => panic!("not a settings answer: {other:?}"),
    }
}

impl World {
    async fn preview(&self) -> MergePreview {
        match settings(
            &self.daemon,
            SettingsRequest::PreviewSettingsMerge {
                project: self.project,
                workspace: self.workspace.id,
            },
        )
        .await
        .unwrap()
        {
            SettingsResponse::SettingsMergePreview { preview } => preview,
            other => panic!("{other:?}"),
        }
    }

    async fn publish(&self, token: MergeToken) -> Result<PathBuf, Failure> {
        match settings(
            &self.daemon,
            SettingsRequest::PublishSettingsMerge { token },
        )
        .await?
        {
            SettingsResponse::SettingsPublished { snapshot } => Ok(snapshot),
            other => panic!("{other:?}"),
        }
    }

    async fn restore(&self) -> Result<PathBuf, Failure> {
        match settings(
            &self.daemon,
            SettingsRequest::RestoreRootSettings {
                project: self.project,
            },
        )
        .await?
        {
            SettingsResponse::SettingsRestored { snapshot } => Ok(snapshot),
            other => panic!("{other:?}"),
        }
    }

    async fn stranded(&self) -> bool {
        match settings(
            &self.daemon,
            SettingsRequest::ReadRepoSettings {
                project: self.project,
                workspace: None,
            },
        )
        .await
        .unwrap()
        {
            SettingsResponse::RepoSettings { view } => view.stranded,
            other => panic!("{other:?}"),
        }
    }
}

/// `text` with one more run script at its end.
fn with_script(text: &str) -> String {
    format!(
        "{text}\n[scripts.run.bench]\ncommand = \"nix develop -c just bench\"\nicon = \"gauge\"\n"
    )
}

#[tokio::test]
async fn stranded_root_edits_publish_onto_the_workspace() {
    let world = world(CONCIERGE).await;
    let edited = with_script(CONCIERGE);
    write(&world.fixture.root, &edited);

    assert!(world.stranded().await);
    let MergePreview::Clean { token, diff } = world.preview().await else {
        panic!("not a clean merge");
    };
    assert!(
        diff.iter()
            .any(|line| line.kind == DiffLineKind::Added && line.text.contains("just bench"))
    );
    let snapshot = world.publish(token).await.unwrap();

    assert_eq!(read(&world.worktree), edited);
    assert!(read(&world.worktree).starts_with("#:schema "));
    assert_eq!(
        read(&world.fixture.root),
        edited,
        "the checkout's copy stays"
    );
    assert_eq!(fs::read_to_string(&snapshot).unwrap(), CONCIERGE);
    assert!(snapshot.starts_with(world.fixture.places.data_dir.join("settings-snapshots")));
    assert_eq!(world.preview().await, MergePreview::NothingToMerge);
    world.daemon.close();
}

#[tokio::test]
async fn a_conflict_leaves_both_files_untouched() {
    let world = world(ENSEMBLR).await;
    let ours = ENSEMBLR.replace("bun run check && bun run typecheck", "bun run check");
    let theirs = ENSEMBLR.replace("bun run check && bun run typecheck", "bun run lint");
    write(&world.worktree, &ours);
    write(&world.fixture.root, &theirs);

    let preview = world.preview().await;
    let refused = world
        .publish(MergeToken(format!(
            "{}.{}.0000000000000000",
            world.project, world.workspace.id
        )))
        .await;

    assert_eq!(preview, MergePreview::Conflicted { count: 1 });
    assert_eq!(
        refused,
        Err(Failure::Settings(SettingsFailure::PreviewStale))
    );
    assert_eq!(
        (read(&world.worktree), read(&world.fixture.root)),
        (ours, theirs)
    );
    world.daemon.close();
}

#[tokio::test]
async fn a_stale_preview_is_refused() {
    let world = world(CONCIERGE).await;
    write(&world.fixture.root, &with_script(CONCIERGE));
    let MergePreview::Clean { token, .. } = world.preview().await else {
        panic!("not a clean merge");
    };
    let moved = CONCIERGE.replace("icon = \"monitor\"", "icon = \"cpu\"");
    write(&world.worktree, &moved);

    assert_eq!(
        world.publish(token).await,
        Err(Failure::Settings(SettingsFailure::PreviewStale))
    );
    assert_eq!(read(&world.worktree), moved);
    world.daemon.close();
}

#[tokio::test]
async fn restore_is_refused_when_staged() {
    let world = world(CONCIERGE).await;
    let edited = with_script(CONCIERGE);
    write(&world.fixture.root, &edited);
    git(&world.fixture.root, &["add", FILE]);

    let refused = world.restore().await;
    git(&world.fixture.root, &["restore", "--staged", FILE]);
    let snapshot = world.restore().await.unwrap();

    assert_eq!(
        refused,
        Err(Failure::Settings(
            SettingsFailure::RootSettingsStagedOrConflicted
        ))
    );
    assert_eq!(read(&world.fixture.root), CONCIERGE);
    assert_eq!(fs::read_to_string(snapshot).unwrap(), edited);
    assert!(!world.stranded().await);
    world.daemon.close();
}

#[tokio::test]
async fn the_root_checkout_is_never_a_merge_target() {
    let world = world(CONCIERGE).await;
    let other = add_project(&world.daemon, &world.fixture.seed).await.id;

    let refused = settings(
        &world.daemon,
        SettingsRequest::PreviewSettingsMerge {
            project: other,
            workspace: world.workspace.id,
        },
    )
    .await;

    assert_eq!(
        refused,
        Err(Failure::UnknownWorkspace {
            workspace: world.workspace.id
        })
    );
    world.daemon.close();
}

#[tokio::test]
async fn a_clean_textual_merge_that_is_not_toml_is_a_conflict() {
    let base = "# shared\n\n\n\n\n\n\n\n# end\n";
    let world = world(base).await;
    let ours = format!("[scripts]\nsetup = \"a\"\n{base}");
    let theirs = format!("{base}[scripts]\nsetup = \"b\"\n");
    write(&world.worktree, &ours);
    write(&world.fixture.root, &theirs);

    assert_eq!(world.preview().await, MergePreview::Conflicted { count: 1 });
    assert_eq!(read(&world.worktree), ours);
    world.daemon.close();
}

#[tokio::test]
async fn a_workspace_file_that_does_not_parse_is_never_merged_over() {
    let broken = "[scripts\nsetup = \"a\"\n";
    let world = world(broken).await;
    // The checkout fixed it; the Workspace still holds HEAD's broken text.
    write(&world.fixture.root, CONCIERGE);

    let previewed = settings(
        &world.daemon,
        SettingsRequest::PreviewSettingsMerge {
            project: world.project,
            workspace: world.workspace.id,
        },
    )
    .await;

    assert!(
        matches!(previewed, Err(Failure::SettingsUnparseable { .. })),
        "{previewed:?}"
    );
    assert_eq!(read(&world.worktree), broken);
    world.daemon.close();
}

#[tokio::test]
async fn restore_removes_a_root_file_that_head_never_tracked() {
    let fixture = Fixture::new();
    // The fixture's HEAD tracks a settings file: drop it from HEAD.
    git(&fixture.root, &["rm", "--quiet", "--force", FILE]);
    git(
        &fixture.root,
        &["commit", "--quiet", "--message", "untrack settings"],
    );
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await.id;
    write(&fixture.root, CONCIERGE);

    let restored = settings(&daemon, SettingsRequest::RestoreRootSettings { project })
        .await
        .unwrap();

    let SettingsResponse::SettingsRestored { snapshot } = restored else {
        panic!("{restored:?}");
    };
    assert_eq!(fs::read_to_string(snapshot).unwrap(), CONCIERGE);
    assert!(!fixture.root.join(FILE).exists());
    daemon.close();
}
