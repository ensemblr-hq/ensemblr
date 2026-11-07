//! The phase-16 Workspace move budget through two real daemon processes
//! and one real Sync server on loopback.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ensemblr_client::{
    Client, LeaseView, NewWorkspace, SessionState, SourceRequest, WorkspacesEvent,
};
use ensemblr_core::WorkspaceId;
use ensemblr_core::paths::Places;

use crate::setup::{self, Daemon, Root};
use crate::sync_rounds::Synced;
use crate::{BenchError, Options};

/// The phase-16 budget for releasing and claiming a Workspace with 1,000
/// changed files.
pub const SYNC_MOVE_BUDGET: Duration = Duration::from_secs(10);

/// How long setup or a move may take before the benchmark is broken rather
/// than merely over budget.
const PATIENCE: Duration = Duration::from_secs(60);

/// The remote both local clones present to the daemons.
const REMOTE: &str = "https://github.com/ensemblr-bench/sync-move.git";

/// What the loopback Workspace-move benchmark runs.
#[derive(Debug, Clone)]
pub struct SyncMoveOptions {
    /// The release-mode `ensemblr-daemon` binary.
    pub daemon: PathBuf,
    /// The fake Harness's scripts.
    pub scripts: PathBuf,
    /// How many changed paths to move, including a changed README.
    pub files: usize,
    /// Where the temporary root goes; `/var/tmp` when absent.
    pub root: Option<PathBuf>,
    /// Whether a passing run keeps its temporary root.
    pub keep: bool,
}

/// What one loopback Workspace move measured.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncMoveReport {
    /// How many changed paths were moved, including the README.
    pub files: usize,
    /// From B asking to move through B reporting that it holds the lease.
    pub elapsed: Duration,
    /// The kept temporary root, on request or on a budget miss.
    pub root: Option<PathBuf>,
}

impl SyncMoveReport {
    /// Whether the move met [`SYNC_MOVE_BUDGET`].
    #[must_use]
    pub fn passes(&self) -> bool {
        self.elapsed <= SYNC_MOVE_BUDGET
    }
}

/// Measures a real release and claim over loopback.
///
/// # Errors
///
/// Returns [`BenchError`] when setup, either daemon, the server, the move or
/// its correctness checks fail. A completed move over budget is a report,
/// not an error.
pub async fn run_sync_move(options: SyncMoveOptions) -> Result<SyncMoveReport, BenchError> {
    if !options.daemon.is_absolute() {
        return Err(BenchError::Setup(
            "the daemon's path must be absolute".to_owned(),
        ));
    }
    if !options.scripts.is_absolute() {
        return Err(BenchError::Setup(
            "the scripts' directory must be absolute".to_owned(),
        ));
    }
    if options.files == 0 {
        return Err(BenchError::Setup(
            "the move must include at least one file".to_owned(),
        ));
    }

    let root = Root::create(options.root.as_deref())?;
    let process = Options {
        daemon: options.daemon,
        scripts: options.scripts,
        root: options.root,
        keep: options.keep,
        ..Options::default()
    };
    let elapsed = match measure(&process, &root, options.files).await {
        Ok(elapsed) => elapsed,
        Err(error) => {
            let kept = root.keep();
            return Err(with_root(error, &kept));
        }
    };
    let keep = options.keep || elapsed > SYNC_MOVE_BUDGET;
    let kept = keep.then(|| root.keep());
    Ok(SyncMoveReport {
        files: options.files,
        elapsed,
        root: kept,
    })
}

/// Runs the two daemon processes and always asks both to stop.
async fn measure(options: &Options, root: &Root, files: usize) -> Result<Duration, BenchError> {
    let (a_repo, b_repo) = repos(root.path()).await?;
    let daemon = Daemon::start(options, root.path()).await?;
    let synced = Synced::start(options, root.path(), &daemon.client).await?;
    let result = move_workspace(
        &daemon.client,
        synced
            .puller_client()
            .ok_or_else(|| BenchError::Setup("the second daemon did not start".to_owned()))?,
        root.path(),
        &a_repo,
        &b_repo,
        files,
    )
    .await;
    let daemon_stopped = daemon.stop().await;
    let synced_stopped = synced.stop().await;
    let elapsed = result?;
    daemon_stopped?;
    let sync = synced_stopped?;
    writeln!(std::io::stderr().lock(), "{sync}")
        .map_err(|error| BenchError::Run(format!("reporting the puller's sync: {error}")))?;
    Ok(elapsed)
}

/// Sets the Workspace up outside the timer, moves it, then checks the result.
async fn move_workspace(
    a: &Client,
    b: &Client,
    root: &Path,
    a_repo: &Path,
    b_repo: &Path,
    files: usize,
) -> Result<Duration, BenchError> {
    let project = a
        .add_project(a_repo)
        .await
        .map_err(|error| run_failed("adding A's Project", error))?;
    let workspace = a
        .create_workspace(NewWorkspace {
            id: None,
            project: project.id,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: Some("sync-move".parse().map_err(|error| {
                BenchError::Setup(format!("the benchmark's Workspace name: {error}"))
            })?),
            prompt: None,
        })
        .await
        .map_err(|error| run_failed("creating the Workspace", error))?
        .summary;
    let mut summaries = a
        .subscribe_workspaces()
        .await
        .map_err(|error| run_failed("following A's Sessions", error))?;
    let session = a
        .start_session(workspace.id, "fake/e2e", "prepare the move")
        .await
        .map_err(|error| run_failed("starting A's Session", error))?
        .id;
    wait_until_idle(&mut summaries, session).await?;
    wait_for_lease(a, workspace.id, |lease| *lease == LeaseView::Here).await?;
    wait_for_remote(b, workspace.id).await?;
    b.map_project(project.id, b_repo.to_owned())
        .await
        .map_err(|error| run_failed("mapping B's Project", error))?;

    let a_places = Places::under(root);
    let a_worktree = worktree_under(&a_places, workspace.branch.as_str()).await?;
    dirty(&a_worktree, files)?;

    let started = Instant::now();
    b.move_here(workspace.id, false)
        .await
        .map_err(|error| run_failed("asking B to move the Workspace", error))?;
    drive_move(a, b, workspace.id).await?;
    let elapsed = started.elapsed();

    let b_places = Places::under(&root.join("puller"));
    let b_worktree = worktree_under(&b_places, workspace.branch.as_str()).await?;
    verify(&a_worktree, &b_worktree, files).await?;
    Ok(elapsed)
}

/// A bare origin and two clones which both present the same GitHub remote.
async fn repos(root: &Path) -> Result<(PathBuf, PathBuf), BenchError> {
    let origin = root.join("sync-move-origin.git");
    let a = root.join("sync-move-a");
    let b = root.join("sync-move-b");
    fs::create_dir_all(&origin)
        .map_err(|error| setup::setup_failed("the move's origin", &error))?;
    setup::git(
        &origin,
        &["init", "--quiet", "--bare", "--initial-branch", "main"],
    )
    .await?;
    let origin_text = path_text(&origin)?;
    let a_text = path_text(&a)?;
    setup::git(root, &["clone", "--quiet", origin_text, a_text]).await?;
    setup::git(&a, &["checkout", "--quiet", "-b", "main"]).await?;
    fs::write(a.join("README.md"), "bench\n")
        .map_err(|error| setup::setup_failed("the move's README", &error))?;
    setup::git(&a, &["add", "."]).await?;
    setup::git(&a, &["commit", "--quiet", "--no-gpg-sign", "-m", "first"]).await?;
    setup::git(&a, &["push", "--quiet", "origin", "main"]).await?;
    let b_text = path_text(&b)?;
    setup::git(root, &["clone", "--quiet", origin_text, b_text]).await?;
    for clone in [&a, &b] {
        setup::git(clone, &["remote", "set-url", "origin", REMOTE]).await?;
        let instead = format!("url.{origin_text}.insteadOf");
        setup::git(clone, &["config", instead.as_str(), REMOTE]).await?;
    }
    Ok((a, b))
}

/// Waits until `session` is idle, from the summary feed opened before it.
async fn wait_until_idle(
    summaries: &mut ensemblr_client::WorkspacesSubscription,
    session: ensemblr_core::SessionId,
) -> Result<(), BenchError> {
    tokio::time::timeout(PATIENCE, async {
        loop {
            match summaries
                .next()
                .await
                .map_err(|error| run_failed("following A's Session", error))?
            {
                WorkspacesEvent::SessionsChanged(changed)
                    if changed.iter().any(|summary| {
                        summary.id == session && summary.state == SessionState::Idle
                    }) =>
                {
                    return Ok(());
                }
                WorkspacesEvent::Disconnected => {
                    return Err(BenchError::Run("A's Session feed disconnected".to_owned()));
                }
                _ => {}
            }
        }
    })
    .await
    .map_err(|_| BenchError::Run("A's Session did not become idle in 60 s".to_owned()))?
}

/// Waits until one daemon's view of the lease matches `wanted`.
async fn wait_for_lease(
    client: &Client,
    workspace: WorkspaceId,
    wanted: impl Fn(&LeaseView) -> bool,
) -> Result<(), BenchError> {
    tokio::time::timeout(PATIENCE, async {
        loop {
            let overview = client
                .sync_overview(true)
                .await
                .map_err(|error| run_failed("running a sync round", error))?;
            if overview
                .workspaces
                .iter()
                .any(|view| view.workspace == workspace && wanted(&view.lease))
            {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .map_err(|_| BenchError::Run("the lease did not reach its state in 60 s".to_owned()))?
}

/// Waits until B has pulled the Workspace record from A.
async fn wait_for_remote(client: &Client, workspace: WorkspaceId) -> Result<(), BenchError> {
    tokio::time::timeout(PATIENCE, async {
        loop {
            let overview = client
                .sync_overview(true)
                .await
                .map_err(|error| run_failed("B pulling the Workspace", error))?;
            if overview
                .workspaces
                .iter()
                .any(|view| view.workspace == workspace && view.remote.is_some())
            {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .map_err(|_| BenchError::Run("B did not pull the Workspace in 60 s".to_owned()))?
}

/// Drives both sync engines until B has applied the release and holds it.
async fn drive_move(a: &Client, b: &Client, workspace: WorkspaceId) -> Result<(), BenchError> {
    tokio::time::timeout(PATIENCE, async {
        loop {
            let (a_round, b_round) = tokio::join!(a.sync_overview(true), b.sync_overview(true));
            a_round.map_err(|error| run_failed("A releasing the Workspace", error))?;
            let overview =
                b_round.map_err(|error| run_failed("B claiming the Workspace", error))?;
            if overview
                .workspaces
                .iter()
                .any(|view| view.workspace == workspace && view.lease == LeaseView::Here)
            {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .map_err(|_| BenchError::Run("the loopback move did not finish in 60 s".to_owned()))?
}

/// Leaves `files` changed paths: one tracked edit and the rest untracked.
fn dirty(worktree: &Path, files: usize) -> Result<(), BenchError> {
    fs::write(worktree.join("README.md"), "bench, changed\n")
        .map_err(|error| setup::setup_failed("changing README.md", &error))?;
    for number in 0..files.saturating_sub(1) {
        let directory = worktree.join(format!("files/{}", number % 20));
        fs::create_dir_all(&directory)
            .map_err(|error| setup::setup_failed("making changed-file folders", &error))?;
        fs::write(
            directory.join(format!("{number}.txt")),
            format!("file {number}\n").repeat(20),
        )
        .map_err(|error| setup::setup_failed("writing a changed file", &error))?;
    }
    Ok(())
}

/// The worktree on `branch` below one daemon's places.
async fn worktree_under(places: &Places, branch: &str) -> Result<PathBuf, BenchError> {
    let projects = fs::read_dir(places.workspaces())
        .map_err(|error| run_failed("listing the Workspace projects", error))?;
    for project in projects {
        let project = project.map_err(|error| run_failed("reading a Project folder", error))?;
        let worktrees = fs::read_dir(project.path())
            .map_err(|error| run_failed("listing a Project's Workspaces", error))?;
        for worktree in worktrees {
            let path = worktree
                .map_err(|error| run_failed("reading a Workspace folder", error))?
                .path();
            if path.join(".git").exists()
                && git_text(&path, &["branch", "--show-current"]).await? == branch
            {
                return Ok(path);
            }
        }
    }
    Err(BenchError::Run(format!(
        "no worktree on branch {branch} under {}",
        places.workspaces().display()
    )))
}

/// Proves the move carried the complete eligible tree and its git state.
async fn verify(a: &Path, b: &Path, changed_files: usize) -> Result<(), BenchError> {
    let listed = &["ls-files", "--cached", "--others", "--exclude-standard"];
    let a_files = git_text(a, listed).await?;
    let b_files = git_text(b, listed).await?;
    if b_files != a_files {
        return Err(BenchError::Run(
            "the moved Workspace's file list differs".to_owned(),
        ));
    }
    for file in a_files.lines() {
        let a_body =
            fs::read(a.join(file)).map_err(|error| run_failed("reading A's moved file", error))?;
        let b_body =
            fs::read(b.join(file)).map_err(|error| run_failed("reading B's moved file", error))?;
        if b_body != a_body {
            return Err(BenchError::Run(format!("the moved file {file} differs")));
        }
    }
    for (what, args) in [
        ("branch", &["branch", "--show-current"][..]),
        ("HEAD", &["rev-parse", "HEAD"][..]),
        (
            "unstaged state",
            &["status", "--porcelain=v2", "--untracked-files=all"][..],
        ),
    ] {
        if git_text(a, args).await? != git_text(b, args).await? {
            return Err(BenchError::Run(format!(
                "the moved Workspace's {what} differs"
            )));
        }
    }
    let dirty = git_text(b, &["status", "--porcelain=v2", "--untracked-files=all"])
        .await?
        .lines()
        .count();
    if dirty != changed_files {
        return Err(BenchError::Run(format!(
            "the moved Workspace has {dirty} dirty paths, not {changed_files}"
        )));
    }
    Ok(())
}

/// Runs a read-only git command and trims its UTF-8 output.
async fn git_text(dir: &Path, args: &[&str]) -> Result<String, BenchError> {
    let output = setup::git_output(dir, args).await?;
    let text = String::from_utf8(output)
        .map_err(|error| BenchError::Run(format!("git returned non-UTF-8 output: {error}")))?;
    Ok(text.trim().to_owned())
}

/// A temporary path as a git argument.
fn path_text(path: &Path) -> Result<&str, BenchError> {
    path.to_str()
        .ok_or_else(|| BenchError::Setup(format!("{} is not a UTF-8 path", path.display())))
}

/// A run error with its operation.
fn run_failed(what: &str, error: impl std::fmt::Display) -> BenchError {
    BenchError::Run(format!("{what}: {error}"))
}

/// Adds a kept-root note to either kind of failure.
fn with_root(error: BenchError, root: &Path) -> BenchError {
    let note = |message: String| format!("{message} (its root is kept: {})", root.display());
    match error {
        BenchError::Setup(message) => BenchError::Setup(note(message)),
        BenchError::Run(message) => BenchError::Run(note(message)),
    }
}
