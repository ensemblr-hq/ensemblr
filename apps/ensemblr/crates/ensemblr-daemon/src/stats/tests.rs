use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use ensemblr_core::BaseBranch;
use ensemblr_core::forge::ForgeSetting;
use ensemblr_protocol::{FileChange, FileStatus, LineCounts};
use gix::ObjectId;

use super::Stats;
use super::side::{LARGEST, blob_hash};
use crate::git::read::{self, tests::git};
use crate::git::remote::RemoteKey;
use crate::git::{RequestCommits, WorkspaceGit};

/// A Project with a bare origin, and a Workspace on `feature` cut from
/// `origin/main`.
pub(crate) struct Repo {
    pub(crate) _temp: tempfile::TempDir,
    pub(crate) root: PathBuf,
    pub(crate) git: WorkspaceGit,
}

pub(crate) fn repo(name: &str) -> Repo {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("root");
    let origin = temp.path().join("origin.git");
    fs::create_dir(&root).unwrap();
    git(temp.path(), &["init", "--quiet", "--bare", "origin.git"]);
    git(&root, &["init", "--quiet", "--initial-branch", "main"]);
    fs::write(root.join("a.txt"), "one\ntwo\n").unwrap();
    fs::write(root.join("gone.txt"), "gone\n").unwrap();
    fs::write(root.join(".gitignore"), "node_modules/\ntarget/\n").unwrap();
    git(&root, &["add", "."]);
    git(&root, &["commit", "--quiet", "--message", "first"]);
    git(
        &root,
        &["remote", "add", "origin", origin.to_str().unwrap()],
    );
    git(&root, &["push", "--quiet", "origin", "main"]);
    let worktree = temp.path().join(name);
    git(
        &root,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            name,
            worktree.to_str().unwrap(),
            "origin/main",
        ],
    );
    let workspace = WorkspaceGit {
        git_dir: root.join(".git/worktrees").join(name),
        common_dir: root.join(".git"),
        worktree,
        remote: "origin".to_owned(),
        base: Some(BaseBranch::new("main").unwrap()),
        request: None,
    };
    Repo {
        _temp: temp,
        root,
        git: workspace,
    }
}

fn change(path: &str, status: FileStatus, lines: Option<(u64, u64)>) -> FileChange {
    FileChange {
        path: path.to_owned(),
        status,
        lines: lines.map(|(added, removed)| LineCounts { added, removed }),
    }
}

#[test]
fn a_full_recompute_finds_every_change_against_the_merge_base() {
    let repo = repo("bach");
    let worktree = &repo.git.worktree;
    fs::write(worktree.join("a.txt"), "one\nthree\n").unwrap();
    git(
        worktree,
        &["commit", "--quiet", "--all", "--message", "three"],
    );
    fs::write(worktree.join("a.txt"), "one\nthree\nfour\n").unwrap();
    fs::remove_file(worktree.join("gone.txt")).unwrap();
    fs::write(worktree.join("new.txt"), "new\n").unwrap();
    fs::write(worktree.join("staged.txt"), "s\n").unwrap();
    git(worktree, &["add", "staged.txt"]);
    fs::write(worktree.join("blob.bin"), b"\0\x01\x02").unwrap();
    fs::create_dir(worktree.join("node_modules")).unwrap();
    fs::write(worktree.join("node_modules/x.js"), "x\n").unwrap();
    fs::write(
        worktree.join("large.txt"),
        vec![b'a'; 1 + usize::try_from(LARGEST).unwrap()],
    )
    .unwrap();

    let stats = Stats::compute(&repo.git, None).unwrap();

    assert_eq!(
        stats.files(),
        [
            change("a.txt", FileStatus::Modified, Some((2, 1))),
            change("blob.bin", FileStatus::Untracked, None),
            change("gone.txt", FileStatus::Deleted, Some((0, 1))),
            change("large.txt", FileStatus::Untracked, None),
            change("new.txt", FileStatus::Untracked, Some((1, 0))),
            change("staged.txt", FileStatus::Added, Some((1, 0))),
        ]
    );
    let totals = stats.totals();
    assert_eq!((totals.files, totals.added, totals.removed), (6, 4, 2));
    assert_eq!((totals.ahead, totals.behind), (1, 0));
}

#[test]
fn an_update_works_out_only_the_paths_it_is_given() {
    let repo = repo("bach");
    let worktree = &repo.git.worktree;
    let mut stats = Stats::compute(&repo.git, None).unwrap();
    assert_eq!(stats.files(), Vec::<FileChange>::new());

    fs::write(worktree.join("a.txt"), "one\n").unwrap();
    fs::write(worktree.join("unseen.txt"), "not in the batch\n").unwrap();
    let paths = BTreeSet::from([PathBuf::from("a.txt")]);
    stats.update(&repo.git, &paths).unwrap();
    assert_eq!(
        stats.files(),
        [change("a.txt", FileStatus::Modified, Some((0, 1)))]
    );

    fs::write(worktree.join("a.txt"), "one\ntwo\n").unwrap();
    stats.update(&repo.git, &paths).unwrap();
    assert_eq!(
        stats.files(),
        Vec::<FileChange>::new(),
        "a file back as it was drops out"
    );
}

#[test]
fn an_update_that_names_a_directory_works_out_every_file() {
    let repo = repo("bach");
    let mut stats = Stats::compute(&repo.git, None).unwrap();
    fs::create_dir_all(repo.git.worktree.join("a/b")).unwrap();
    fs::write(repo.git.worktree.join("a/b/f"), "f\n").unwrap();
    fs::write(repo.git.worktree.join("elsewhere.txt"), "e\n").unwrap();

    let paths = BTreeSet::from([PathBuf::from("a")]);
    stats.update(&repo.git, &paths).unwrap();

    assert_eq!(
        stats.files(),
        [
            change("a/b/f", FileStatus::Untracked, Some((1, 0))),
            change("elsewhere.txt", FileStatus::Untracked, Some((1, 0))),
        ]
    );
}

#[test]
fn a_folder_replaced_by_a_file_shows_its_files_deleted() {
    let repo = repo("bach");
    let worktree = &repo.git.worktree;
    fs::create_dir(worktree.join("a")).unwrap();
    write_and_commit(worktree, "a/b", "b\n");
    fs::remove_dir_all(worktree.join("a")).unwrap();
    fs::write(worktree.join("a"), "a\n").unwrap();

    let stats = Stats::uncommitted(&repo.git).unwrap();

    assert_eq!(
        stats.files(),
        [
            change("a", FileStatus::Untracked, Some((1, 0))),
            change("a/b", FileStatus::Deleted, Some((0, 1))),
        ]
    );
}

#[test]
fn a_staged_rename_is_one_file_and_a_crlf_checkout_is_no_change() {
    let repo = repo("bach");
    let worktree = &repo.git.worktree;
    fs::write(worktree.join(".gitattributes"), "*.crlf text eol=crlf\n").unwrap();
    fs::write(worktree.join("w.crlf"), "x\r\ny\r\n").unwrap();
    git(worktree, &["add", ".gitattributes", "w.crlf"]);
    git(worktree, &["commit", "--quiet", "--message", "crlf"]);
    git(worktree, &["mv", "a.txt", "moved.txt"]);

    let stats = Stats::uncommitted(&repo.git).unwrap();

    assert_eq!(
        stats.files(),
        [change(
            "moved.txt",
            FileStatus::Renamed {
                from: "a.txt".to_owned()
            },
            Some((0, 0))
        )]
    );
    assert_eq!(stats.totals().files, 1);
}

#[test]
fn two_identical_files_moved_together_are_two_renames() {
    let repo = repo("bach");
    let worktree = &repo.git.worktree;
    fs::write(worktree.join("p.txt"), "same\n").unwrap();
    fs::write(worktree.join("q.txt"), "same\n").unwrap();
    git(worktree, &["add", "p.txt", "q.txt"]);
    git(worktree, &["commit", "--quiet", "--message", "twins"]);
    git(worktree, &["mv", "p.txt", "r.txt"]);
    git(worktree, &["mv", "q.txt", "s.txt"]);

    let stats = Stats::uncommitted(&repo.git).unwrap();

    let rename = |path: &str, from: &str| {
        change(
            path,
            FileStatus::Renamed {
                from: from.to_owned(),
            },
            Some((0, 0)),
        )
    };
    assert_eq!(
        stats.files(),
        [rename("r.txt", "p.txt"), rename("s.txt", "q.txt")]
    );
}

/// Returns `count` numbered lines, each starting with `word`.
fn numbered(word: &str, count: usize) -> String {
    let lines: Vec<String> = (0..count).map(|line| format!("{word} {line}\n")).collect();
    lines.concat()
}

/// Commits `text` at `path` in the checkout at `dir`.
fn write_and_commit(dir: &Path, path: &str, text: &str) {
    fs::write(dir.join(path), text).unwrap();
    git(dir, &["add", path]);
    git(dir, &["commit", "--quiet", "--message", path]);
}

/// A Workspace whose base branch holds `big.txt`, ten lines long.
fn repo_with_big() -> Repo {
    let repo = repo("bach");
    write_and_commit(&repo.root, "big.txt", &numbered("line", 10));
    git(&repo.root, &["push", "--quiet", "origin", "main"]);
    git(&repo.git.worktree, &["reset", "--quiet", "--hard", "main"]);
    repo
}

/// `big.txt`'s text with its last line changed.
fn edited() -> String {
    numbered("line", 9) + "changed\n"
}

fn renamed(path: &str, lines: (u64, u64)) -> FileChange {
    change(
        path,
        FileStatus::Renamed {
            from: "big.txt".to_owned(),
        },
        Some(lines),
    )
}

#[test]
fn a_committed_file_moved_and_edited_is_one_rename_with_its_real_lines() {
    let repo = repo_with_big();
    let worktree = &repo.git.worktree;
    git(worktree, &["mv", "big.txt", "moved.txt"]);
    write_and_commit(worktree, "moved.txt", &edited());

    let stats = Stats::compute(&repo.git, None).unwrap();

    assert_eq!(stats.files(), [renamed("moved.txt", (1, 1))]);
    let totals = stats.totals();
    assert_eq!((totals.files, totals.added, totals.removed), (1, 1, 1));
    let (file, computed) = stats.changed().remove(0);
    assert_eq!(
        file.old,
        Some(blob_hash(numbered("line", 10).as_bytes()).unwrap())
    );
    assert_eq!(computed.hunks.len(), 1);
}

#[test]
fn updates_of_single_paths_pair_an_uncommitted_move_and_part_it_again() {
    let repo = repo_with_big();
    let worktree = &repo.git.worktree;
    let mut stats = Stats::compute(&repo.git, None).unwrap();
    let both = BTreeSet::from([PathBuf::from("big.txt"), PathBuf::from("moved.txt")]);

    fs::rename(worktree.join("big.txt"), worktree.join("moved.txt")).unwrap();
    fs::write(worktree.join("moved.txt"), edited()).unwrap();
    stats.update(&repo.git, &both).unwrap();
    assert_eq!(stats.files(), [renamed("moved.txt", (1, 1))]);

    fs::write(worktree.join("moved.txt"), numbered("line", 8)).unwrap();
    let moved = BTreeSet::from([PathBuf::from("moved.txt")]);
    stats.update(&repo.git, &moved).unwrap();
    assert_eq!(stats.files(), [renamed("moved.txt", (0, 2))]);

    fs::write(worktree.join("moved.txt"), numbered("other", 10)).unwrap();
    stats.update(&repo.git, &moved).unwrap();
    assert_eq!(
        stats.files(),
        [
            change("big.txt", FileStatus::Deleted, Some((0, 10))),
            change("moved.txt", FileStatus::Untracked, Some((10, 0))),
        ]
    );
}

#[test]
fn identical_content_pairs_before_a_similar_one() {
    let repo = repo_with_big();
    let worktree = &repo.git.worktree;
    git(worktree, &["mv", "big.txt", "z.txt"]);
    write_and_commit(worktree, "a.txt2", &edited());

    let stats = Stats::compute(&repo.git, None).unwrap();

    assert_eq!(
        stats.files(),
        [
            change("a.txt2", FileStatus::Added, Some((10, 0))),
            renamed("z.txt", (0, 0)),
        ]
    );
}

#[test]
fn the_base_is_the_remote_tracking_branch_when_there_is_one() {
    let repo = repo("bach");
    fs::write(repo.root.join("b.txt"), "b\n").unwrap();
    git(&repo.root, &["add", "b.txt"]);
    git(&repo.root, &["commit", "--quiet", "--message", "b"]);
    git(&repo.root, &["push", "--quiet", "origin", "main"]);
    git(&repo.root, &["fetch", "--quiet", "origin"]);
    git(&repo.root, &["reset", "--quiet", "--hard", "HEAD~1"]);

    let stats = Stats::compute(&repo.git, None).unwrap();

    assert_eq!(stats.files(), Vec::<FileChange>::new());
    assert_eq!(stats.totals().behind, 1);
}

/// Commits `path` in the checkout at `dir`.
///
/// Returns the new commit.
fn commit(dir: &Path, path: &str) -> ObjectId {
    fs::write(dir.join(path), "new\n").unwrap();
    git(dir, &["add", path]);
    git(dir, &["commit", "--quiet", "--message", path]);
    tip(dir)
}

/// Returns the commit checked out at `dir`.
fn tip(dir: &Path) -> ObjectId {
    let repo = read::open(dir).unwrap();
    read::head(&repo).unwrap().0
}

/// Merges `branch` into `repo`'s `main` with `how`, lands one more commit
/// after it, and pushes, so `origin/main` has moved past the merge.
fn land(repo: &Repo, branch: &str, how: &str) {
    git(&repo.root, &["merge", "--quiet", "--no-edit", how, branch]);
    commit(&repo.root, "later.txt");
    git(&repo.root, &["push", "--quiet", "origin", "main"]);
}

/// Gives `repo`'s branch a request at `head` that forked at `base`, found while
/// the remote was as it is.
fn requested(repo: &mut Repo, head: ObjectId, base: Option<ObjectId>) {
    let root = read::open(&repo.git.common_dir).unwrap();
    let (remote, _) = RemoteKey::read(&root, &repo.git.remote, ForgeSetting::Auto).unwrap();
    repo.git.request = Some(RequestCommits { head, base, remote });
}

/// Returns the paths of the changes in `repo`'s worktree.
fn changed_paths(repo: &Repo) -> Vec<String> {
    let stats = Stats::compute(&repo.git, None).unwrap();
    stats.files().into_iter().map(|file| file.path).collect()
}

#[test]
fn a_branch_landed_by_a_merge_commit_keeps_its_changes() {
    let mut repo = repo("bach");
    commit(&repo.root, "before.txt");
    let head = commit(&repo.git.worktree, "mine.txt");
    land(&repo, "bach", "--no-ff");
    requested(&mut repo, head, None);

    assert_eq!(changed_paths(&repo), ["mine.txt"]);
}

#[test]
fn a_merged_branch_that_took_its_base_in_shows_only_its_own_changes() {
    let mut repo = repo("bach");
    commit(&repo.git.worktree, "mine.txt");
    commit(&repo.root, "theirs.txt");
    git(
        &repo.git.worktree,
        &["merge", "--quiet", "--no-edit", "main"],
    );
    let head = tip(&repo.git.worktree);
    land(&repo, "bach", "--no-ff");
    requested(&mut repo, head, None);

    assert_eq!(changed_paths(&repo), ["mine.txt"]);
}

#[test]
fn a_fast_forwarded_branch_keeps_its_changes_from_the_forges_base() {
    let mut repo = repo("bach");
    let base = tip(&repo.root);
    let head = commit(&repo.git.worktree, "mine.txt");
    land(&repo, "bach", "--ff-only");
    requested(&mut repo, head, Some(base));

    assert_eq!(changed_paths(&repo), ["mine.txt"]);
}

#[test]
fn a_branch_moved_onto_its_base_after_the_merge_has_no_changes() {
    let mut repo = repo("bach");
    let base = tip(&repo.root);
    let head = commit(&repo.git.worktree, "mine.txt");
    land(&repo, "bach", "--no-ff");
    git(
        &repo.git.worktree,
        &["reset", "--quiet", "--hard", "origin/main"],
    );
    requested(&mut repo, head, Some(base));

    assert_eq!(changed_paths(&repo), Vec::<String>::new());
}

#[test]
fn a_fresh_branch_its_base_merged_past_has_no_changes() {
    let repo = repo("bach");
    git(&repo.root, &["checkout", "--quiet", "-b", "other"]);
    commit(&repo.root, "other.txt");
    git(&repo.git.worktree, &["reset", "--quiet", "--hard", "other"]);
    git(&repo.root, &["checkout", "--quiet", "main"]);
    land(&repo, "other", "--no-ff");

    assert_eq!(changed_paths(&repo), Vec::<String>::new());
}
#[test]
fn over_budget_similarity_keeps_only_the_strong_same_name_move() {
    let repo = repo("bounded");
    fs::create_dir(repo.root.join("old")).unwrap();
    for index in 0..101 {
        fs::write(
            repo.root.join(format!("deleted-{index}.txt")),
            numbered(&format!("old-{index}"), 10),
        )
        .unwrap();
    }
    fs::write(repo.root.join("old/strong.txt"), numbered("strong", 10)).unwrap();
    git(&repo.root, &["add", "."]);
    git(&repo.root, &["commit", "--quiet", "--message", "sources"]);
    git(&repo.root, &["push", "--quiet", "origin", "main"]);
    let worktree = &repo.git.worktree;
    git(worktree, &["reset", "--quiet", "--hard", "main"]);
    fs::create_dir(worktree.join("new")).unwrap();
    for index in 0..101 {
        fs::remove_file(worktree.join(format!("deleted-{index}.txt"))).unwrap();
        let text = if index == 0 {
            numbered("old-0", 9) + "changed\n"
        } else {
            numbered(&format!("new-{index}"), 10)
        };
        fs::write(worktree.join(format!("arrived-{index}.txt")), text).unwrap();
    }
    fs::remove_file(worktree.join("old/strong.txt")).unwrap();
    fs::write(
        worktree.join("new/strong.txt"),
        numbered("strong", 9) + "changed\n",
    )
    .unwrap();
    let stats = Stats::compute(&repo.git, None).unwrap();
    let moves: Vec<_> = stats
        .files()
        .into_iter()
        .filter(|file| matches!(file.status, FileStatus::Renamed { .. }))
        .collect();
    assert_eq!(
        moves,
        [change(
            "new/strong.txt",
            FileStatus::Renamed {
                from: "old/strong.txt".into()
            },
            Some((1, 1))
        )]
    );
    assert!(
        stats
            .files()
            .iter()
            .any(|file| file.path == "arrived-0.txt" && file.status == FileStatus::Untracked)
    );
    assert!(
        stats
            .files()
            .iter()
            .any(|file| file.path == "deleted-0.txt" && file.status == FileStatus::Deleted)
    );
}
