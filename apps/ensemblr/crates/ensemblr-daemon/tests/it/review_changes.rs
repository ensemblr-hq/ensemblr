//! The Changes panel's sources through the daemon (phase 10 plan §6 "done
//! when" #1): a Workspace with two commits, staged, unstaged and untracked
//! edits, a staged rename and then a rebase stopped on a conflict lists
//! each source right; the feed follows an edit within a second, Viewed
//! marks included; All files hears an entry come or go, an ignored one
//! too; discard confirms against its token; `git merge-tree` names the
//! conflicts against the base.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::support::PATIENCE;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::support::{Fixture, git, git_ok, git_out};
use ensemblr_client::{
    ChangeList, Client, ClientError, ConflictKind, DiscardScope, Failure, FeedEvent, FilesFeed,
    GitOperation, NewWorkspace, ReviewFailure, SourceRequest, WatchState, WorkspaceEvent,
};
use ensemblr_core::review::{ChangeStatus, CommitId, DiffSource, Lines};
use ensemblr_core::{RepoPath, WorkspaceId};
use ensemblr_daemon::{Config, Daemon};
use tokio::time::timeout;

/// The budget for an edit to reach a follower (ADR 0108).
const WITHIN: Duration = Duration::from_secs(1);
struct World {
    fixture: Fixture,
    daemon: Daemon,
    client: Client,
    workspace: WorkspaceId,
    worktree: PathBuf,
}

async fn world() -> World {
    let fixture = Fixture::new();
    let daemon = Daemon::start(Config {
        watch_files: true,
        ..fixture.config()
    })
    .await
    .unwrap();
    let client = Client::connect(daemon.socket(), "review test")
        .await
        .unwrap();
    let project = client.add_project(&fixture.root).await.unwrap();
    let summary = client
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
        .summary;
    let worktree = fixture.worktree(&summary);
    World {
        fixture,
        daemon,
        client,
        workspace: summary.id,
        worktree,
    }
}

fn path(text: &str) -> RepoPath {
    RepoPath::parse(text).unwrap()
}

fn statuses(list: &ChangeList) -> Vec<(&str, ChangeStatus)> {
    list.files
        .iter()
        .map(|file| (file.path.as_str(), file.status.clone()))
        .collect()
}

async fn list(world: &World, source: DiffSource) -> ChangeList {
    world
        .client
        .subscribe_changes(world.workspace, source)
        .await
        .unwrap()
        .start()
        .clone()
}

/// `source`'s list once `wanted` takes it. All changes answers from the
/// watcher's stats, which take an edit made within its debounce window
/// only with the next batch; the feed then sends the list again.
async fn list_once(
    world: &World,
    source: DiffSource,
    wanted: impl Fn(&ChangeList) -> bool,
) -> ChangeList {
    let mut feed = world
        .client
        .subscribe_changes(world.workspace, source)
        .await
        .unwrap();
    if wanted(feed.start()) {
        return feed.start().clone();
    }
    next_list(&mut feed, PATIENCE, wanted).await
}

fn commit_id(world: &World, revision: &str) -> CommitId {
    git_out(&world.worktree, &["rev-parse", revision])
        .parse()
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn every_source_lists_its_files_and_a_stopped_rebase_puts_conflicts_first() {
    let world = world().await;
    let tree = &world.worktree;
    fs::write(tree.join("README.md"), "demo\nfirst\n").unwrap();
    git(tree, &["commit", "--quiet", "--all", "--message", "one"]);
    fs::write(tree.join("c.txt"), "c\n").unwrap();
    git(tree, &["add", "c.txt"]);
    git(tree, &["commit", "--quiet", "--message", "two"]);
    let (one, two) = (commit_id(&world, "HEAD~1"), commit_id(&world, "HEAD"));
    fs::write(tree.join("staged.txt"), "s\n").unwrap();
    git(tree, &["add", "staged.txt"]);
    git(tree, &["mv", "Cargo.lock", "Moved.lock"]);
    fs::write(tree.join("README.md"), "demo\nfirst\nsecond\n").unwrap();
    fs::write(tree.join("u.txt"), "u\n").unwrap();

    let renamed = ChangeStatus::Renamed {
        from: path("Cargo.lock"),
    };
    let every = [
        ("Moved.lock", renamed.clone()),
        ("README.md", ChangeStatus::Modified),
        ("c.txt", ChangeStatus::Added),
        ("staged.txt", ChangeStatus::Added),
        ("u.txt", ChangeStatus::Untracked),
    ];
    let all = list_once(&world, DiffSource::AllChanges, |list| {
        statuses(list) == every
    })
    .await;
    assert_eq!(statuses(&all), every);
    let readme = &all.files[1];
    assert_eq!(
        readme.lines,
        Some(Lines {
            added: 2,
            removed: 0
        })
    );
    assert!(readme.old.is_some() && readme.new.is_some());
    assert_eq!((all.totals.files, all.totals.ahead), (5, 2));
    assert_eq!((all.operation, all.degraded), (None, None));

    let uncommitted = list(&world, DiffSource::Uncommitted).await;
    assert_eq!(
        statuses(&uncommitted),
        [
            ("Moved.lock", renamed),
            ("README.md", ChangeStatus::Modified),
            ("staged.txt", ChangeStatus::Added),
            ("u.txt", ChangeStatus::Untracked),
        ]
    );
    assert_eq!(
        uncommitted.files[1].lines,
        Some(Lines {
            added: 1,
            removed: 0
        })
    );

    let second = list(&world, DiffSource::Commit { commit: two }).await;
    assert_eq!(statuses(&second), [("c.txt", ChangeStatus::Added)]);
    let first = list(&world, DiffSource::Commit { commit: one }).await;
    assert_eq!(statuses(&first), [("README.md", ChangeStatus::Modified)]);

    let commits = world
        .client
        .list_commits_in(world.workspace, None, 10)
        .await
        .unwrap();
    let subjects: Vec<(&str, CommitId)> = commits
        .iter()
        .map(|commit| (commit.subject.as_str(), commit.id))
        .collect();
    assert_eq!(subjects, [("two", two), ("one", one)]);
    assert_eq!(commits[0].author, "Test");

    a_stopped_rebase_puts_conflicts_first(&world).await;
    world.daemon.shutdown().await;
}

/// Commits what `world`'s worktree holds, then upstream changes the same
/// line of `README.md`, so a rebase onto it stops: All changes and
/// Uncommitted put the conflict first, and it reads as one in progress.
async fn a_stopped_rebase_puts_conflicts_first(world: &World) {
    let tree = &world.worktree;
    git(tree, &["add", "--all"]);
    git(tree, &["commit", "--quiet", "--message", "three"]);
    fs::write(world.fixture.seed.join("README.md"), "demo\nupstream\n").unwrap();
    world.fixture.push_main("upstream");
    git(tree, &["fetch", "--quiet", "origin"]);
    assert!(
        !git_ok(tree, &["rebase", "origin/main"]),
        "the rebase stops"
    );

    let conflicted = ("README.md", ChangeStatus::Conflicted);
    let all = list_once(world, DiffSource::AllChanges, |list| {
        statuses(list).first() == Some(&conflicted)
    })
    .await;
    assert_eq!(all.operation, Some(GitOperation::Rebase));
    assert_eq!(statuses(&all)[0], conflicted);
    let uncommitted = list(world, DiffSource::Uncommitted).await;
    assert_eq!(
        statuses(&uncommitted)[0],
        ("README.md", ChangeStatus::Conflicted)
    );
    let conflicts = world.client.list_conflicts(world.workspace).await.unwrap();
    assert_eq!(conflicts.operation, Some(GitOperation::Rebase));
    assert_eq!(conflicts.in_progress, [path("README.md")]);
    let conflict = world
        .client
        .read_conflict(world.workspace, path("README.md"), Vec::new())
        .await
        .unwrap();
    assert_eq!(conflict.kind, ConflictKind::InProgress);
    assert!(conflict.base.is_some() && conflict.worktree.is_some());
    assert_eq!(conflict.diff.status, ChangeStatus::Conflicted);
    assert_ne!(conflict.diff.hunks.len(), 0);
}

/// Opens the Workspace as the app does and waits until it is watched.
async fn watch(world: &World) -> ensemblr_client::WorkspaceSubscription {
    let mut detail = world
        .client
        .subscribe_workspace(world.workspace)
        .await
        .unwrap();
    let mut watch = detail.detail().watch;
    timeout(PATIENCE, async {
        while watch != WatchState::Watching {
            match detail.next().await.unwrap() {
                WorkspaceEvent::Changed(now) | WorkspaceEvent::Resubscribed(now) => {
                    watch = now.watch;
                }
                other => panic!("{other:?}"),
            }
        }
    })
    .await
    .expect("the Workspace is watched");
    detail
}

/// The next list from `feed` that `wanted` takes, within `within`.
async fn next_list(
    feed: &mut ensemblr_client::ChangesFeed,
    within: Duration,
    wanted: impl Fn(&ChangeList) -> bool,
) -> ChangeList {
    timeout(within, async {
        loop {
            match feed.next().await.unwrap() {
                FeedEvent::Changed(list) | FeedEvent::Resubscribed(list) if wanted(&list) => {
                    return list;
                }
                FeedEvent::Changed(_) | FeedEvent::Resubscribed(_) => {}
                FeedEvent::Disconnected => panic!("the feed dropped"),
            }
        }
    })
    .await
    .expect("no such list came")
}

/// `git add` writes the index alone, so nothing in the worktree or in the
/// refs says the file is tracked now.
#[tokio::test(flavor = "multi_thread")]
async fn the_changes_feed_follows_a_change_only_the_index_saw() {
    let world = world().await;
    let _detail = watch(&world).await;
    let mut all = world
        .client
        .subscribe_changes(world.workspace, DiffSource::AllChanges)
        .await
        .unwrap();
    fs::write(world.worktree.join("u.txt"), "u\n").unwrap();
    let is = |status: ChangeStatus| {
        move |list: &ChangeList| statuses(list) == [("u.txt", status.clone())]
    };
    next_list(&mut all, PATIENCE, is(ChangeStatus::Untracked)).await;

    git(&world.worktree, &["add", "u.txt"]);

    next_list(&mut all, PATIENCE, is(ChangeStatus::Added)).await;
}

/// Whether a file in `list` has `lines` lines added.
fn added(list: &ChangeList, lines: usize) -> bool {
    list.files.iter().any(|file| {
        file.lines
            .is_some_and(|counted| usize::try_from(counted.added).ok() == Some(lines))
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn the_changes_feed_follows_an_edit_within_a_second_and_viewed_marks_hold_until_it_changes() {
    let world = world().await;
    let _detail = watch(&world).await;
    let mut all = world
        .client
        .subscribe_changes(world.workspace, DiffSource::AllChanges)
        .await
        .unwrap();
    let mut uncommitted = world
        .client
        .subscribe_changes(world.workspace, DiffSource::Uncommitted)
        .await
        .unwrap();
    assert_eq!(all.start().files.len(), 0);
    let readme = |list: &ChangeList| {
        list.files
            .iter()
            .any(|file| file.path.as_str() == "README.md")
    };

    let mut lines = 0;
    let mut best = Duration::MAX;
    while lines < 3 && best >= WITHIN {
        lines += 1;
        let edited = Instant::now();
        let text = format!("demo\n{}", "more\n".repeat(lines));
        fs::write(world.worktree.join("README.md"), text).unwrap();
        next_list(&mut all, PATIENCE, |list| added(list, lines)).await;
        best = best.min(edited.elapsed());
    }
    assert!(best < WITHIN, "{best:?}");
    next_list(&mut uncommitted, PATIENCE, readme).await;

    world
        .client
        .set_viewed(world.workspace, path("README.md"), true)
        .await
        .unwrap();
    let viewed = next_list(&mut all, PATIENCE, |list| !list.viewed.is_empty()).await;
    assert_eq!(viewed.viewed, [path("README.md")]);

    let text = format!("demo\n{}again\n", "more\n".repeat(lines));
    fs::write(world.worktree.join("README.md"), text).unwrap();
    let changed = next_list(&mut all, PATIENCE, |list| added(list, lines + 1)).await;
    assert_eq!(
        changed.viewed,
        [],
        "a file that changes again loses its mark"
    );
    world.daemon.shutdown().await;
}

/// Waits for `feed`'s next update.
async fn moved(feed: &mut FilesFeed) {
    match timeout(PATIENCE, feed.next())
        .await
        .expect("no files update came")
        .unwrap()
    {
        FeedEvent::Changed(()) | FeedEvent::Resubscribed(()) => {}
        FeedEvent::Disconnected => panic!("the feed dropped"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_files_feed_hears_an_entry_come_and_go_an_ignored_one_too() {
    let world = world().await;
    let _detail = watch(&world).await;
    let mut files = world
        .client
        .subscribe_files_in(world.workspace, None)
        .await
        .unwrap();

    fs::write(world.worktree.join("secret.txt"), "shh\n").unwrap();
    moved(&mut files).await;

    fs::create_dir(world.worktree.join("notes")).unwrap();
    moved(&mut files).await;

    fs::remove_dir(world.worktree.join("notes")).unwrap();
    moved(&mut files).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn discard_confirms_against_its_token_and_leaves_ignored_files() {
    let world = world().await;
    let tree = &world.worktree;
    fs::write(tree.join("README.md"), "changed\n").unwrap();
    fs::write(tree.join("s.txt"), "staged\n").unwrap();
    git(tree, &["add", "s.txt"]);
    fs::write(tree.join("u.txt"), "untracked\n").unwrap();
    fs::write(tree.join(".env.mine"), "SECRET=1\n").unwrap();

    let one = world
        .client
        .preview_discard(
            world.workspace,
            DiscardScope::Files {
                paths: vec![path("README.md")],
            },
        )
        .await
        .unwrap();
    assert_eq!((one.tracked, one.untracked), (1, 0));
    let preview = world
        .client
        .preview_discard(world.workspace, DiscardScope::AllUncommitted)
        .await
        .unwrap();
    assert_eq!(
        (preview.tracked, preview.untracked, preview.sessions_running),
        (2, 1, 0)
    );

    fs::write(tree.join("late.txt"), "written after the preview\n").unwrap();
    let stale = world
        .client
        .discard(world.workspace, DiscardScope::AllUncommitted, preview.token)
        .await;
    assert!(
        matches!(
            stale,
            Err(ClientError::Daemon(Failure::Review(
                ReviewFailure::DiscardStale
            )))
        ),
        "{stale:?}"
    );

    let again = world
        .client
        .preview_discard(world.workspace, DiscardScope::AllUncommitted)
        .await
        .unwrap();
    let done = world
        .client
        .discard(world.workspace, DiscardScope::AllUncommitted, again.token)
        .await
        .unwrap();
    assert_eq!((done.tracked, done.untracked), (2, 2));
    assert_eq!(
        fs::read_to_string(tree.join("README.md")).unwrap(),
        "demo\n"
    );
    assert!(!tree.join("s.txt").exists() && !tree.join("u.txt").exists());
    assert!(!tree.join("late.txt").exists());
    assert!(tree.join(".env.mine").exists(), "ignored files stay");
    assert_eq!(list(&world, DiffSource::Uncommitted).await.files.len(), 0);
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn discard_all_keeps_a_staged_change_its_preview_never_showed() {
    let world = world().await;
    let tree = &world.worktree;
    fs::write(tree.join("b.txt"), "b\n").unwrap();
    git(tree, &["add", "b.txt"]);
    git(tree, &["commit", "-qm", "b"]);
    fs::write(tree.join("README.md"), "staged only\n").unwrap();
    git(tree, &["add", "README.md"]);
    fs::write(tree.join("README.md"), "demo\n").unwrap();
    fs::write(tree.join("b.txt"), "edited\n").unwrap();
    fs::write(tree.join("u.txt"), "untracked\n").unwrap();

    let preview = world
        .client
        .preview_discard(world.workspace, DiscardScope::AllUncommitted)
        .await
        .unwrap();
    assert_eq!((preview.tracked, preview.untracked), (1, 1));
    world
        .client
        .discard(world.workspace, DiscardScope::AllUncommitted, preview.token)
        .await
        .unwrap();

    assert!(!tree.join("u.txt").exists());
    assert_eq!(fs::read_to_string(tree.join("b.txt")).unwrap(), "b\n");
    assert_eq!(git_out(tree, &["show", ":README.md"]), "staged only");
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn discarding_an_uncommitted_move_brings_the_old_path_back() {
    let world = world().await;
    let tree = &world.worktree;
    fs::rename(tree.join("README.md"), tree.join("moved.md")).unwrap();

    let preview = world
        .client
        .preview_discard(
            world.workspace,
            DiscardScope::Files {
                paths: vec![path("moved.md")],
            },
        )
        .await
        .unwrap();
    assert_eq!((preview.tracked, preview.untracked), (1, 1));
    world
        .client
        .discard(
            world.workspace,
            DiscardScope::Files {
                paths: vec![path("moved.md")],
            },
            preview.token,
        )
        .await
        .unwrap();

    assert!(!tree.join("moved.md").exists());
    assert_eq!(
        fs::read_to_string(tree.join("README.md")).unwrap(),
        "demo\n"
    );
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn discard_all_keeps_a_file_only_the_discarded_ignore_rule_hid() {
    let world = world().await;
    let tree = &world.worktree;
    let rules = fs::read_to_string(tree.join(".gitignore")).unwrap_or_default();
    fs::write(tree.join(".gitignore"), &rules).unwrap();
    git(tree, &["add", ".gitignore"]);
    git(tree, &["commit", "-qm", "rules", "--allow-empty"]);
    fs::write(tree.join(".gitignore"), format!("{rules}\nscratch.txt\n")).unwrap();
    fs::write(tree.join("scratch.txt"), "never previewed\n").unwrap();

    let preview = world
        .client
        .preview_discard(world.workspace, DiscardScope::AllUncommitted)
        .await
        .unwrap();
    assert_eq!((preview.tracked, preview.untracked), (1, 0));
    world
        .client
        .discard(world.workspace, DiscardScope::AllUncommitted, preview.token)
        .await
        .unwrap();

    assert_eq!(fs::read_to_string(tree.join(".gitignore")).unwrap(), rules);
    assert!(
        tree.join("scratch.txt").exists(),
        "a file the preview never showed stays"
    );
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn discard_all_cleans_only_the_untracked_files_it_previewed() {
    let world = world().await;
    let tree = &world.worktree;
    // `RepoPath` refuses a leading dash, so the preview can't show it.
    fs::write(tree.join("-draft.md"), "hidden from the preview\n").unwrap();
    fs::write(tree.join("shown.txt"), "previewed\n").unwrap();

    let preview = world
        .client
        .preview_discard(world.workspace, DiscardScope::AllUncommitted)
        .await
        .unwrap();
    assert_eq!(preview.untracked, 1);
    world
        .client
        .discard(world.workspace, DiscardScope::AllUncommitted, preview.token)
        .await
        .unwrap();

    assert!(!tree.join("shown.txt").exists());
    assert!(
        tree.join("-draft.md").exists(),
        "a file the preview never showed stays"
    );
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn merge_tree_names_the_files_that_would_conflict_with_the_base() {
    let world = world().await;
    let tree = &world.worktree;
    fs::write(tree.join("README.md"), "demo\nours\n").unwrap();
    fs::write(tree.join("café.txt"), "ours\n").unwrap();
    git(tree, &["add", "--all"]);
    git(tree, &["commit", "--quiet", "--message", "ours"]);
    let clean = world.client.list_conflicts(world.workspace).await.unwrap();
    assert_eq!((clean.in_progress.len(), clean.against_base.len()), (0, 0));

    fs::write(world.fixture.seed.join("README.md"), "demo\ntheirs\n").unwrap();
    fs::write(world.fixture.seed.join("café.txt"), "theirs\n").unwrap();
    world.fixture.push_main("theirs");
    git(tree, &["fetch", "--quiet", "origin"]);

    let conflicts = world.client.list_conflicts(world.workspace).await.unwrap();
    assert_eq!(
        conflicts.against_base,
        [path("README.md"), path("café.txt")]
    );
    assert_eq!(
        conflicts
            .base
            .as_ref()
            .map(ensemblr_core::BaseBranch::as_str),
        Some("main")
    );
    let conflict = world
        .client
        .read_conflict(world.workspace, path("README.md"), Vec::new())
        .await
        .unwrap();
    assert_eq!(conflict.kind, ConflictKind::AgainstBase);
    let texts: Vec<&str> = conflict
        .diff
        .texts
        .iter()
        .map(|side| side.text.as_str())
        .collect();
    assert_eq!(texts, ["demo\nours\n", "demo\ntheirs\n"]);
    world.daemon.shutdown().await;
}
