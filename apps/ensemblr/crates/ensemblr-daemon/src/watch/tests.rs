use std::fs;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use ensemblr_core::WorkspaceId;
use notify::RecursiveMode;
use tokio::sync::watch;

use super::{Batch, Watch};
use crate::git::WorkspaceGit;
use crate::git::read::tests::git;
use crate::stats::tests::repo;

const QUIET_ENOUGH: Duration = Duration::from_millis(600);

/// The id of the test Workspace number `n`, the same for the same `n`.
fn workspace(n: u8) -> WorkspaceId {
    format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{n:02x}")
        .parse()
        .unwrap()
}

struct Watching {
    watch: Watch,
    _config: tempfile::TempDir,
}

/// A running [`Watch`] with an empty config folder, which lasts as long as
/// the answer.
fn watching() -> Watching {
    let config = tempfile::tempdir().unwrap();
    let config_dir = config.path().canonicalize().unwrap();
    let (watch, start) = Watch::prepare(&config_dir, watch::channel(0).0, true).unwrap();
    start.send(()).unwrap();
    Watching {
        watch,
        _config: config,
    }
}

/// Has `watch` watch the worktree of `git` as the Workspace `id`, and answers
/// the receiver its batches come out of.
fn open(watch: &Watch, id: WorkspaceId, git: &WorkspaceGit) -> mpsc::Receiver<Batch> {
    let (sender, batches) = mpsc::channel();
    watch
        .open(id, git, Box::new(move |batch| sender.send(batch).unwrap()))
        .unwrap();
    batches
}

/// The next batch that names `path`, or panics.
fn naming(batches: &mpsc::Receiver<Batch>, path: &str) -> Batch {
    loop {
        let batch = batches
            .recv_timeout(crate::PATIENCE)
            .expect("no batch came");
        if batch.paths.contains(Path::new(path)) {
            return batch;
        }
    }
}

/// The one stream macOS has restarts to watch another worktree.
#[cfg(target_os = "macos")]
#[test]
fn watching_another_workspace_has_the_open_ones_worked_out_again() {
    let (first, second) = (repo("bach"), repo("liszt"));
    let watching = watching();
    let batches = open(&watching.watch, workspace(1), &first.git);

    let others = open(&watching.watch, workspace(2), &second.git);

    let batch = batches
        .recv_timeout(crate::PATIENCE)
        .expect("no batch came");
    assert!(batch.rescan && batch.refs);
    assert!(others.recv_timeout(QUIET_ENOUGH).is_err());
}

/// An edit names the file, and asks for neither the refs nor a rescan.
#[test]
fn editing_a_file_sends_its_path() {
    let repo = repo("bach");
    let watching = watching();
    let batches = open(&watching.watch, workspace(1), &repo.git);

    fs::write(repo.git.worktree.join("a.txt"), "edited\n").unwrap();

    let batch = naming(&batches, "a.txt");
    assert!(!batch.refs && !batch.rescan);
}

/// A file that wasn't there says that the folder's entries changed.
#[test]
fn a_new_file_moves_the_entries() {
    let repo = repo("bach");
    let watching = watching();
    let batches = open(&watching.watch, workspace(1), &repo.git);

    fs::write(repo.git.worktree.join("new.txt"), "new\n").unwrap();

    assert!(naming(&batches, "new.txt").entries);
}

/// A new folder git ignores changes the entries, and its path stays out of
/// the batch.
#[test]
fn an_ignored_folder_appearing_moves_the_entries_but_names_nothing() {
    let repo = repo("bach");
    let watching = watching();
    let batches = open(&watching.watch, workspace(1), &repo.git);

    fs::create_dir(repo.git.worktree.join("target")).unwrap();

    let batch = batches
        .recv_timeout(crate::PATIENCE)
        .expect("no batch came");
    assert!(batch.entries);
    assert!(batch.paths.is_empty(), "git ignores it: {:?}", batch.paths);
}

/// Writes below ignored folders, to git's objects and to its index lock send
/// no batch.
#[test]
fn writes_in_ignored_trees_and_git_objects_send_nothing() {
    let repo = repo("bach");
    let worktree = &repo.git.worktree;
    fs::create_dir_all(worktree.join("node_modules/pkg")).unwrap();
    fs::create_dir_all(worktree.join("target/debug")).unwrap();
    let watching = watching();
    let batches = open(&watching.watch, workspace(1), &repo.git);

    fs::write(worktree.join("node_modules/pkg/index.js"), "x\n").unwrap();
    fs::write(worktree.join("target/debug/out"), "x\n").unwrap();
    fs::create_dir_all(worktree.join("target/release")).unwrap();
    fs::create_dir_all(repo.root.join(".git/objects/ff")).unwrap();
    fs::write(repo.root.join(".git/objects/ff/00"), "x\n").unwrap();
    fs::write(repo.root.join(".git/index.lock"), "x\n").unwrap();

    assert_eq!(batches.recv_timeout(QUIET_ENOUGH).ok(), None);
}

/// Waits for a batch of `batches` that `wanted` takes, or panics.
fn until(batches: &mpsc::Receiver<Batch>, wanted: impl Fn(&Batch) -> bool) {
    while !wanted(
        &batches
            .recv_timeout(crate::PATIENCE)
            .expect("no batch came"),
    ) {}
}

/// Editing a `.gitignore` asks for a rescan even when its own rules ignore
/// it.
#[test]
fn a_gitignore_that_ignores_itself_still_asks_for_a_rescan() {
    let repo = repo("bach");
    let folder = repo.git.worktree.join("sub");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join(".gitignore"), ".gitignore\n").unwrap();
    let watching = watching();
    let batches = open(&watching.watch, workspace(1), &repo.git);

    fs::write(folder.join(".gitignore"), ".gitignore\n*.log\n").unwrap();

    until(&batches, |batch| batch.rescan);
}

/// Once an edited `.gitignore` stops ignoring a folder, a `.gitignore`
/// written in that folder asks for a rescan too.
#[test]
fn a_gitignore_in_a_folder_another_one_let_in_asks_for_a_rescan() {
    let repo = repo("bach");
    let worktree = &repo.git.worktree;
    fs::create_dir(worktree.join("target")).unwrap();
    fs::write(worktree.join("target/a.log"), "a\n").unwrap();
    let watching = watching();
    let batches = open(&watching.watch, workspace(1), &repo.git);

    fs::write(worktree.join(".gitignore"), "node_modules/\n").unwrap();
    assert!(naming(&batches, ".gitignore").rescan);
    fs::write(worktree.join("target/.gitignore"), "*.log\n").unwrap();

    assert!(naming(&batches, "target/.gitignore").rescan);
}

/// A file in an ignored folder sends its edits once `git add --force` has
/// tracked it, though the Workspace was open before.
#[test]
fn a_file_force_added_after_opening_is_watched() {
    let repo = repo("bach");
    let worktree = &repo.git.worktree;
    fs::create_dir(worktree.join("target")).unwrap();
    fs::write(worktree.join("target/keep.txt"), "kept\n").unwrap();
    let watching = watching();
    let batches = open(&watching.watch, workspace(1), &repo.git);

    git(worktree, &["add", "--force", "target/keep.txt"]);
    until(&batches, |batch| batch.index);
    fs::write(worktree.join("target/keep.txt"), "edited\n").unwrap();

    naming(&batches, "target/keep.txt");
}

/// The same holds after the file was untracked and its folder deleted and
/// made again.
#[test]
fn a_file_force_added_in_a_recreated_folder_is_watched() {
    let repo = repo("bach");
    let worktree = &repo.git.worktree;
    fs::create_dir(worktree.join("target")).unwrap();
    fs::write(worktree.join("target/keep.txt"), "kept\n").unwrap();
    git(worktree, &["add", "--force", "target/keep.txt"]);
    let watching = watching();
    let batches = open(&watching.watch, workspace(1), &repo.git);

    git(worktree, &["rm", "--quiet", "--cached", "target/keep.txt"]);
    until(&batches, |batch| batch.index);
    fs::remove_dir_all(worktree.join("target")).unwrap();
    fs::create_dir(worktree.join("target")).unwrap();
    fs::write(worktree.join("target/keep.txt"), "again\n").unwrap();
    until(&batches, |batch| batch.entries);
    git(worktree, &["add", "--force", "target/keep.txt"]);
    until(&batches, |batch| batch.index);
    fs::write(worktree.join("target/keep.txt"), "edited\n").unwrap();

    naming(&batches, "target/keep.txt");
}

/// Forgetting a folder drops the watches on it and below it, and keeps the
/// Workspace's others.
#[test]
fn a_folder_that_went_takes_its_watches_out_of_the_holds() {
    let repo = repo("bach");
    let worktree = repo.git.worktree.canonicalize().unwrap();
    let watching = watching();
    let _batches = open(&watching.watch, workspace(1), &repo.git);
    let gone = worktree.join("target");
    let below = gone.join("debug");
    fs::create_dir_all(&below).unwrap();
    let mut registry = super::lock(&watching.watch.registry);
    let registry = &mut *registry;
    let holds = &mut registry.workspaces.get_mut(&workspace(1)).unwrap().holds;
    let wanted = [&gone, &below].map(|path| (path.clone(), RecursiveMode::NonRecursive));
    assert_eq!(registry.watches.hold(holds, wanted.to_vec()), None);

    registry.forget_watches(workspace(1), &gone);

    let holds = &registry.workspaces[&workspace(1)].holds;
    for path in [&gone, &below] {
        assert!(!holds.contains(path) && !registry.watches.held.contains_key(path));
    }
    assert!(!holds.is_empty());
}

/// A commit sends a batch that says the refs changed.
#[test]
fn a_commit_sends_a_ref_batch() {
    let repo = repo("bach");
    let watching = watching();
    let batches = open(&watching.watch, workspace(1), &repo.git);

    fs::write(repo.git.worktree.join("a.txt"), "edited\n").unwrap();
    git(
        &repo.git.worktree,
        &["commit", "--quiet", "--all", "--message", "edit"],
    );

    while !batches
        .recv_timeout(crate::PATIENCE)
        .expect("no batch came")
        .refs
    {}
}

/// A remote's first ref sends a ref batch though `refs/remotes` wasn't there
/// when the Workspace opened.
#[test]
fn the_first_ref_of_a_remote_never_fetched_sends_a_ref_batch() {
    let repo = repo("bach");
    fs::remove_dir_all(repo.root.join(".git/refs/remotes")).unwrap();
    let watching = watching();
    let batches = open(&watching.watch, workspace(1), &repo.git);

    git(
        &repo.git.worktree,
        &["update-ref", "refs/remotes/origin/bach", "HEAD"],
    );

    while !batches
        .recv_timeout(crate::PATIENCE)
        .expect("no batch came")
        .refs
    {}
}

/// Two Workspaces of one Project hold one watch on its refs: it stays until
/// both are closed, and a closed one gets no more batches.
#[test]
fn workspaces_of_one_project_share_its_git_directory() {
    let repo = repo("bach");
    let other = repo.root.parent().unwrap().join("handel");
    git(
        &repo.root,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "handel",
            other.to_str().unwrap(),
            "main",
        ],
    );
    let second = WorkspaceGit {
        worktree: other,
        git_dir: repo.root.join(".git/worktrees/handel"),
        ..repo.git.clone()
    };
    let refs = repo.root.join(".git/refs").canonicalize().unwrap();
    let holders = |watch: &Watch| {
        super::lock(&watch.registry)
            .watches
            .held
            .get(&refs)
            .copied()
    };
    let watching = watching();
    let first = open(&watching.watch, workspace(1), &repo.git);
    let _second = open(&watching.watch, workspace(2), &second);
    assert_eq!(holders(&watching.watch), Some(2));

    watching.watch.close(workspace(1));
    assert_eq!(holders(&watching.watch), Some(1));
    git(
        &second.worktree,
        &["commit", "--quiet", "--allow-empty", "--message", "e"],
    );
    assert_eq!(
        first.recv_timeout(QUIET_ENOUGH).ok(),
        None,
        "closed means no batches"
    );

    watching.watch.close(workspace(2));
    assert_eq!(holders(&watching.watch), None);
}
