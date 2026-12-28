//! Child worktrees (phase 21, ADR 0205), against real git in a temporary
//! origin and root clone: cutting one, merging it back, refusing a merge
//! that would change anything it shouldn't, discarding, archiving a
//! Workspace that holds one, refusing a Move, and finishing at start what a
//! crash left half done.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::support;
use crate::support::PATIENCE;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::support::{
    Fixture, add_project, archive, create, git, git_out, new_workspace, setup_done,
};
use ensemblr_core::worktree::{MergeRefusal, WorktreeState};
use ensemblr_core::{WorkspaceId, WorktreeId};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{
    Failure, MoveFailure, MoveRequest, Request, Response, SourceRequest, WorkspaceSummary,
    WorktreeSummary,
};

/// A Workspace and a daemon on it.
struct World {
    fixture: Fixture,
    daemon: InProcess,
    workspace: WorkspaceSummary,
    root: PathBuf,
}

/// A [`World`] on a new fixture.
async fn world() -> World {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    world_on(fixture, daemon).await
}

/// Adds the Project of `fixture` to `daemon` and creates a Workspace, its setup
/// over.
async fn world_on(fixture: Fixture, daemon: InProcess) -> World {
    let project = add_project(&daemon, &fixture.root).await;
    let (workspace, _) = create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    setup_done(&daemon, workspace.id).await;
    let root = fixture.worktree(&workspace);
    World {
        fixture,
        daemon,
        workspace,
        root,
    }
}

impl World {
    async fn cut(&self, name: &str) -> (WorktreeSummary, PathBuf) {
        let Response::WorktreeCut { summary, .. } = self
            .daemon
            .request(Request::CutWorktree {
                workspace: self.workspace.id,
                name: name.to_owned(),
            })
            .await
            .unwrap()
        else {
            panic!("CutWorktree answered something else");
        };
        let slug = summary.branch.as_str().rsplit("--").next().unwrap();
        let folder = self
            .fixture
            .places
            .worktrees()
            .join("demo")
            .join(self.root.file_name().unwrap())
            .join(slug);
        (summary, folder)
    }

    async fn merge(&self, worktree: WorktreeId) -> Result<Response, Failure> {
        self.daemon
            .request(Request::MergeWorktree {
                workspace: self.workspace.id,
                worktree,
            })
            .await
    }

    async fn discard(&self, worktree: WorktreeId) -> Result<Response, Failure> {
        self.daemon
            .request(Request::DiscardWorktree {
                workspace: self.workspace.id,
                worktree,
            })
            .await
    }

    /// Closes the daemon and opens another on the same places.
    fn reopen(self) -> Self {
        self.daemon.close();
        let daemon = self.fixture.open();
        Self { daemon, ..self }
    }

    /// Waits until a restarted daemon removed `folder` and knows the child
    /// `worktree`.
    async fn until_recovered(&self, folder: &std::path::Path, worktree: WorktreeId) {
        let deadline = Instant::now() + PATIENCE;
        while folder.exists() || self.state_of(worktree).await.is_none() {
            assert!(Instant::now() < deadline, "the child is still there");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// Replaces the root's `.context` with a link to a folder outside it.
    /// Returns that folder.
    fn link_context_outside(&self) -> PathBuf {
        let outside = self.fixture.root.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let context = self.root.join(".context");
        let _gone = fs::remove_dir_all(&context);
        std::os::unix::fs::symlink(&outside, &context).unwrap();
        outside
    }

    /// The state of the child `worktree`, if the Workspace has it.
    async fn state_of(&self, worktree: WorktreeId) -> Option<WorktreeState> {
        child_state(&self.daemon, self.workspace.id, worktree).await
    }
}

async fn child_state(
    daemon: &InProcess,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) -> Option<WorktreeState> {
    support::summary(daemon, workspace)
        .await?
        .children
        .into_iter()
        .find(|child| child.id == worktree)
        .map(|child| child.state)
}

/// Writes `text` to `file` in the checkout at `folder` and commits it.
pub(crate) fn commit(folder: &std::path::Path, file: &str, text: &str) {
    fs::write(folder.join(file), text).unwrap();
    git(folder, &["add", "."]);
    git(folder, &["commit", "--quiet", "--message", file]);
}

/// The ref a discarded child `worktree` is kept under.
fn snapshot(worktree: WorktreeId) -> String {
    format!("refs/ensemblr/worktrees/{worktree}")
}

/// The files of the commit `reference` names in the repository at `repo`, one a
/// line.
fn snapshot_files(repo: &std::path::Path, reference: &str) -> String {
    git_out(repo, &["ls-tree", "-r", "--name-only", reference])
}

/// Makes the child's `.context` a real folder holding `report.md`, as a
/// child cut before ADR 0249 has it.
fn old_style_context(folder: &std::path::Path) {
    let context = folder.join(".context");
    let _link = fs::remove_file(&context);
    fs::create_dir_all(&context).unwrap();
    fs::write(context.join("report.md"), "findings\n").unwrap();
}

fn refusal(result: Result<Response, Failure>) -> MergeRefusal {
    match result {
        Err(Failure::MergeRefused { refusal }) => refusal,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn head(folder: &std::path::Path) -> String {
    git_out(folder, &["rev-parse", "HEAD"])
}

fn branch_exists(root: &std::path::Path, branch: &str) -> bool {
    support::git_ok(
        root,
        &["rev-parse", "--verify", &format!("refs/heads/{branch}")],
    )
}

#[tokio::test]
async fn a_cut_child_has_its_own_folder_and_branch_at_the_roots_head() {
    let world = world().await;
    fs::write(world.root.join("dirty.txt"), "not committed\n").unwrap();

    let (summary, folder) = world.cut("Try it").await;

    assert!(folder.join(".git").exists());
    assert_eq!(
        summary.branch.as_str(),
        format!("{}--try-it", world.workspace.branch)
    );
    assert_eq!(head(&folder), head(&world.root));
    assert!(!folder.join("dirty.txt").exists(), "the child starts clean");
    assert_eq!(summary.state, WorktreeState::Live);
    let listed = support::summary(&world.daemon, world.workspace.id)
        .await
        .unwrap();
    assert_eq!(listed.children.len(), 1);
}

#[tokio::test]
async fn merging_back_makes_a_merge_commit_and_removes_the_child() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    commit(&folder, "child.txt", "from the child\n");
    let exclude = git_out(&world.root, &["rev-parse", "--git-path", "info/exclude"]);
    let exclude = world.root.join(exclude);
    let kept = fs::read_to_string(&exclude).unwrap();
    fs::write(&exclude, format!("{kept}\n*.env\n")).unwrap();
    fs::write(folder.join("local.env"), "only in the child").unwrap();
    let child_tip = head(&folder);
    let root_before = head(&world.root);

    let merged = world.merge(summary.id).await.unwrap();

    let Response::WorktreeMerged {
        commit,
        files_changed,
        files,
    } = merged
    else {
        panic!("MergeWorktree answered something else");
    };
    assert_eq!(files_changed, 1);
    assert_eq!(files, ["child.txt"]);
    assert_eq!(head(&world.root), commit.as_str());
    assert_eq!(git_out(&world.root, &["rev-parse", "HEAD^1"]), root_before);
    assert_eq!(git_out(&world.root, &["rev-parse", "HEAD^2"]), child_tip);
    assert_eq!(
        fs::read_to_string(world.root.join("child.txt")).unwrap(),
        "from the child\n"
    );
    assert!(!folder.exists(), "the ignored file went with the folder");
    assert!(
        !world.root.join("local.env").exists(),
        "and no merge brought it"
    );
    assert!(!branch_exists(&world.root, summary.branch.as_str()));
    assert!(matches!(
        world.state_of(summary.id).await,
        Some(WorktreeState::Merged { .. })
    ));
}

#[tokio::test]
async fn a_second_child_that_conflicts_is_refused_and_nothing_changes() {
    let world = world().await;
    let (first, first_folder) = world.cut("first").await;
    let (second, second_folder) = world.cut("second").await;
    commit(&first_folder, "README.md", "first\n");
    commit(&second_folder, "README.md", "second\n");
    world.merge(first.id).await.unwrap();
    let (root_head, child_head) = (head(&world.root), head(&second_folder));
    let readme = fs::read_to_string(world.root.join("README.md")).unwrap();

    let refused = refusal(world.merge(second.id).await);

    assert_eq!(
        refused,
        MergeRefusal::Conflicts {
            files: vec!["README.md".to_owned()]
        }
    );
    assert_eq!(head(&world.root), root_head);
    assert_eq!(head(&second_folder), child_head);
    assert_eq!(
        fs::read_to_string(world.root.join("README.md")).unwrap(),
        readme
    );
    assert!(second_folder.exists());
    assert_eq!(world.state_of(second.id).await, Some(WorktreeState::Live));
}

#[tokio::test]
async fn a_root_file_the_merge_touches_refuses_it_and_nothing_changes() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    commit(&folder, "README.md", "child\n");
    fs::write(world.root.join("README.md"), "root, uncommitted\n").unwrap();
    let (root_head, child_head) = (head(&world.root), head(&folder));

    let refused = refusal(world.merge(summary.id).await);

    assert_eq!(
        refused,
        MergeRefusal::RootDirty {
            files: vec!["README.md".to_owned()]
        }
    );
    assert_eq!(head(&world.root), root_head);
    assert_eq!(head(&folder), child_head);
    assert_eq!(
        fs::read_to_string(world.root.join("README.md")).unwrap(),
        "root, uncommitted\n"
    );
}

#[tokio::test]
async fn a_child_with_uncommitted_files_or_nothing_new_is_refused() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;

    assert_eq!(
        refusal(world.merge(summary.id).await),
        MergeRefusal::NothingToMerge
    );

    commit(&folder, "child.txt", "committed\n");
    fs::write(folder.join("loose.txt"), "not committed\n").unwrap();

    assert_eq!(
        refusal(world.merge(summary.id).await),
        MergeRefusal::ChildDirty {
            files: vec!["loose.txt".to_owned()]
        }
    );
    assert!(folder.exists());
}

#[tokio::test]
async fn discarding_keeps_the_work_under_a_ref_and_removes_the_child() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    commit(&folder, "child.txt", "committed\n");
    fs::write(folder.join("loose.txt"), "not committed\n").unwrap();

    let Response::WorktreeDiscarded { snapshot_ref } = world.discard(summary.id).await.unwrap()
    else {
        panic!("DiscardWorktree answered something else");
    };

    assert_eq!(
        snapshot_ref,
        format!("refs/ensemblr/worktrees/{}", summary.id)
    );
    let files = snapshot_files(&world.root, &snapshot_ref);
    assert!(files.lines().any(|file| file == "loose.txt"), "{files}");
    assert!(files.lines().any(|file| file == "child.txt"), "{files}");
    assert!(!folder.exists());
    assert!(!branch_exists(&world.root, summary.branch.as_str()));
    assert_eq!(
        world.state_of(summary.id).await,
        Some(WorktreeState::Discarded)
    );
}

#[tokio::test]
async fn discarding_a_child_that_holds_only_an_ignored_file_leaves_it_out_of_the_snapshot() {
    let world = world().await;
    fs::write(world.fixture.root.join(".git/info/exclude"), "*.db\n").unwrap();
    let (summary, folder) = world.cut("feature").await;
    fs::write(folder.join("local.db"), "rows\n").unwrap();

    let Response::WorktreeDiscarded { snapshot_ref } = world.discard(summary.id).await.unwrap()
    else {
        panic!("DiscardWorktree answered something else");
    };

    let files = snapshot_files(&world.root, &snapshot_ref);
    assert!(!files.lines().any(|file| file == "local.db"), "{files}");
    assert!(!folder.exists());
}

#[tokio::test]
async fn archiving_a_workspace_discards_its_live_children_first() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    fs::write(folder.join("loose.txt"), "not committed\n").unwrap();

    archive(&world.daemon, world.workspace.id).await.unwrap();

    assert!(!folder.exists());
    assert!(support::git_ok(
        &world.fixture.root,
        &[
            "rev-parse",
            "--verify",
            &format!("refs/ensemblr/worktrees/{}", summary.id)
        ]
    ));
    assert_eq!(
        child_state(&world.daemon, world.workspace.id, summary.id).await,
        Some(WorktreeState::Discarded)
    );
}

#[tokio::test]
async fn a_workspace_with_a_live_child_cannot_move() {
    let world = world().await;
    world.cut("feature").await;

    let answer = world
        .daemon
        .request(Request::Move(MoveRequest::Check {
            workspace: world.workspace.id,
        }))
        .await;

    assert!(
        matches!(&answer, Err(Failure::Move(MoveFailure::HasChildWorktrees))),
        "{answer:?}"
    );
}

/// The merge happens and the record doesn't, as after a crash between them.
#[tokio::test]
async fn a_merge_done_before_a_crash_is_recorded_and_cleaned_at_start() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    commit(&folder, "child.txt", "from the child\n");
    git(
        &world.root,
        &["merge", "--quiet", "--no-edit", summary.branch.as_str()],
    );
    let world = world.reopen();

    let deadline = Instant::now() + PATIENCE;
    loop {
        let state = world.state_of(summary.id).await;
        let cleaned =
            !folder.exists() && !branch_exists(&world.fixture.root, summary.branch.as_str());
        if matches!(state, Some(WorktreeState::Merged { .. })) && cleaned {
            break;
        }
        assert!(Instant::now() < deadline, "still {state:?}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn a_new_child_is_not_taken_for_a_merged_one_at_start() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    let world = world.reopen();

    tokio::time::sleep(Duration::from_millis(500)).await;

    assert!(folder.exists());
    assert_eq!(world.state_of(summary.id).await, Some(WorktreeState::Live));
}

/// The merge is asked again while the first message's naming holds the
/// Workspace.
#[tokio::test]
async fn merging_back_closes_the_childs_sessions() {
    let fixture = Fixture::new();
    let config = ensemblr_daemon::Config {
        fake: Some(support::sessions::fake(1000.0)),
        ..fixture.config()
    };
    let daemon = InProcess::open(config).unwrap();
    let world = world_on(fixture, daemon).await;
    let (summary, folder) = world.cut("feature").await;
    commit(&folder, "child.txt", "from the child\n");
    let new = ensemblr_protocol::NewSession {
        id: None,
        workspace: world.workspace.id,
        model: Some("fake/hello".to_owned()),
        thinking: None,
        prompt: Some(ensemblr_core::message::Message::text("hi")),
        prompt_id: None,
        modes: None,
        linked: Vec::new(),
        worktree: Some(summary.id),
    };
    let Response::SessionStarted { summary: session } = world
        .daemon
        .request(Request::StartSession(new))
        .await
        .unwrap()
    else {
        panic!("StartSession answered something else");
    };
    assert_eq!(session.worktree, Some(summary.id));

    let deadline = Instant::now() + PATIENCE;
    loop {
        match world.merge(summary.id).await {
            Ok(_) => break,
            Err(
                Failure::MergeRefused {
                    refusal: MergeRefusal::ChildBusy { .. },
                }
                | Failure::WorkspaceBusy { .. },
            ) if Instant::now() < deadline => {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            other => panic!("the merge answered {other:?}"),
        }
    }

    let sent = world
        .daemon
        .request(Request::SendMessage {
            session: session.id,
            message: ensemblr_core::message::Message::text("again"),
            how: ensemblr_core::followup::SendHow::default(),
            prompt_id: None,
        })
        .await;
    assert!(
        matches!(sent, Err(Failure::SessionClosed { .. })),
        "{sent:?}"
    );
}

#[tokio::test]
async fn a_cut_whose_git_worktree_add_fails_answers_and_frees_the_project_lock() {
    let world = world().await;
    let blocked = format!("{}--blocked", world.workspace.branch);
    let in_the_way = world.fixture.root.join(".git/refs/heads").join(&blocked);
    fs::create_dir_all(&in_the_way).unwrap();
    fs::write(in_the_way.join("x"), "x\n").unwrap();

    let answer = tokio::time::timeout(
        PATIENCE,
        world.daemon.request(Request::CutWorktree {
            workspace: world.workspace.id,
            name: "blocked".to_owned(),
        }),
    )
    .await
    .expect("the cut must not hang");

    assert!(answer.is_err(), "{answer:?}");
    fs::remove_dir_all(&in_the_way).unwrap();
    let (summary, folder) = tokio::time::timeout(PATIENCE, world.cut("fine"))
        .await
        .expect("the Project's git lock is free");
    assert!(folder.join(".git").exists());
    assert_eq!(summary.state, WorktreeState::Live);
}

#[tokio::test]
async fn merging_back_moves_the_childs_context_under_the_roots() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    commit(&folder, "child.txt", "committed\n");
    old_style_context(&folder);

    world.merge(summary.id).await.unwrap();

    assert!(!folder.exists());
    assert_eq!(
        fs::read_to_string(world.root.join(".context/worktrees/feature/report.md")).unwrap(),
        "findings\n"
    );
}

#[tokio::test]
async fn a_dirty_child_recorded_merged_at_start_keeps_its_files_in_the_ref() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    commit(&folder, "child.txt", "from the child\n");
    git(
        &world.root,
        &["merge", "--quiet", "--no-edit", summary.branch.as_str()],
    );
    fs::write(folder.join("late.txt"), "written after\n").unwrap();
    let world = world.reopen();

    world.until_recovered(&folder, summary.id).await;
    let files = snapshot_files(&world.fixture.root, &snapshot(summary.id));
    assert!(files.lines().any(|file| file == "late.txt"), "{files}");
}

#[tokio::test]
async fn discarding_a_child_whose_branch_is_ahead_of_its_checkout_keeps_the_branch() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    commit(&folder, "child.txt", "committed\n");
    git(&folder, &["checkout", "--quiet", "--detach", "HEAD~1"]);

    world.discard(summary.id).await.unwrap();

    assert!(!folder.exists());
    assert!(branch_exists(&world.root, summary.branch.as_str()));
}

#[tokio::test]
async fn discarding_a_child_whose_branch_git_cannot_read_keeps_the_branch() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    git(&folder, &["checkout", "--quiet", "--detach", "HEAD"]);
    let common = git_out(
        &world.root,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    );
    let branch = std::path::Path::new(&common)
        .join("refs/heads")
        .join(summary.branch.as_str());
    fs::write(&branch, "0123456789012345678901234567890123456789\n").unwrap();

    world.discard(summary.id).await.unwrap();

    assert!(!folder.exists());
    assert!(branch.is_file());
}

#[tokio::test]
async fn an_ignored_root_file_the_merge_would_overwrite_refuses_it_and_stays() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    let ignores = fs::read_to_string(world.root.join(".gitignore")).unwrap_or_default();
    fs::write(
        world.root.join(".gitignore"),
        format!("{ignores}local.cfg\n"),
    )
    .unwrap();
    git(&world.root, &["add", ".gitignore"]);
    git(&world.root, &["commit", "--quiet", "--message", "ignore"]);
    git(
        &folder,
        &["merge", "--quiet", "--no-edit", &head(&world.root)],
    );
    fs::write(world.root.join("local.cfg"), "mine\n").unwrap();
    fs::write(folder.join("local.cfg"), "tracked\n").unwrap();
    git(&folder, &["add", "--force", "local.cfg"]);
    git(&folder, &["commit", "--quiet", "--message", "track it"]);

    let refused = refusal(world.merge(summary.id).await);

    assert_eq!(
        refused,
        MergeRefusal::RootDirty {
            files: vec!["local.cfg".to_owned()]
        }
    );
    assert_eq!(
        fs::read_to_string(world.root.join("local.cfg")).unwrap(),
        "mine\n"
    );
}

#[tokio::test]
async fn a_detached_root_refuses_the_merge_and_the_child_stays() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    commit(&folder, "child.txt", "committed\n");
    git(&world.root, &["checkout", "--quiet", "--detach"]);

    let refused = refusal(world.merge(summary.id).await);

    assert_eq!(refused, MergeRefusal::RootDetached);
    assert!(folder.exists());
    assert!(branch_exists(&world.root, summary.branch.as_str()));
}

/// The branch is brought back, as when a teardown stops after the folder.
#[tokio::test]
async fn a_merged_childs_branch_that_outlived_its_folder_is_deleted_at_start() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    commit(&folder, "child.txt", "from the child\n");
    world.merge(summary.id).await.unwrap();
    git(
        &world.root,
        &["branch", summary.branch.as_str(), &head(&world.root)],
    );
    let world = world.reopen();

    let deadline = Instant::now() + PATIENCE;
    while branch_exists(&world.fixture.root, summary.branch.as_str()) {
        assert!(Instant::now() < deadline, "the branch is still there");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(matches!(
        world.state_of(summary.id).await,
        Some(WorktreeState::Merged { .. })
    ));
}

#[tokio::test]
async fn a_cut_of_an_existing_branch_is_refused_and_leaves_the_branch() {
    let world = world().await;
    let existing = format!("{}--taken", world.workspace.branch);
    git(&world.root, &["branch", &existing]);
    let tip = git_out(&world.root, &["rev-parse", &existing]);

    let answer = world
        .daemon
        .request(Request::CutWorktree {
            workspace: world.workspace.id,
            name: "taken".to_owned(),
        })
        .await;

    assert!(answer.is_err(), "{answer:?}");
    assert_eq!(git_out(&world.root, &["rev-parse", &existing]), tip);
}

#[tokio::test]
async fn a_context_that_cannot_move_keeps_the_child_folder_after_a_merge() {
    use std::os::unix::fs::PermissionsExt as _;

    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    commit(&folder, "child.txt", "committed\n");
    old_style_context(&folder);
    let parent = world.root.join(".context/worktrees");
    fs::create_dir_all(&parent).unwrap();
    fs::set_permissions(&parent, fs::Permissions::from_mode(0o500)).unwrap();

    world.merge(summary.id).await.unwrap();

    fs::set_permissions(&parent, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(folder.join(".context/report.md").exists());
}

#[tokio::test]
async fn a_linked_root_context_is_never_written_through() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    commit(&folder, "child.txt", "committed\n");
    old_style_context(&folder);
    let outside = world.link_context_outside();

    world.merge(summary.id).await.unwrap();

    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
    assert!(!folder.exists());
}

/// The folder is brought back with the branch ahead, as when a teardown stops
/// part way.
#[tokio::test]
async fn a_discarded_childs_branch_that_the_snapshot_lacks_survives_a_restart() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    commit(&folder, "child.txt", "committed\n");
    git(&folder, &["checkout", "--quiet", "--detach", "HEAD~1"]);
    world.discard(summary.id).await.unwrap();
    git(
        &world.root,
        &[
            "worktree",
            "add",
            "--quiet",
            folder.to_str().unwrap(),
            summary.branch.as_str(),
        ],
    );
    let world = world.reopen();

    tokio::time::sleep(Duration::from_secs(2)).await;

    assert!(branch_exists(&world.fixture.root, summary.branch.as_str()));
    world.daemon.close();
}

#[tokio::test]
async fn commits_on_a_detached_head_are_pinned_when_the_child_is_recovered_as_merged() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    commit(&folder, "child.txt", "on the branch\n");
    git(&folder, &["checkout", "--quiet", "--detach"]);
    commit(&folder, "detached.txt", "on no branch\n");
    git(
        &world.root,
        &["merge", "--quiet", "--no-edit", summary.branch.as_str()],
    );
    let world = world.reopen();

    world.until_recovered(&folder, summary.id).await;
    let files = snapshot_files(&world.fixture.root, &snapshot(summary.id));
    assert!(files.lines().any(|file| file == "detached.txt"), "{files}");
}

/// The branch is brought back at its tip and the folder as a detached checkout
/// at the fork, as when a teardown stops part way. The branch may go: the
/// discard's own snapshot holds its tip.
#[tokio::test]
async fn a_discarded_childs_leftover_checkout_at_its_fork_keeps_the_branch_at_start() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    let fork = head(&folder);
    commit(&folder, "child.txt", "committed\n");
    let tip = head(&folder);
    fs::write(folder.join("notes.txt"), "kept in the snapshot\n").unwrap();
    world.discard(summary.id).await.unwrap();
    git(&world.root, &["branch", summary.branch.as_str(), &tip]);
    git(
        &world.root,
        &[
            "worktree",
            "add",
            "--quiet",
            "--detach",
            folder.to_str().unwrap(),
            &fork,
        ],
    );
    let world = world.reopen();

    tokio::time::sleep(Duration::from_secs(2)).await;

    assert!(support::git_ok(
        &world.fixture.root,
        &[
            "merge-base",
            "--is-ancestor",
            &tip,
            &format!("refs/ensemblr/worktrees/{}", summary.id),
        ],
    ));
    let files = snapshot_files(&world.fixture.root, &snapshot(summary.id));
    assert!(files.lines().any(|file| file == "notes.txt"), "{files}");
    world.daemon.close();
}

#[tokio::test]
async fn a_context_never_lands_on_a_name_something_occupies() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    commit(&folder, "child.txt", "committed\n");
    old_style_context(&folder);
    let parent = world.root.join(".context/worktrees");
    let (first, second) = (
        parent.join("feature"),
        parent.join(format!("feature-{}", summary.id)),
    );
    for (dir, text) in [(&first, "one\n"), (&second, "two\n")] {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("old.txt"), text).unwrap();
    }

    world.merge(summary.id).await.unwrap();

    assert_eq!(fs::read_to_string(first.join("old.txt")).unwrap(), "one\n");
    assert_eq!(fs::read_to_string(second.join("old.txt")).unwrap(), "two\n");
    assert!(!first.join("report.md").exists() && !second.join("report.md").exists());
    let landed = fs::read_dir(&parent)
        .unwrap()
        .filter_map(Result::ok)
        .any(|entry| entry.path().join("report.md").exists());
    assert!(landed, "the report landed under a free name");
    assert!(!folder.exists());
}

#[tokio::test]
async fn a_linked_root_context_gets_the_childs_context_in_the_archive_folder() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    commit(&folder, "child.txt", "committed\n");
    old_style_context(&folder);
    let outside = world.link_context_outside();

    world.merge(summary.id).await.unwrap();

    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
    let name = format!(
        "{}--feature",
        world.root.file_name().unwrap().to_string_lossy()
    );
    let kept = world
        .fixture
        .places
        .archived_contexts()
        .join("demo")
        .join(name)
        .join(".context/report.md");
    assert_eq!(fs::read_to_string(kept).unwrap(), "findings\n");
    assert!(!folder.exists());
}

#[tokio::test]
async fn an_occupied_archive_fallback_name_is_left_alone() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    commit(&folder, "child.txt", "committed\n");
    old_style_context(&folder);
    world.link_context_outside();
    let workspace = world
        .root
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let archive = world.fixture.places.archived_contexts().join("demo");
    let occupied = archive.join(format!("{workspace}--feature"));
    fs::create_dir_all(&occupied).unwrap();
    fs::write(occupied.join("old.txt"), "mine\n").unwrap();

    world.merge(summary.id).await.unwrap();

    assert_eq!(
        fs::read_to_string(occupied.join("old.txt")).unwrap(),
        "mine\n"
    );
    assert!(!occupied.join(".context").exists());
    let landed = archive
        .join(format!("{workspace}--feature-{}", summary.id))
        .join(".context/report.md");
    assert_eq!(fs::read_to_string(landed).unwrap(), "findings\n");
}

#[tokio::test]
async fn a_cut_links_the_childs_context_to_the_roots_and_git_ignores_the_link() {
    let world = world().await;
    let (_, folder) = world.cut("feature").await;

    let link = folder.join(".context");
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert_eq!(
        fs::read_link(&link).unwrap(),
        fs::canonicalize(&world.root).unwrap().join(".context")
    );
    fs::write(link.join("notes.md"), "from the child\n").unwrap();
    assert_eq!(
        fs::read_to_string(world.root.join(".context/notes.md")).unwrap(),
        "from the child\n"
    );
    assert_eq!(git_out(&folder, &["status", "--porcelain"]), "");
}

#[tokio::test]
async fn merging_back_with_a_context_link_keeps_the_roots_context_files() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    commit(&folder, "child.txt", "committed\n");
    fs::write(folder.join(".context/report.md"), "findings\n").unwrap();

    world.merge(summary.id).await.unwrap();

    assert!(!folder.exists());
    assert_eq!(
        fs::read_to_string(world.root.join(".context/report.md")).unwrap(),
        "findings\n"
    );
    assert!(!world.root.join(".context/worktrees/feature").exists());
}

#[tokio::test]
async fn discarding_with_a_context_link_keeps_the_roots_context_files() {
    let world = world().await;
    let (summary, folder) = world.cut("feature").await;
    fs::write(folder.join(".context/report.md"), "findings\n").unwrap();
    fs::write(folder.join("loose.txt"), "unsaved\n").unwrap();

    world.discard(summary.id).await.unwrap();

    assert!(!folder.exists());
    assert_eq!(
        fs::read_to_string(world.root.join(".context/report.md")).unwrap(),
        "findings\n"
    );
}
