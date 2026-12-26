//! What a live Child worktree shows and runs (phase 21, ADR 0205), through
//! the daemon's socket: its diff against the root's branch, its terminals
//! and their end with it, and the numbers its row shows after a turn.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::support;
use crate::support::PATIENCE;
use crate::support::control;
use crate::support::terminals;
use std::fs;
use std::path::{Path, PathBuf};

use crate::support::sessions::World as SessionWorld;
use crate::support::{Fixture, git_out};
use crate::worktrees::commit;
use ensemblr_client::{
    BlobPlace, Client, ClientError, Failure, FeedEvent, FileRef, Media, NewWorkspace,
    SourceRequest, TextRef,
};
use ensemblr_core::review::DiffSource;
use ensemblr_core::terminal::TerminalKind;
use ensemblr_core::{RepoPath, WorkspaceId, WorktreeId};
use ensemblr_daemon::Daemon;
use ensemblr_protocol::{DirEntryKind, NewSession, WorktreeSummary};
use serde_json::json;

/// A daemon, a client and a Workspace.
struct World {
    /// Keeps the temporary folder.
    _fixture: Fixture,
    daemon: Daemon,
    client: Client,
    workspace: WorkspaceId,
}

async fn world(fixture: Fixture, fake: bool) -> World {
    let mut config = fixture.config();
    if fake {
        config.fake = Some(support::sessions::fake(1000.0));
    }
    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "worktree test")
        .await
        .unwrap();
    let project = client.add_project(&fixture.root).await.unwrap();
    let workspace = client
        .create_workspace(NewWorkspace {
            id: None,
            project: project.id,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: None,
        })
        .await
        .unwrap()
        .summary
        .id;
    World {
        _fixture: fixture,
        daemon,
        client,
        workspace,
    }
}

impl World {
    async fn cut(&self, name: &str) -> (WorktreeSummary, PathBuf) {
        let cut = self
            .client
            .cut_worktree(self.workspace, name.to_owned())
            .await
            .unwrap();
        let folder = cut.summary.path.clone().expect("a live child has a folder");
        (cut.summary, folder)
    }

    /// Opens a Session on `fake/hello` in the child `worktree`, sent `hi`.
    async fn say_hi_in(&self, worktree: WorktreeId) {
        self.client
            .open_session(NewSession {
                id: None,
                workspace: self.workspace,
                model: Some("fake/hello".to_owned()),
                thinking: None,
                prompt: Some(ensemblr_core::message::Message::text("hi")),
                prompt_id: None,
                modes: None,
                linked: Vec::new(),
                worktree: Some(worktree),
            })
            .await
            .unwrap();
    }

    /// The row of the child `summary` as the list of Workspaces has it.
    async fn child(&self, summary: &WorktreeSummary) -> Option<WorktreeSummary> {
        let all = self.client.list_workspaces(None, false).await.unwrap();
        all.into_iter()
            .find(|workspace| workspace.id == self.workspace)?
            .children
            .into_iter()
            .find(|child| child.id == summary.id)
    }
}

fn path(text: &str) -> RepoPath {
    RepoPath::parse(text).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_childs_diff_lists_its_commit_and_its_uncommitted_file() {
    let world = world(Fixture::new(), false).await;
    let (child, folder) = world.cut("feature").await;
    commit(&folder, "committed.txt", "from the child\n");
    fs::write(folder.join("loose.txt"), "not committed\n").unwrap();

    let commits = world
        .client
        .list_commits_in(world.workspace, Some(child.id), 10)
        .await
        .unwrap();
    let all = world
        .client
        .subscribe_changes_in(world.workspace, Some(child.id), DiffSource::AllChanges)
        .await
        .unwrap();
    let uncommitted = world
        .client
        .subscribe_changes_in(world.workspace, Some(child.id), DiffSource::Uncommitted)
        .await
        .unwrap();
    let diff = world
        .client
        .read_file_diff_in(
            world.workspace,
            Some(child.id),
            DiffSource::AllChanges,
            path("committed.txt"),
            Vec::new(),
        )
        .await
        .unwrap();

    assert_eq!(commits.len(), 1, "{commits:?}");
    assert_eq!(commits[0].subject, "committed.txt");
    let named = |files: &ensemblr_protocol::ChangeList| {
        let mut names: Vec<String> = files
            .files
            .iter()
            .map(|file| file.path.as_str().to_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(named(all.start()), ["committed.txt", "loose.txt"]);
    assert_eq!(named(uncommitted.start()), ["loose.txt"]);
    assert!(all.start().viewed.is_empty(), "a child has no Viewed marks");
    assert_eq!(all.start().totals.ahead, 1);
    assert_eq!(diff.path.as_str(), "committed.txt");
    // The root's own list shows none of it.
    let root_list = world
        .client
        .subscribe_changes(world.workspace, DiffSource::Uncommitted)
        .await
        .unwrap();
    assert!(
        root_list.start().files.is_empty(),
        "{:?}",
        root_list.start()
    );
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_childs_files_are_listed_read_and_checked_in_its_own_folder() {
    let world = world(Fixture::new(), false).await;
    let (child, folder) = world.cut("feature").await;
    fs::write(folder.join("child-only.md"), "from the child\n").unwrap();
    fs::write(folder.join(".gitignore"), "ignored-in-child.txt\n").unwrap();
    let names = |listing: &ensemblr_protocol::DirListing| -> Vec<String> {
        listing
            .entries
            .iter()
            .map(|entry| entry.path.as_str().to_owned())
            .collect()
    };

    let in_child = world
        .client
        .list_directory_in(world.workspace, Some(child.id), None, 0, 500)
        .await
        .unwrap();
    let in_root = world
        .client
        .list_directory(world.workspace, None, 0, 500)
        .await
        .unwrap();
    let read = world
        .client
        .read_text_in(
            world.workspace,
            Some(child.id),
            TextRef::File {
                file: FileRef::Workspace {
                    path: path("child-only.md"),
                },
            },
        )
        .await
        .unwrap();
    let in_root_ignored = world
        .client
        .ignored_paths_in(world.workspace, None, vec![path("ignored-in-child.txt")])
        .await
        .unwrap();

    assert!(names(&in_child).contains(&"child-only.md".to_owned()));
    assert!(!names(&in_root).contains(&"child-only.md".to_owned()));
    assert_eq!(read.text.as_deref(), Some("from the child\n"));
    assert_eq!(in_root_ignored, []);
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_childs_ignored_files_are_judged_by_its_own_rules_and_index() {
    let fixture = Fixture::new();
    let checkout = fixture.root.clone();
    let world = world(fixture, false).await;
    let root = workspace_root_folder(&checkout);
    let (child, folder) = world.cut("feature").await;
    fs::write(root.join(".gitignore"), "kept.log\n").unwrap();
    fs::write(folder.join(".gitignore"), "generated/\n*.log\n").unwrap();
    fs::write(folder.join("kept.log"), "tracked here alone\n").unwrap();
    git_out(&folder, &["add", "--force", "kept.log"]);
    let asked = [path("generated/a.rs"), path("kept.log"), path("README.md")];
    let ignored = async |worktree| {
        world
            .client
            .ignored_paths_in(world.workspace, worktree, asked.to_vec())
            .await
            .unwrap()
    };

    assert_eq!(ignored(Some(child.id)).await, [path("generated/a.rs")]);
    assert_eq!(ignored(None).await, [path("kept.log")]);
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_childs_picture_is_the_childs_bytes_and_its_sessions_answers_show_it() {
    let world = world(Fixture::new(), true).await;
    let (child, folder) = world.cut("feature").await;
    let context = fs::read_link(folder.join(".context")).unwrap();
    let root = context.parent().unwrap();
    fs::write(root.join("shot.png"), PNG_HEAD).unwrap();
    let in_child = [PNG_HEAD, b"child"].concat();
    fs::write(folder.join("shot.png"), &in_child).unwrap();
    fs::write(folder.join(".context/kept.png"), PNG_HEAD).unwrap();
    let session = world
        .client
        .open_session(NewSession {
            id: None,
            workspace: world.workspace,
            model: Some("fake/hello".to_owned()),
            thinking: None,
            prompt: None,
            prompt_id: None,
            modes: None,
            linked: Vec::new(),
            worktree: Some(child.id),
        })
        .await
        .unwrap();

    let (_, bytes) = world
        .client
        .read_blob_all(picture(world.workspace, Some(child.id)))
        .await
        .unwrap();
    let (_, root_bytes) = world
        .client
        .read_blob_all(picture(world.workspace, None))
        .await
        .unwrap();
    let cited = |reference: &str| {
        world
            .client
            .resolve_media(session.id, reference.to_owned(), false)
    };
    let shown = cited("shot.png").await.unwrap();
    let kept = cited(".context/kept.png").await.unwrap();

    assert_eq!(bytes, in_child);
    assert_eq!(root_bytes, PNG_HEAD);
    let Media::File { path } = shown else {
        panic!("the child's picture didn't show: {shown:?}");
    };
    assert_eq!(fs::read(path).unwrap(), in_child);
    assert!(
        matches!(kept, Media::File { .. }),
        "a picture under the shared .context didn't show: {kept:?}"
    );
    world.daemon.shutdown().await;
}

/// The first bytes of a PNG, which the daemon sends as they are.
const PNG_HEAD: &[u8] = b"\x89PNG\r\n\x1a\n";

/// `shot.png` of `workspace`, in `worktree`, as a blob.
fn picture(workspace: WorkspaceId, worktree: Option<WorktreeId>) -> BlobPlace {
    BlobPlace::WorkspaceFile {
        workspace,
        worktree,
        file: FileRef::Workspace {
            path: path("shot.png"),
        },
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_childs_shared_context_is_inside_it_and_no_other_link_out_is() {
    let world = world(Fixture::new(), false).await;
    let (child, folder) = world.cut("feature").await;
    let away = tempfile::tempdir().unwrap();
    fs::write(away.path().join("note.txt"), "elsewhere\n").unwrap();
    std::os::unix::fs::symlink(away.path(), folder.join("away")).unwrap();
    fs::write(folder.join(".context/note.txt"), "shared\n").unwrap();
    let read = |file: &str| {
        world.client.read_text_in(
            world.workspace,
            Some(child.id),
            TextRef::File {
                file: FileRef::Workspace { path: path(file) },
            },
        )
    };
    let list = |dir: &str| {
        world
            .client
            .list_directory_in(world.workspace, Some(child.id), Some(path(dir)), 0, 500)
    };

    let shared = read(".context/note.txt").await.unwrap();
    let elsewhere = read("away/note.txt").await.unwrap();
    let listed = list(".context").await.unwrap();
    let refused = list("away").await;
    let top = world
        .client
        .list_directory_in(world.workspace, Some(child.id), None, 0, 500)
        .await
        .unwrap();

    assert!(!shared.outside, "the .context link read as leading outside");
    assert!(elsewhere.outside);
    assert!(
        listed
            .entries
            .iter()
            .any(|entry| entry.path.as_str() == ".context/note.txt")
    );
    assert!(refused.is_err(), "{refused:?}");
    let kind = |name: &str| {
        top.entries
            .iter()
            .find(|entry| entry.path.as_str() == name)
            .map(|entry| entry.kind)
    };
    assert_eq!(kind(".context"), Some(DirEntryKind::Directory));
    assert_eq!(kind("away"), Some(DirEntryKind::Symlink));
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_child_that_is_gone_refuses_every_files_request_the_same_way() {
    let world = world(Fixture::new(), false).await;
    let (child, _) = world.cut("feature").await;
    world
        .client
        .discard_worktree(world.workspace, child.id)
        .await
        .unwrap();

    let listed = world
        .client
        .list_directory_in(world.workspace, Some(child.id), None, 0, 500)
        .await;
    let read = world
        .client
        .read_text_in(
            world.workspace,
            Some(child.id),
            TextRef::File {
                file: FileRef::Workspace {
                    path: path("README.md"),
                },
            },
        )
        .await;
    let followed = world
        .client
        .subscribe_files_in(world.workspace, Some(child.id))
        .await;
    let pictured = world
        .client
        .stat_blob(picture(world.workspace, Some(child.id)))
        .await;

    assert!(matches!(
        pictured,
        Err(ClientError::Daemon(Failure::WorktreeNotFound))
    ));
    assert!(matches!(
        listed,
        Err(ClientError::Daemon(Failure::WorktreeNotFound))
    ));
    assert!(matches!(
        read,
        Err(ClientError::Daemon(Failure::WorktreeNotFound))
    ));
    assert!(matches!(
        followed,
        Err(ClientError::Daemon(Failure::WorktreeNotFound))
    ));
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_childs_files_feed_hears_of_a_turn_that_ends_in_it_and_the_roots_does_not() {
    let world = world(Fixture::new(), true).await;
    let (child, folder) = world.cut("feature").await;
    let mut in_child = world
        .client
        .subscribe_files_in(world.workspace, Some(child.id))
        .await
        .unwrap();
    let mut in_root = world
        .client
        .subscribe_files_in(world.workspace, None)
        .await
        .unwrap();
    fs::write(folder.join("made-in-child.txt"), "new\n").unwrap();

    world.say_hi_in(child.id).await;

    let heard = tokio::time::timeout(PATIENCE, in_child.next())
        .await
        .expect("the child's files feed heard nothing")
        .unwrap();
    assert!(matches!(
        heard,
        FeedEvent::Changed(()) | FeedEvent::Resubscribed(())
    ));
    let root = tokio::time::timeout(std::time::Duration::from_millis(500), in_root.next()).await;
    assert!(root.is_err(), "the root's files feed moved too: {root:?}");
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shell_started_in_a_child_runs_there_and_is_gone_after_merge_back() {
    let (fixture, _) = terminals::fixture("");
    let world = world(fixture, false).await;
    let (child, folder) = world.cut("feature").await;
    commit(&folder, "child.txt", "from the child\n");

    let shell = world
        .client
        .start_terminal_in(
            world.workspace,
            Some(child.id),
            ensemblr_protocol::StartTerminal::Shell,
        )
        .await
        .unwrap();
    let listed = world.client.list_terminals(world.workspace).await.unwrap();
    let in_child: Vec<_> = listed
        .iter()
        .filter(|info| info.worktree == Some(child.id))
        .map(|info| &info.kind)
        .collect();
    assert_eq!(shell.worktree, Some(child.id));
    assert!(
        in_child.contains(&&TerminalKind::Setup),
        "the child's setup runs in a terminal of its own: {listed:?}"
    );
    assert!(
        in_child
            .iter()
            .any(|kind| matches!(kind, TerminalKind::Shell { .. }))
    );

    world
        .client
        .merge_worktree(world.workspace, child.id)
        .await
        .unwrap();

    let after = world.client.list_terminals(world.workspace).await.unwrap();
    assert!(
        after.iter().all(|info| info.worktree.is_none()),
        "no terminal of the merged child is left: {after:?}"
    );
    assert!(
        after.iter().all(|info| info.id != shell.id),
        "the shell is gone: {after:?}"
    );
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_commit_made_in_a_child_shows_in_its_row_after_a_turn_ends() {
    let world = world(Fixture::new(), true).await;
    let (child, folder) = world.cut("feature").await;
    assert_eq!(world.child(&child).await.unwrap().ahead, Some(0));
    commit(&folder, "child.txt", "from the child\n");

    world.say_hi_in(child.id).await;

    let row = support::sessions::eventually(async || {
        let row = world.child(&child).await?;
        (row.ahead == Some(1)).then_some(row)
    })
    .await;
    assert_eq!(row.ahead, Some(1));
    assert_eq!(row.dirty, Some(0));
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_diff_tool_reads_a_child_by_its_id_and_the_merge_tool_names_it() {
    let world = SessionWorld::new(control::control_fake(), None).await;
    let found = control::endpoint(&world).await;
    let cut = world
        .client
        .cut_worktree(world.workspace, "feature".to_owned())
        .await
        .unwrap();
    let folder = cut.summary.path.clone().unwrap();
    let id = cut.summary.id.to_string();
    commit(&folder, "committed.txt", "from the child\n");
    fs::write(folder.join("loose.txt"), "not committed\n").unwrap();

    let stat = control::ok(
        &found,
        "getWorkspaceDiff",
        &json!({"worktreeId": id, "stat": true}),
    )
    .await;
    let patch = control::ok(
        &found,
        "getWorkspaceDiff",
        &json!({"worktreeId": id, "filePath": "committed.txt"}),
    )
    .await;
    let listed = control::ok(&found, "listWorktrees", &json!({})).await;

    let mut names: Vec<&str> = stat["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|file| file["filePath"].as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["committed.txt", "loose.txt"], "{stat}");
    assert!(
        patch["diff"].as_str().unwrap().contains("+from the child"),
        "{patch}"
    );
    assert_eq!(listed["worktrees"][0]["path"], folder.to_str().unwrap());

    fs::remove_file(folder.join("loose.txt")).unwrap();
    let merged = control::ok(&found, "mergeWorktree", &json!({"worktreeId": id})).await;
    assert_eq!(merged["name"], "feature", "{merged}");
    assert!(merged["rootBranch"].as_str().is_some(), "{merged}");
    assert_eq!(merged["filesChanged"], 1);
    world.shutdown().await;
}

/// The folder of the Workspace's root worktree: the one worktree of the
/// checkout at `checkout` that is not the checkout itself.
fn workspace_root_folder(checkout: &Path) -> PathBuf {
    let own = fs::canonicalize(checkout).unwrap();
    git_out(checkout, &["worktree", "list", "--porcelain"])
        .lines()
        .filter_map(|line| line.strip_prefix("worktree "))
        .map(PathBuf::from)
        .find(|folder| fs::canonicalize(folder).is_ok_and(|real| real != own))
        .expect("the Workspace has a root worktree")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cut_copies_ignored_files_but_never_writes_into_the_roots_context() {
    let fixture = Fixture::new();
    let root = fixture.root.clone();
    fs::write(root.join(".git/info/exclude"), ".context/\n").unwrap();
    fs::create_dir_all(root.join(".context")).unwrap();
    fs::write(root.join(".context/note.txt"), "the checkout's\n").unwrap();
    fs::write(
        root.join(".worktreeinclude"),
        "secret.txt\n.context/note.txt\n",
    )
    .unwrap();
    let world = world(fixture, false).await;
    let workspace_context = workspace_root_folder(&root).join(".context");
    fs::create_dir_all(&workspace_context).unwrap();
    fs::remove_file(workspace_context.join("note.txt")).ok();

    let (_, folder) = world.cut("feature").await;

    assert_eq!(
        fs::read_to_string(folder.join("secret.txt")).unwrap(),
        "secret\n"
    );
    assert!(
        !workspace_context.join("note.txt").exists(),
        "the cut wrote the checkout's note into the root's .context"
    );
    world.daemon.shutdown().await;
}
