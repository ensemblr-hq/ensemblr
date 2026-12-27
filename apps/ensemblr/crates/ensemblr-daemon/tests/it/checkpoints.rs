//! Checkpoints (phase 11, Builder C): each turn takes one through a copy
//! of the index, never the user's; a restore takes a backup first, then
//! puts the files back as unstaged changes; a restore waits for no turn;
//! pruning keeps 200 of the Workspace's own and nobody else's.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use crate::support::sessions::{Follow, World, ended, eventually, fake, worktree};
use crate::support::{Fixture, git, git_ok, git_out, new_workspace};
use ensemblr_client::{
    AgentFailure, Client, ClientError, Failure, FileStatus, NewSession, SessionView, SourceRequest,
};
use ensemblr_core::SessionId;
use ensemblr_core::checkpoint::{KEEP, TurnId, ref_name};
use ensemblr_core::followup::SendHow;
use ensemblr_core::message::Message;
use ensemblr_core::timeline::{EntryKind, SessionNotice};
use ensemblr_daemon::Daemon;
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal};

/// How many answers the fake has given.
fn answers(view: &SessionView) -> usize {
    view.entries
        .iter()
        .filter(|entry| matches!(entry.kind, EntryKind::Text { .. }))
        .count()
}

/// The checkpoints the view's prompts took, in order.
fn taken(view: &SessionView) -> Vec<Option<TurnId>> {
    view.entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::UserPrompt { checkpoint, .. } => Some(*checkpoint),
            _ => None,
        })
        .collect()
}

/// Sends `text` and waits for the fake's `answers`th answer.
async fn turn(world: &World, follow: &mut Follow, session: SessionId, text: &str, answers: usize) {
    world
        .client
        .send(session, Message::text(text), SendHow::Auto)
        .await
        .unwrap();
    follow
        .until(|view| self::answers(view) == answers && ended(view.summary.state))
        .await;
}

/// Opens a Session on `hello` and waits for its first answer.
async fn first_turn(world: &World, text: &str) -> (SessionId, Follow) {
    let session = world.open("hello", text).await.id;
    let mut follow = world.follow(session).await;
    follow
        .until(|view| answers(view) == 1 && ended(view.summary.state))
        .await;
    (session, follow)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restore_puts_the_files_back_unstaged_after_a_backup() {
    let world = World::new(fake(50.0), None).await;
    let worktree = worktree(&world).await;
    let head = git_out(&worktree, &["rev-parse", "HEAD"]);
    let (session, mut follow) = first_turn(&world, "turn one").await;
    // Turn 1's work: a tracked file changed, an untracked one made.
    fs::write(worktree.join("README.md"), "turn one\n").unwrap();
    fs::write(worktree.join("b.txt"), "b\n").unwrap();
    turn(&world, &mut follow, session, "turn two\nmore", 2).await;
    let checkpoint = taken(&follow.view)[1].unwrap();
    // Turn 2's work.
    fs::remove_file(worktree.join("b.txt")).unwrap();
    fs::write(worktree.join("README.md"), "turn two\n").unwrap();
    fs::create_dir_all(worktree.join("new/deep")).unwrap();
    fs::write(worktree.join("new/deep/c.txt"), "c\n").unwrap();

    let listed = world
        .client
        .list_checkpoints(world.workspace, None)
        .await
        .unwrap();
    let preview = world
        .client
        .preview_checkpoint(world.workspace, checkpoint)
        .await
        .unwrap();
    let restored = world
        .client
        .restore_checkpoint(world.workspace, checkpoint, false)
        .await
        .unwrap();

    assert_eq!(listed.len(), 2, "{listed:?}");
    assert_eq!(listed[0].turn, checkpoint, "newest first");
    assert_eq!(listed[0].session, Some(session));
    assert_eq!(listed[0].prompt, "turn two");
    assert_eq!(listed[0].files, Some(3));
    let mut files: Vec<_> = preview
        .files
        .iter()
        .map(|file| (file.path.as_str(), file.status.clone()))
        .collect();
    files.sort_by_key(|(path, _)| *path);
    assert_eq!(
        files,
        [
            ("README.md", FileStatus::Modified),
            ("b.txt", FileStatus::Deleted),
            ("new/deep/c.txt", FileStatus::Added),
        ]
    );
    assert_eq!(preview.commits_since, 0);
    assert_eq!((restored.files, restored.branched), (3, None));
    assert_eq!(
        fs::read_to_string(worktree.join("README.md")).unwrap(),
        "turn one\n"
    );
    assert_eq!(fs::read_to_string(worktree.join("b.txt")).unwrap(), "b\n");
    assert!(!worktree.join("new").exists(), "the empty folders stayed");
    assert!(
        git_ok(&worktree, &["diff", "--cached", "--quiet"]),
        "something was staged"
    );
    assert_eq!(git_out(&worktree, &["rev-parse", "HEAD"]), head);
    assert_eq!(git_out(&worktree, &["diff", "--name-only"]), "README.md");
    assert_eq!(
        git_out(&worktree, &["ls-files", "--others", "--exclude-standard"]),
        "b.txt"
    );
    let backup = ref_name(world.workspace, restored.backup);
    assert_eq!(
        git_out(&worktree, &["show", &format!("{backup}:new/deep/c.txt")]),
        "c"
    );
    follow
        .until(|view| {
            view.entries.iter().any(|entry| {
                entry.kind
                    == EntryKind::Notice {
                        notice: SessionNotice::CheckpointRestored { turn: checkpoint },
                        detail: None,
                    }
            })
        })
        .await;
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restore_backs_up_a_file_ignored_since_the_checkpoint() {
    let world = World::new(fake(50.0), None).await;
    let worktree = worktree(&world).await;
    let (session, mut follow) = first_turn(&world, "turn one").await;
    fs::write(worktree.join("notes.txt"), "checkpointed\n").unwrap();
    turn(&world, &mut follow, session, "turn two", 2).await;
    let checkpoint = taken(&follow.view)[1].unwrap();
    fs::write(worktree.join(".gitignore"), "notes.txt\n").unwrap();
    fs::write(worktree.join("notes.txt"), "edited since\n").unwrap();

    let restored = world
        .client
        .restore_checkpoint(world.workspace, checkpoint, false)
        .await
        .unwrap();

    let notes = fs::read_to_string(worktree.join("notes.txt")).unwrap();
    assert_eq!(notes, "checkpointed\n");
    let backup = ref_name(world.workspace, restored.backup);
    let kept = git_out(&worktree, &["show", &format!("{backup}:notes.txt")]);
    assert_eq!(kept, "edited since");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restore_leaves_a_repository_made_since_the_checkpoint() {
    let world = World::new(fake(50.0), None).await;
    let worktree = worktree(&world).await;
    let (session, mut follow) = first_turn(&world, "turn one").await;
    fs::write(worktree.join("tool"), "a file at the checkpoint\n").unwrap();
    let readme = fs::read_to_string(worktree.join("README.md")).unwrap();
    turn(&world, &mut follow, session, "turn two", 2).await;
    let checkpoint = taken(&follow.view)[1].unwrap();
    fs::write(worktree.join("README.md"), "turn two\n").unwrap();
    fs::remove_file(worktree.join("tool")).unwrap();
    for name in ["vendored", "tool"] {
        git(&worktree, &["init", "--quiet", name]);
        let nested = worktree.join(name);
        fs::write(nested.join("own.txt"), "own\n").unwrap();
        git(&nested, &["add", "."]);
        git(&nested, &["commit", "--quiet", "-m", "nested"]);
    }
    let staged = worktree.join("staged");
    fs::create_dir(&staged).unwrap();
    fs::write(staged.join("own.txt"), "own\n").unwrap();
    git(&worktree, &["add", "staged/own.txt"]);
    git(&worktree, &["init", "--quiet", "staged"]);
    git(&staged, &["add", "."]);
    git(&staged, &["commit", "--quiet", "-m", "nested"]);

    let restored = world
        .client
        .restore_checkpoint(world.workspace, checkpoint, false)
        .await;

    restored.unwrap();
    assert!(staged.join("own.txt").is_file());
    assert_eq!(
        fs::read_to_string(worktree.join("README.md")).unwrap(),
        readme
    );
    for name in ["vendored", "tool"] {
        assert!(git_ok(
            &worktree.join(name),
            &["rev-parse", "--verify", "HEAD"]
        ));
        assert!(worktree.join(name).join(".git").is_dir());
        assert!(worktree.join(name).join("own.txt").is_file());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn restoring_a_checkpoint_with_branch_opens_a_session_last_after_a_move() {
    let world = World::new(
        FakeConfig {
            branches: true,
            ..fake(50.0)
        },
        None,
    )
    .await;
    let (parent, follow) = first_turn(&world, "turn one").await;
    let checkpoint = taken(&follow.view)[0].unwrap();
    let (peer, _) = first_turn(&world, "another session").await;
    let moved = world.client.move_session(parent, None).await.unwrap();

    let restored = world
        .client
        .restore_checkpoint(world.workspace, checkpoint, true)
        .await
        .unwrap();
    let branch = restored
        .branched
        .expect("restoring with a branch should open it");
    let summaries = world.client.subscribe_workspaces().await.unwrap();
    let mut tabs: Vec<_> = summaries
        .sessions()
        .iter()
        .filter(|tab| tab.workspace == world.workspace)
        .collect();
    tabs.sort_by(|a, b| (&a.rank, a.id).cmp(&(&b.rank, b.id)));
    assert_eq!(
        tabs.iter().map(|tab| tab.id).collect::<Vec<_>>(),
        [peer, parent, branch.id]
    );
    assert!(branch.rank > moved.rank);
    drop(summaries);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_checkpoint_leaves_the_users_index_signing_and_hooks_alone() {
    let world = World::new(fake(50.0), None).await;
    let worktree = worktree(&world).await;
    // The first message names the Workspace, which renames its branch.
    let (session, mut follow) = first_turn(&world, "go").await;
    let git_dir = PathBuf::from(git_out(&worktree, &["rev-parse", "--absolute-git-dir"]));
    let common = PathBuf::from(git_out(
        &worktree,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    ));
    fs::write(worktree.join("README.md"), "staged\n").unwrap();
    git(&worktree, &["add", "README.md"]);
    fs::write(worktree.join("README.md"), "staged, then more\n").unwrap();
    git(&worktree, &["config", "commit.gpgSign", "true"]);
    git(&worktree, &["config", "gpg.program", "/nonexistent/gpg"]);
    let marker = world.fixture.temp.path().join("hook-ran");
    let hook = common.join("hooks/reference-transaction");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, format!("#!/bin/sh\ntouch '{}'\n", marker.display())).unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let index = fs::read(git_dir.join("index")).unwrap();

    turn(&world, &mut follow, session, "again", 2).await;

    let checkpoint = taken(&follow.view)[1].expect("a checkpoint");
    let name = ref_name(world.workspace, checkpoint);
    assert_eq!(
        fs::read(git_dir.join("index")).unwrap(),
        index,
        "the index changed"
    );
    assert_eq!(
        git_out(&worktree, &["show", &format!("{name}:README.md")]),
        "staged, then more"
    );
    assert!(
        !git_out(&worktree, &["cat-file", "commit", &name]).contains("gpgsig"),
        "it was signed"
    );
    assert!(!marker.exists(), "the reference-transaction hook ran");
    let leftovers: Vec<_> = fs::read_dir(&git_dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("ensemblr-ckpt-"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restore_is_refused_while_a_turn_runs() {
    let world = World::new(fake(50.0), None).await;
    let session = world.open("long", "work").await.id;
    let mut follow = world.follow(session).await;
    follow
        .until(|view| taken(view).first().copied().flatten().is_some())
        .await;
    let checkpoint = taken(&follow.view)[0].unwrap();

    let refused = world
        .client
        .restore_checkpoint(world.workspace, checkpoint, false)
        .await;

    assert!(
        matches!(
            refused,
            Err(ClientError::Daemon(Failure::Agent(
                AgentFailure::TurnsRunning { running: 1 }
            )))
        ),
        "{refused:?}"
    );
    world.client.interrupt_session(session).await.unwrap();
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn pruning_keeps_the_newest_200_and_leaves_unknown_ids_alone() {
    let world = World::new(fake(50.0), None).await;
    let worktree = worktree(&world).await;
    let head = git_out(&worktree, &["rev-parse", "HEAD"]);
    let own = format!("refs/ensemblr/checkpoints/{}/", world.workspace);
    for _ in 0..220 {
        let name = format!("{own}{}", uuid::Uuid::now_v7());
        git(&worktree, &["update-ref", &name, &head]);
    }
    let theirs = [
        "refs/ensemblr/checkpoints/workspace-7/turn-3".to_owned(),
        format!(
            "refs/ensemblr/checkpoints/{}/{}",
            uuid::Uuid::now_v7(),
            uuid::Uuid::now_v7()
        ),
    ];
    for name in &theirs {
        git(&worktree, &["update-ref", name, &head]);
    }

    let (_, mut follow) = first_turn(&world, "go").await;
    follow
        .until(|view| taken(view).first().copied().flatten().is_some())
        .await;

    let newest = ref_name(world.workspace, taken(&follow.view)[0].unwrap());
    let count = |prefix: &str| {
        git_out(&worktree, &["for-each-ref", "--format=%(refname)", prefix])
            .lines()
            .count()
    };
    eventually(async || (count(&own) == KEEP).then_some(())).await;
    assert!(git_ok(&worktree, &["rev-parse", "--verify", &newest]));
    for name in &theirs {
        assert!(
            git_ok(&worktree, &["rev-parse", "--verify", name]),
            "{name} went"
        );
    }
    world.shutdown().await;
}

/// Every file under `top` but `skip`, with its size and modification time.
fn files(top: &Path, skip: &[PathBuf]) -> Vec<(PathBuf, u64, std::time::SystemTime)> {
    let mut found = Vec::new();
    let mut dirs = vec![top.to_owned()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if skip.iter().any(|skip| path.starts_with(skip)) {
                continue;
            }
            let metadata = fs::symlink_metadata(&path).unwrap();
            if metadata.is_dir() {
                dirs.push(path);
            } else {
                found.push((path, metadata.len(), metadata.modified().unwrap()));
            }
        }
    }
    found.sort();
    found
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_outside_the_worktree_and_git_changes_under_a_watched_home() {
    let fixture = Fixture::new();
    let top = fixture.temp.path().to_owned();
    let home = top.join("home");
    fs::create_dir_all(&home).unwrap();
    let mut config = fixture.config();
    config.fake = Some(fake(50.0));
    config.git_env.push(("HOME".into(), home.clone().into()));
    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "checkpoint test")
        .await
        .unwrap();
    let project = client.add_project(&fixture.root).await.unwrap().id;
    let created = client
        .create_workspace(new_workspace(project, SourceRequest::DefaultBranch))
        .await
        .unwrap()
        .summary;
    let worktree = fixture.worktree(&created);
    // The daemon's own files, the worktree, and the checkout's git
    // directory, which holds the refs, may change; nothing else.
    let places = &fixture.places;
    let skip = [
        places.data_dir.clone(),
        places.config_dir.clone(),
        places.socket.parent().unwrap().to_owned(),
        worktree.clone(),
        fixture.root.join(".git"),
        // The fake gh's and the setup script's own logs.
        fixture.gh.clone(),
        fixture.setup_log.clone(),
        fixture.env_dump.clone(),
    ];
    let before = files(&top, &skip);
    let new = NewSession {
        prompt_id: None,
        id: None,
        workspace: created.id,
        model: Some("fake/hello".to_owned()),
        thinking: None,
        prompt: Some(Message::text("one")),
        modes: None,
        linked: Vec::new(),
        worktree: None,
    };
    let session = client.open_session(new).await.unwrap().id;
    let subscription = client.subscribe_session(session).await.unwrap();
    let view = subscription.view().clone();
    let mut follow = Follow { subscription, view };
    follow
        .until(|view| answers(view) == 1 && ended(view.summary.state))
        .await;
    fs::write(worktree.join("README.md"), "changed\n").unwrap();
    client
        .send(session, Message::text("two"), SendHow::Auto)
        .await
        .unwrap();
    follow
        .until(|view| answers(view) == 2 && ended(view.summary.state))
        .await;
    let checkpoint = taken(&follow.view)[0].unwrap();

    client
        .restore_checkpoint(created.id, checkpoint, false)
        .await
        .unwrap();

    assert_eq!(files(&top, &skip), before);
    assert_eq!(fs::read_dir(&home).unwrap().count(), 0, "git wrote in HOME");
    assert_eq!(
        fs::read_to_string(worktree.join("README.md")).unwrap(),
        "demo\n"
    );
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turn_in_a_child_worktree_takes_no_checkpoint() {
    let world = World::new(fake(1000.0), None).await;
    let child = world
        .client
        .cut_worktree(world.workspace, "feature".to_owned())
        .await
        .unwrap()
        .summary;
    let session = world
        .client
        .open_session(NewSession {
            id: None,
            workspace: world.workspace,
            model: Some("fake/hello".to_owned()),
            thinking: None,
            prompt: Some(Message::text("hi")),
            prompt_id: None,
            modes: None,
            linked: Vec::new(),
            worktree: Some(child.id),
        })
        .await
        .unwrap()
        .id;
    let mut follow = world.follow(session).await;

    follow
        .until(|view| answers(view) == 1 && ended(view.summary.state))
        .await;

    assert_eq!(taken(&follow.view), vec![None]);
}

/// A command the Harness handles by itself may never reach the model, so it
/// mustn't use up the note.
#[tokio::test(flavor = "multi_thread")]
async fn a_restore_is_said_until_a_plain_turn_carried_it() {
    let journal = FakeJournal::default();
    let config = FakeConfig {
        journal: Some(journal.clone()),
        ..fake(50.0)
    };
    let world = World::new(config, None).await;
    let (session, mut follow) = first_turn(&world, "turn one").await;
    turn(&world, &mut follow, session, "turn two", 2).await;
    let checkpoint = taken(&follow.view)[1].unwrap();
    world
        .client
        .restore_checkpoint(world.workspace, checkpoint, false)
        .await
        .unwrap();

    turn(&world, &mut follow, session, "/compact", 3).await;
    turn(&world, &mut follow, session, "go on", 4).await;
    turn(&world, &mut follow, session, "and again", 5).await;

    let told: Vec<bool> = journal
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            FakeCall::Send { text, .. } => Some(text.contains("restored")),
            _ => None,
        })
        .collect();
    assert_eq!(told, [false, false, true, true, false]);
    world.shutdown().await;
}
