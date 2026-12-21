//! `start_conversation`'s `worktree` and `worktreeName` (ADR 0206): what an
//! Orchestrator may pass, what a sub-agent may not, and where what a
//! sub-agent starts opens. The cut's git work is `workspaces::children`'s.

use ensemblr_control::{Code, Op, OpArgs};
use ensemblr_core::bundle::GitOid;
use ensemblr_core::control::{Delegation, Lineage, SpawnKind};
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::worktree::{WorktreeEvent, WorktreeName};
use ensemblr_core::{BranchName, HarnessId, SessionId, WorktreeId};
use ensemblr_event::Subject;
use ensemblr_protocol::Failure;
use serde_json::{Value, json};

use super::{World, code, world};
use crate::control::ops::conversation::scope::Caller;
use crate::control::ops::conversation::spawn::place;
use crate::sessions::{self, Opened};
use crate::workspaces::children;

/// A live child recorded in the log only: no folder or branch behind it.
fn child(world: &World, name: &str) -> WorktreeId {
    let worktree = WorktreeId::from_uuid(uuid::Uuid::now_v7());
    let event = WorkspaceEvent::Worktree(WorktreeEvent::Cut {
        worktree,
        name: WorktreeName::new(name).unwrap(),
        slug: name.to_owned(),
        branch: BranchName::new(format!("ws--{name}")).unwrap(),
        fork: GitOid::parse(&"b".repeat(40)).unwrap(),
        cut_by: None,
    });
    crate::workspaces::record(&world.shared, world.workspace, &event, |_| Ok(())).unwrap();
    worktree
}

/// A Manager of `root` recorded as working in `worktree`.
fn manager_in(world: &World, root: SessionId, worktree: WorktreeId) -> SessionId {
    let session = SessionId::from_uuid(uuid::Uuid::now_v7());
    let lineage = Lineage {
        parent: Some(root),
        root: Some(root),
        depth: 1,
        delegation: Delegation::Ensemblr,
        spawn: Some(SpawnKind::Child),
        automation: None,
    };
    let event = WorkspaceEvent::SessionOpened {
        session,
        harness: HarnessId::Fake,
        model: None,
        thinking: None,
        harness_session: None,
        branch_of: None,
        modes: SessionModes::default(),
        lineage,
        worktree: Some(worktree),
    };
    crate::workspaces::record(&world.shared, world.workspace, &event, |_| Ok(())).unwrap();
    session
}

async fn start(world: &World, caller: SessionId, extra: Value) -> ensemblr_control::Reply {
    let mut args = json!({ "prompt": "Work on it.", "model": "fake/hello" });
    args.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    world
        .call(&world.origin(caller), Op::StartConversation, args)
        .await
}

#[tokio::test]
async fn a_new_worktree_needs_a_name() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;

    for extra in [
        json!({ "worktree": "new" }),
        json!({ "worktree": "new", "worktreeName": "  " }),
        json!({ "worktreeName": "parser" }),
        json!({ "worktree": "not-an-id" }),
    ] {
        let reply = start(&world, root, extra.clone()).await;

        assert_eq!(code(&reply), Some(Code::InvalidArgs), "{extra}: {reply:?}");
    }
}

#[tokio::test]
async fn a_worktree_that_isnt_live_is_not_found() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let unknown = WorktreeId::from_uuid(uuid::Uuid::now_v7());

    let reply = start(&world, root, json!({ "worktree": unknown.to_string() })).await;

    assert_eq!(code(&reply), Some(Code::NotFound), "{reply:?}");
}

#[tokio::test]
async fn a_sub_agent_may_not_pass_a_worktree() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let manager = world.child(root, "fake/hello").await;
    let parser = child(&world, "parser");

    for extra in [
        json!({ "worktree": "new", "worktreeName": "docs" }),
        json!({ "worktree": parser.to_string() }),
    ] {
        let reply = start(&world, manager, extra.clone()).await;

        assert_eq!(code(&reply), Some(Code::DeniedScope), "{extra}: {reply:?}");
    }
}

#[tokio::test]
async fn a_leaf_opens_where_its_manager_works() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let parser = child(&world, "parser");
    let manager = manager_in(&world, root, parser);
    let origin = world.origin(manager);
    let caller = Caller::of(&world.shared, &origin).unwrap();
    let OpArgs::Conversation(ensemblr_control::args::conversation::Args::StartConversation(args)) =
        ensemblr_control::args::parse(
            Op::StartConversation,
            json!({ "prompt": "Check it.", "model": "fake/hello" }),
        )
        .unwrap()
    else {
        panic!("start_conversation's arguments don't parse");
    };

    let placed = place(&world.shared, &origin, &caller, world.workspace, &args)
        .await
        .unwrap();

    assert_eq!(placed.worktree, Some(parser));
    assert!(placed.cut.is_none());
}

#[tokio::test]
async fn an_empty_tab_opens_where_its_opener_works() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let parser = child(&world, "parser");
    let manager = manager_in(&world, root, parser);

    let tab = world
        .call(
            &world.origin(manager),
            Op::SpawnChatTab,
            json!({ "title": "Notes" }),
        )
        .await
        .unwrap();

    let opened: SessionId = tab["chatTabId"].as_str().unwrap().parse().unwrap();
    assert_eq!(world.record(opened).worktree, Some(parser));
}

#[tokio::test]
async fn a_session_opens_in_no_child_that_isnt_live() {
    let world = world().await;
    let unknown = WorktreeId::from_uuid(uuid::Uuid::now_v7());
    let new = ensemblr_protocol::NewSession {
        prompt_id: None,
        id: None,
        workspace: world.workspace,
        model: Some("fake/hello".to_owned()),
        thinking: None,
        prompt: None,
        modes: None,
        linked: Vec::new(),
        worktree: Some(unknown),
    };

    let started =
        crate::ops::handle(&world.shared, ensemblr_protocol::Request::StartSession(new)).await;

    assert!(
        matches!(started, Err(Failure::WorktreeNotFound)),
        "{started:?}"
    );
}

#[tokio::test]
async fn a_deferred_open_waiting_for_tab_order_refuses_a_discarded_child() {
    let world = world().await;
    world.root("fake/hello", None, None).await;
    let child = children::cut(
        &world.shared,
        world.workspace,
        WorktreeName::new("parser").unwrap(),
        None,
    )
    .await
    .unwrap()
    .summary
    .id;
    let session = SessionId::from_uuid(uuid::Uuid::now_v7());
    let held = world.shared.sessions.tab_order(world.workspace).await;
    let mut opening = Box::pin(sessions::open(
        &world.shared,
        Opened {
            id: Some(session),
            workspace: world.workspace,
            model: Some("fake/hello".to_owned()),
            harness: None,
            thinking: None,
            modes: SessionModes::OFF,
            linked: Vec::new(),
            worktree: Some(child),
            lineage: Lineage::ROOT,
            name: None,
            prompt: None,
            prompt_id: None,
            start: false,
            started_by: None,
            brief: None,
        },
    ));
    std::future::poll_fn(|cx| {
        use std::future::Future as _;
        assert!(opening.as_mut().poll(cx).is_pending());
        std::task::Poll::Ready(())
    })
    .await;
    children::discard(&world.shared, world.workspace, child)
        .await
        .unwrap();
    drop(held);

    let refused = opening.await;
    assert!(
        matches!(refused, Err(Failure::WorktreeNotFound)),
        "{refused:?}"
    );
    assert!(matches!(
        sessions::recorded(&world.shared, session),
        Err(Failure::UnknownSession { .. })
    ));
    assert!(world.shared.live.hub.session(session).is_none());
    let events = world
        .shared
        .state
        .store()
        .subject_events(Subject {
            kind: ensemblr_core::events::WORKSPACE,
            id: world.workspace.uuid(),
        })
        .unwrap();
    assert!(!events.iter().any(|event| matches!(
        serde_json::from_str::<WorkspaceEvent>(&event.payload).unwrap(),
        WorkspaceEvent::SessionOpened { session: opened, .. }
        | WorkspaceEvent::SessionMoved { session: opened, .. } if opened == session
    )));
    world.close();
}

#[tokio::test]
async fn a_summary_saved_from_a_child_answers_an_absolute_path() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let parser = child(&world, "parser");
    let manager = manager_in(&world, root, parser);
    let args = json!({ "title": "Parser", "summary": "Done." });

    let in_child = world
        .call(&world.origin(manager), Op::SetSummary, args.clone())
        .await
        .unwrap();
    let in_root = world
        .call(&world.origin(root), Op::SetSummary, args)
        .await
        .unwrap();

    let path = |answer: &Value| std::path::PathBuf::from(answer["path"].as_str().unwrap());
    assert!(path(&in_child).is_absolute(), "{in_child}");
    assert!(!path(&in_root).is_absolute(), "{in_root}");
}

/// The `[<mark>]` a setup script wrote to `mark.txt` in the child `folder`,
/// once it has run; fails the test after 20 s.
async fn recorded_mark(folder: &std::path::Path) -> String {
    let file = folder.join("mark.txt");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        if let Ok(text) = std::fs::read_to_string(&file)
            && text.ends_with(']')
        {
            return text;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the setup script never wrote {}",
            file.display()
        );
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn a_childs_setup_carries_the_mark_of_the_session_that_cut_it() {
    let world = world().await;
    let scripts = ensemblr_core::settings::Scripts {
        setup: Some("printf '[%s]' \"$ENSEMBLR_AGENT\" > mark.txt".to_owned()),
        ..ensemblr_core::settings::Scripts::default()
    };
    crate::settings::write_scripts(&world.shared, world.workspace, &scripts)
        .await
        .unwrap();
    let session = SessionId::from_uuid(uuid::Uuid::now_v7());
    let cut = |name: &'static str, by| {
        children::cut(
            &world.shared,
            world.workspace,
            WorktreeName::new(name).unwrap(),
            by,
        )
    };

    let by_session = cut("parser", Some(session)).await.unwrap().path;
    let by_user = cut("lexer", None).await.unwrap().path;

    let marked = recorded_mark(&by_session).await;
    assert!(
        marked.starts_with(&format!("[session:{session}@")),
        "{marked}"
    );
    assert_eq!(recorded_mark(&by_user).await, "[]");
}
