//! Linked directories (phase 11, Builder C): each problem a directory can
//! have is named; a chat keeps its set across sends and restarts; a
//! change mid-turn waits, then the Harness starts again, resumed, with the
//! new set before the next message.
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

use ensemblr_client::{AgentFailure, ClientError, Failure, NewSession, SessionView};
use ensemblr_core::followup::SendHow;
use ensemblr_core::links::{LinkProblem, MAX_LINKS};
use ensemblr_core::message::Message;
use ensemblr_core::permission::RefuseReason;
use ensemblr_core::timeline::{EntryKind, SessionNotice};
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal};
use support::sessions::{World, ended, fake};

/// The world's Workspace's worktree.
async fn worktree(world: &World) -> PathBuf {
    let summaries = world.client.subscribe_workspaces().await.unwrap();
    let summary = summaries
        .workspaces()
        .iter()
        .find(|summary| summary.id == world.workspace)
        .unwrap()
        .clone();
    world.fixture.worktree(&summary)
}

/// A directory outside the Workspace, made.
fn outside(world: &World, name: &str) -> PathBuf {
    let dir = world.fixture.temp.path().join("linked").join(name);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// The `linked` of each prompt in `view`, in order.
fn linked(view: &SessionView) -> Vec<Vec<PathBuf>> {
    view.entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::UserPrompt { linked, .. } => Some(linked.clone()),
            _ => None,
        })
        .collect()
}

fn reason(result: &Result<ensemblr_client::Linked, ClientError>) -> Option<LinkProblem> {
    match result {
        Err(ClientError::Daemon(Failure::Agent(AgentFailure::LinkedDirectoryInvalid {
            reason,
            ..
        }))) => Some(*reason),
        _ => None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn each_problem_a_directory_can_have_is_named() {
    let world = World::new(fake(50.0), None).await;
    let worktree = worktree(&world).await;
    let session = world.open("hello", "go").await.id;
    let file = world.fixture.temp.path().join("a-file");
    fs::write(&file, "x").unwrap();
    fs::create_dir_all(worktree.join("docs")).unwrap();
    let into_worktree = world.fixture.temp.path().join("to-worktree");
    std::os::unix::fs::symlink(&worktree, &into_worktree).unwrap();
    let set = async |dirs: Vec<PathBuf>| world.client.set_linked_directories(session, dirs).await;

    let cases = [
        (PathBuf::from("relative/dir"), LinkProblem::NotAbsolute),
        (PathBuf::from("/"), LinkProblem::Root),
        (worktree.join("docs"), LinkProblem::InsideWorkspace),
        (into_worktree.join("docs"), LinkProblem::InsideWorkspace),
        (world.fixture.temp.path().join("gone"), LinkProblem::Missing),
        (file, LinkProblem::NotDirectory),
    ];
    for (path, problem) in cases {
        assert_eq!(
            reason(&set(vec![path.clone()]).await),
            Some(problem),
            "{path:?}"
        );
    }
    let many: Vec<PathBuf> = (0..=MAX_LINKS)
        .map(|n| outside(&world, &format!("d{n}")))
        .collect();
    let too_many = set(many).await;
    assert!(
        matches!(
            too_many,
            Err(ClientError::Daemon(Failure::Agent(
                AgentFailure::TooManyLinkedDirectories { limit: 16 }
            )))
        ),
        "{too_many:?}"
    );
    let sibling = outside(&world, "sibling");
    let linked = set(vec![sibling.join("."), sibling.clone()]).await.unwrap();
    assert_eq!(
        (linked.dirs, linked.pending),
        (vec![sibling.clone()], false)
    );
    assert_eq!(world.client.linked_recents().await.unwrap(), [sibling]);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_chat_opens_with_its_links_and_keeps_them_across_a_restart() {
    let mut world = World::new(fake(50.0), None).await;
    let sibling = outside(&world, "sibling");
    let new = NewSession {
        prompt_id: None,
        id: None,
        workspace: world.workspace,
        model: Some("fake/hello".to_owned()),
        thinking: None,
        prompt: Some(Message::text("read the sibling")),
        modes: None,
        linked: vec![sibling.clone()],
        worktree: None,
    };
    let session = world.client.open_session(new).await.unwrap().id;
    let mut follow = world.follow(session).await;
    follow
        .until(|view| !linked(view).is_empty() && ended(view.summary.state))
        .await;
    assert_eq!(linked(&follow.view), [vec![sibling.clone()]]);
    assert_eq!(follow.view.detail.linked, std::slice::from_ref(&sibling));
    drop(follow);

    world.restart(None).await;

    let follow = world.follow(session).await;
    assert_eq!(follow.view.detail.linked, std::slice::from_ref(&sibling));
    assert_eq!(world.client.linked_recents().await.unwrap(), [sibling]);
    let refused = world
        .client
        .open_session(NewSession {
            prompt_id: None,
            id: None,
            workspace: world.workspace,
            model: Some("fake/hello".to_owned()),
            thinking: None,
            prompt: None,
            modes: None,
            linked: vec![PathBuf::from("nope")],
            worktree: None,
        })
        .await;
    assert!(
        matches!(
            refused,
            Err(ClientError::Daemon(Failure::Agent(
                AgentFailure::LinkedDirectoryInvalid {
                    reason: LinkProblem::NotAbsolute,
                    ..
                }
            )))
        ),
        "{refused:?}"
    );
    world.shutdown().await;
}

/// The starts and sends the fake was asked for, as `start` and `send`.
fn starts_and_sends(journal: &FakeJournal) -> Vec<&'static str> {
    journal
        .calls()
        .iter()
        .filter_map(|call| match call {
            FakeCall::Start(_) => Some("start"),
            FakeCall::Send { .. } => Some("send"),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_mid_turn_waits_then_resumes_the_harness_before_the_next_send() {
    let journal = FakeJournal::default();
    let config = FakeConfig {
        journal: Some(journal.clone()),
        ..fake(50.0)
    };
    let world = World::new(config, None).await;
    let sibling = outside(&world, "sibling");
    let session = world.open("long", "work").await.id;
    let mut follow = world.follow(session).await;
    follow.until(|view| !linked(view).is_empty()).await;

    let linked_now = world
        .client
        .set_linked_directories(session, vec![sibling.clone()])
        .await
        .unwrap();
    follow.until(|view| view.detail.links_pending).await;
    world.client.interrupt_session(session).await.unwrap();
    follow.until(|view| ended(view.summary.state)).await;
    assert_eq!(starts_and_sends(&journal), ["start", "send"]);
    world
        .client
        .send(session, Message::text("again"), SendHow::Auto)
        .await
        .unwrap();
    follow.until(|view| linked(view).len() == 2).await;

    assert!(linked_now.pending);
    assert_eq!(
        starts_and_sends(&journal),
        ["start", "send", "start", "send"]
    );
    assert_eq!(linked(&follow.view), [Vec::new(), vec![sibling]]);
    assert!(!follow.view.detail.links_pending);
    let applied = follow.view.entries.iter().position(|entry| {
        entry.kind
            == EntryKind::Notice {
                notice: SessionNotice::LinkedDirectoriesApplied,
                detail: None,
            }
    });
    let second_prompt = follow
        .view
        .entries
        .iter()
        .rposition(|entry| matches!(entry.kind, EntryKind::UserPrompt { .. }));
    assert!(
        applied.is_some() && applied < second_prompt,
        "{:#?}",
        follow.view.entries
    );
    world.client.interrupt_session(session).await.unwrap();
    world.shutdown().await;
}

/// A script that writes `path` through the file tool, asking first.
fn writes(path: &Path) -> ensemblr_fake_harness::Script {
    let step = serde_json::json!({
        "step": "tool",
        "name": "Write",
        "input": { "file_path": path, "content": "x" },
        "result": "ok",
        "permission": { "wait_ms": 30_000_000, "on_timeout": "deny" },
    });
    ensemblr_fake_harness::Script::parse(Path::new("write-linked.jsonl"), &step.to_string())
        .unwrap()
}

/// Why the first refused call in `view` was refused.
fn refused(view: &SessionView) -> Option<RefuseReason> {
    view.entries.iter().find_map(|entry| match &entry.kind {
        EntryKind::ToolRefused { reason, .. } => Some(*reason),
        _ => None,
    })
}

/// Restarts `world`'s fake with one `write-<name>` script per target.
async fn with_writes(world: &mut World, targets: &[(&str, PathBuf)]) {
    let mut config = fake(50.0);
    let mut scripts = (*config.scripts).clone();
    for (name, target) in targets {
        scripts.insert(format!("write-{name}"), writes(target));
    }
    config.scripts = std::sync::Arc::new(scripts);
    world.restart(Some(config)).await;
}

/// Opens a chat linked to `sibling` that runs `write-<name>`, and answers
/// why its write was refused.
async fn refusal(world: &World, name: &str, sibling: &Path) -> RefuseReason {
    let new = NewSession {
        prompt_id: None,
        id: None,
        workspace: world.workspace,
        model: Some(format!("fake/write-{name}")),
        thinking: None,
        prompt: Some(Message::text("write it")),
        modes: None,
        linked: vec![sibling.to_owned()],
        worktree: None,
    };
    let session = world.client.open_session(new).await.unwrap().id;
    let mut follow = world.follow(session).await;
    follow.until(|view| refused(view).is_some()).await;
    refused(&follow.view).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_write_under_a_linked_directory_is_refused_in_workspace_trusted() {
    let mut world = World::new(fake(50.0), None).await;
    let sibling = outside(&world, "sibling");
    with_writes(&mut world, &[("linked", sibling.join("x.txt"))]).await;

    let reason = refusal(&world, "linked", &sibling).await;

    assert_eq!(reason, RefuseReason::LinkedDirectory);
    assert!(!sibling.join("x.txt").exists());
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_write_reaching_a_linked_directory_by_another_path_is_refused_not_asked() {
    let mut world = World::new(fake(50.0), None).await;
    let worktree = worktree(&world).await;
    let sibling = outside(&world, "sibling");
    std::os::unix::fs::symlink(&sibling, worktree.join("through")).unwrap();
    let real = fs::canonicalize(&sibling).unwrap().join("dir-alias");
    fs::create_dir_all(sibling.join("dir-alias")).unwrap();
    std::os::unix::fs::symlink(
        sibling.join("dir-alias"),
        world.fixture.temp.path().join("alias"),
    )
    .unwrap();
    with_writes(
        &mut world,
        &[
            ("through-link", worktree.join("through/x.txt")),
            ("real-path", real.join("y.txt")),
        ],
    )
    .await;

    let through = refusal(&world, "through-link", &sibling).await;
    let aliased = refusal(
        &world,
        "real-path",
        &world.fixture.temp.path().join("alias"),
    )
    .await;

    assert_eq!(through, RefuseReason::LinkedDirectory);
    assert_eq!(aliased, RefuseReason::LinkedDirectory);
    assert!(!sibling.join("x.txt").exists());
    assert!(!real.join("y.txt").exists());
    world.shutdown().await;
}
