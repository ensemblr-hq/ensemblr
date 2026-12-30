//! The conversation ops on the fake Harness, called as the dispatcher
//! calls them once the policy, the scope and the budgets passed (the
//! server and the dispatcher are Builders A's and B's): a root spawns,
//! waits, follows up and closes; signals and steers end waits; stopping
//! cascades; scope refuses deadlocks; reviews; the questionnaire; plans;
//! the reads and records.

use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ensemblr_control::{Code, Op, OpArgs, Origin, OriginKind, Reply};
use ensemblr_core::control::{Lineage, SpawnKind};
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::followup::SendHow;
use ensemblr_core::message::Message;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::timeline::EntryKind;
use ensemblr_core::{HarnessId, SessionId, SessionRecord, WorkspaceId};
use ensemblr_event::Subject;
use ensemblr_fake_harness::{FakeConfig, Script};
use ensemblr_policy::Spelling;
use ensemblr_protocol::{Failure, NewSession, QuestionAnswer, QuestionReply, Request, Response};
use serde_json::{Value, json};
use tokio::time::{sleep, timeout};

use crate::config::Config;
use crate::control::ops::workspace::tests::fixture::{self, Fixture};
use crate::shared::Shared;
use crate::{ops, sessions, workspaces};

mod activity;
mod automation;
mod concierge_outcome;
mod concierge_restart;
mod concierge_steer;
mod delegation;
mod empty_tab_claim;
mod wait_redaction;
mod worktree;

const PATIENCE: Duration = Duration::from_secs(30);

/// How much faster than real time the fake plays: `long`'s pause lasts a
/// minute.
const RATE: f64 = 10.0;

const SCRIPTS: [(&str, &str); 4] = [
    ("hello", r#"{"step":"text","literal":"Hello."}"#),
    (
        "unstartable",
        "{\"step\":\"script\",\"name\":\"unstartable\",\"version\":1,\"start_failure\":{\"cause\":\"unready\",\"exit\":9,\"stderr\":\"No start\"},\"resume_failure\":{\"cause\":\"not_found\",\"stderr\":\"No start\"}}\n{\"step\":\"text\",\"literal\":\"Never.\"}",
    ),
    (
        "long",
        "{\"step\":\"text\",\"literal\":\"Working.\"}\n{\"step\":\"pause\",\"ms\":600000}\n{\"step\":\"text\",\"literal\":\"Done.\"}",
    ),
    (
        "control",
        r#"{"step":"tool","name":"mcp__ensemblr__ensemblr_get_workspace_status","input":{},"result":"ok","permission":{"wait_ms":30000000,"on_timeout":"deny"}}"#,
    ),
];

fn fake() -> FakeConfig {
    let scripts = SCRIPTS
        .iter()
        .map(|(name, text)| {
            let script = Script::parse(Path::new(&format!("{name}.jsonl")), text).unwrap();
            ((*name).to_owned(), script)
        })
        .collect();
    FakeConfig {
        rate: RATE,
        ..FakeConfig::new(scripts)
    }
}

/// The config of the shared fixture under `top`, with the stock fake Harness.
fn config(top: &Path) -> Config {
    Config {
        fake: Some(fake()),
        ..fixture::config(top)
    }
}

/// A daemon's state on the fake with one Workspace, in a temporary
/// directory: the control tests' fixture, whose fields it reads through.
struct World(Fixture);

impl Deref for World {
    type Target = Fixture;

    /// The fixture underneath.
    fn deref(&self) -> &Fixture {
        &self.0
    }
}

/// Opens the conversation fixture on the stock fake Harness.
async fn world() -> World {
    world_with_fake(fake()).await
}

/// Opens the conversation fixture on the `fake` Harness.
async fn world_with_fake(fake: FakeConfig) -> World {
    World(Fixture::with_config(|config| config.fake = Some(fake)).await)
}

impl World {
    /// A Session the user opens on `model`, with `modes`, sent `prompt`.
    async fn root(
        &self,
        model: &str,
        toggles: Option<SessionModes>,
        prompt: Option<&str>,
    ) -> SessionId {
        let new = NewSession {
            prompt_id: None,
            id: None,
            workspace: self.workspace,
            model: Some(model.to_owned()),
            thinking: None,
            prompt: prompt.map(Message::text),
            modes: toggles,
            linked: Vec::new(),
            worktree: None,
        };
        let started = ops::handle(&self.shared, Request::StartSession(new)).await;
        let Ok(Response::SessionStarted { summary }) = started else {
            panic!("{started:?}");
        };
        summary.id
    }

    fn record(&self, session: SessionId) -> SessionRecord {
        sessions::recorded(&self.shared, session).unwrap().1
    }

    /// The origin `session`'s Harness calls with, as its token stands for.
    fn origin(&self, session: SessionId) -> Origin {
        Origin {
            memory: ensemblr_control::audience::MemoryUse::Off,
            kind: OriginKind::Session {
                session,
                harness: HarnessId::Fake,
            },
            workspace: Some(self.workspace),
            lineage: self.record(session).lineage,
            has_chat_tab: true,
            spelling: Spelling::Mcp,
        }
    }

    async fn call(&self, origin: &Origin, op: Op, args: Value) -> Reply {
        call(Arc::clone(&self.shared), origin.clone(), op, args).await
    }

    /// Spawns a sub-agent of `parent` on `model`, sent `prompt`.
    async fn child(&self, parent: SessionId, model: &str) -> SessionId {
        let started = self
            .call(
                &self.origin(parent),
                Op::StartConversation,
                json!({ "prompt": "Work on it.", "model": model }),
            )
            .await
            .unwrap();
        id(&started["agentSessionId"])
    }

    async fn until(&self, what: &str, done: impl Fn(&Shared) -> bool) {
        let waited = timeout(PATIENCE, async {
            while !done(&self.shared) {
                sleep(Duration::from_millis(20)).await;
            }
        })
        .await;
        assert!(waited.is_ok(), "never: {what}");
    }

    /// Until `session`'s first turn has ended.
    async fn settled(&self, session: SessionId) {
        self.until("the turn ended", |shared| {
            let conversations = &shared.control.conversations;
            let inner = crate::state::lock(&conversations.inner);
            inner
                .turns
                .get(&session)
                .is_some_and(|turns| turns.ended >= 1 && !turns.open)
        })
        .await;
    }

    fn detail(&self, session: SessionId) -> ensemblr_protocol::SessionDetail {
        self.shared.live.hub.session(session).unwrap().detail()
    }

    fn worktree(&self) -> PathBuf {
        self.shared.state.records().workspaces[&self.workspace]
            .place
            .path
            .clone()
    }

    /// Until `session` has a questionnaire waiting, or, with `waiting` false,
    /// none.
    async fn until_asked(&self, session: SessionId, waiting: bool) {
        let what = if waiting {
            "the question shows"
        } else {
            "the question goes"
        };
        self.until(what, |shared| {
            let detail = shared.live.hub.session(session).unwrap().detail();
            detail.questions.is_empty() != waiting
        })
        .await;
    }

    /// Stops the daemon and removes its directory.
    fn close(self) {
        drop(self);
    }
}

/// The daemon state of `world` reopened, so every Session is stopped.
fn restarted(mut world: World) -> World {
    world.shared.close();
    world.0.shared = Shared::open(config(world.temp.path())).unwrap();
    world
}

/// A secret `value` that `world` redacts everywhere.
fn remember(world: &World, value: &str) {
    let secret = ensemblr_secrets::Secret::from(value.to_owned());
    world
        .shared
        .integrations
        .secrets
        .remember(world.workspace, &[("API_KEY".to_owned(), secret)]);
}

/// Parses `args` for `op` as the server does, then runs the handler.
async fn call(shared: Arc<Shared>, origin: Origin, op: Op, args: Value) -> Reply {
    let Ok(OpArgs::Conversation(args)) = ensemblr_control::args::parse(op, args) else {
        panic!("{op:?}'s arguments don't parse");
    };
    super::run(&shared, &origin, args).await
}

fn id(value: &Value) -> SessionId {
    value.as_str().unwrap().parse().unwrap()
}

fn code(reply: &Reply) -> Option<Code> {
    reply.as_ref().err().map(|envelope| envelope.code)
}

#[tokio::test]
async fn a_root_spawns_a_child_waits_for_its_report_follows_up_and_closes_it() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let me = world.origin(root);

    let started = world
        .call(
            &me,
            Op::StartConversation,
            json!({"prompt": "Say hello.", "title": "Greeter", "wait": true}),
        )
        .await
        .unwrap();

    assert_eq!(started["result"], "completed", "{started}");
    assert_eq!(started["report"], "Hello.");
    let child = id(&started["agentSessionId"]);
    let lineage = world.record(child).lineage;
    assert_eq!(
        (lineage.parent, lineage.root, lineage.depth, lineage.spawn),
        (Some(root), Some(root), 1, Some(SpawnKind::Child))
    );
    assert_eq!(world.record(child).name.as_deref(), Some("Greeter"));
    let waited = world
        .call(&me, Op::WaitForAgents, json!({"timeoutMs": 5000}))
        .await
        .unwrap();
    assert_eq!(waited["completed"][0]["agentSessionId"], child.to_string());
    assert_eq!(waited["agentSummary"]["agentSessionId"], child.to_string());
    assert_eq!(waited["agentSummary"]["settled"], 1);
    assert_eq!(waited["agentSummary"]["pending"], 0);
    assert!(waited.to_string().starts_with(r#"{"agentSummary":"#));
    assert_eq!(waited["completed"][0]["lastMessage"], "Hello.");
    assert_eq!(waited["completed"][0]["status"], "idle");
    assert_eq!(waited["timedOut"], false);
    let followed = world
        .call(
            &me,
            Op::SendFollowUp,
            json!({"agentSessionId": child.to_string(), "prompt": "Again.", "wait": true}),
        )
        .await
        .unwrap();
    assert_eq!(
        (&followed["delivered"], &followed["result"]),
        (&json!("started"), &json!("completed"))
    );
    let tabs = world.call(&me, Op::ListTabs, json!({})).await.unwrap();
    let row = tabs["tabs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["agentSessionId"] == child.to_string())
        .cloned()
        .unwrap();
    assert_eq!(
        (&row["subAgent"], &row["title"]),
        (&json!(true), &json!("Greeter"))
    );

    let closed = world
        .call(&me, Op::CloseTab, json!({"chatTabId": child.to_string()}))
        .await
        .unwrap();

    assert_eq!(closed["closed"], true);
    assert!(world.record(child).closed);
    let waited = world.call(&me, Op::WaitForAgents, json!({})).await.unwrap();
    assert_eq!(waited["completed"], json!([]));
    let reopened = world
        .call(
            &me,
            Op::SendFollowUp,
            json!({"agentSessionId": child.to_string(), "prompt": "Still there?"}),
        )
        .await
        .unwrap();
    assert_eq!(reopened["reopened"], true, "{reopened}");
    assert!(!world.record(child).closed, "its parent opened it again");
    world.close();
}

#[tokio::test]
async fn a_need_decision_signal_ends_a_wait_at_once() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let child = world.child(root, "fake/long").await;
    let waiting = tokio::spawn(call(
        Arc::clone(&world.shared),
        world.origin(root),
        Op::WaitForAgents,
        json!({"timeoutMs": 120_000}),
    ));

    let notified = world
        .call(
            &world.origin(child),
            Op::NotifyOrchestrator,
            json!({"reason": "need_decision", "message": "Which parser?"}),
        )
        .await
        .unwrap();

    assert_eq!(notified["notified"], true);
    let waited = timeout(PATIENCE, waiting).await.unwrap().unwrap().unwrap();
    assert_eq!(waited["timedOut"], false);
    let entry = &waited["completed"][0];
    assert_eq!(entry["signal"]["reason"], "need_decision");
    assert_eq!(entry["signal"]["message"], "Which parser?");
    assert_eq!(entry["status"], "running", "the child goes on working");
    let refused = world
        .call(
            &world.origin(root),
            Op::NotifyOrchestrator,
            json!({"reason": "done", "message": "x"}),
        )
        .await;
    assert_eq!(
        code(&refused),
        Some(Code::NotFound),
        "a root has nobody to notify"
    );
    world.close();
}

#[tokio::test]
async fn a_user_message_ends_a_wait_early_and_stops_nothing() {
    let world = world().await;
    let root = world.root("fake/long", None, Some("Plan the work.")).await;
    let child = world.child(root, "fake/long").await;
    let waiting = tokio::spawn(call(
        Arc::clone(&world.shared),
        world.origin(root),
        Op::WaitForAgents,
        json!({"timeoutMs": 120_000}),
    ));
    world
        .until("the wait waits", |shared| {
            crate::state::lock(&shared.control.conversations.inner)
                .steers
                .get(&root)
                .is_some_and(|steers| steers.waiting > 0)
        })
        .await;

    let sent = ops::handle(
        &world.shared,
        Request::SendMessage {
            prompt_id: None,
            session: root,
            message: Message::text("Stop and look at this."),
            how: SendHow::Steer,
        },
    )
    .await;

    assert!(sent.is_ok(), "{sent:?}");
    let waited = timeout(PATIENCE, waiting).await.unwrap().unwrap().unwrap();
    assert_eq!(waited["interrupted"], "user-message");
    assert_eq!(waited["pending"][0]["agentSessionId"], child.to_string());
    assert!(
        waited["note"]
            .as_str()
            .unwrap()
            .contains("mcp__ensemblr__ensemblr_wait_for_agents")
    );
    assert!(super::running(&world.shared, child), "the child runs on");
    world.close();
}

#[tokio::test]
async fn stopping_a_conversation_stops_every_sub_agent_below_it() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let manager = world.child(root, "fake/long").await;
    let leaf = world.child(manager, "fake/long").await;
    assert_eq!(world.record(leaf).lineage.depth, 2);
    assert_eq!(world.record(leaf).lineage.root, Some(root));
    world
        .until("both run", |shared| {
            super::running(shared, manager) && super::running(shared, leaf)
        })
        .await;

    ops::handle(&world.shared, Request::InterruptSession { session: root })
        .await
        .unwrap();

    world
        .until("both stopped", |shared| {
            !super::running(shared, manager) && !super::running(shared, leaf)
        })
        .await;
    world.close();
}

#[tokio::test]
async fn a_tab_move_succeeds_while_the_workspace_operation_lock_is_held() {
    let world = world().await;
    let first = world.root("fake/hello", None, None).await;
    let second = world.root("fake/hello", None, None).await;
    let operation = world.shared.state.workspace_lock(world.workspace).unwrap();

    let moved = sessions::tabs::move_session(&world.shared, first, None)
        .await
        .unwrap();

    assert_eq!(moved.id, first);
    assert!(moved.rank > world.record(second).rank);
    drop(operation);
    world.close();
}

/// Queues both requests behind the tab-order lock so their entry order
/// is known even though either Harness can finish starting first.
#[tokio::test]
async fn concurrent_opens_wait_and_get_distinct_append_ranks() {
    let world = world().await;
    let front = world.root("fake/hello", None, None).await;
    let back = world.root("fake/hello", None, None).await;
    let ranked = sessions::tabs::move_session(&world.shared, front, None)
        .await
        .unwrap();
    let earlier = SessionId::from_uuid(uuid::Uuid::from_u128(2));
    let later = SessionId::from_uuid(uuid::Uuid::from_u128(1));
    let request = |id| {
        Request::StartSession(NewSession {
            prompt_id: None,
            id: Some(id),
            workspace: world.workspace,
            model: Some("fake/hello".to_owned()),
            thinking: None,
            prompt: None,
            modes: None,
            linked: Vec::new(),
            worktree: None,
        })
    };
    let held = world.shared.sessions.tab_order(world.workspace).await;
    let mut first = Box::pin(ops::handle(&world.shared, request(earlier)));
    let mut second = Box::pin(ops::handle(&world.shared, request(later)));
    std::future::poll_fn(|cx| {
        use std::future::Future as _;
        assert!(first.as_mut().poll(cx).is_pending());
        assert!(second.as_mut().poll(cx).is_pending());
        std::task::Poll::Ready(())
    })
    .await;
    drop(held);

    let (
        Ok(Response::SessionStarted { summary: first }),
        Ok(Response::SessionStarted { summary: second }),
    ) = tokio::join!(first, second)
    else {
        panic!("both opens must succeed");
    };
    assert_eq!((first.id, second.id), (earlier, later));
    assert!(world.record(back).rank < ranked.rank && ranked.rank < first.rank);
    assert!(first.rank < second.rank);
    assert_eq!(world.record(earlier).rank, first.rank);
    assert_eq!(world.record(later).rank, second.rank);
    world.close();
}

/// Holds the start lock until both requests have reached the opening path.
#[tokio::test]
async fn duplicate_opens_keep_one_record_one_rank_and_the_first_feed() {
    let world = world().await;
    let first = world.root("fake/hello", None, None).await;
    let second = world.root("fake/hello", None, None).await;
    sessions::tabs::move_session(&world.shared, second, Some(first))
        .await
        .unwrap();

    let id = SessionId::from_uuid(uuid::Uuid::now_v7());
    let new = NewSession {
        prompt_id: None,
        id: Some(id),
        workspace: world.workspace,
        model: Some("fake/hello".to_owned()),
        thinking: None,
        prompt: None,
        modes: None,
        linked: Vec::new(),
        worktree: None,
    };
    let held = world.shared.sessions.reopening(id).await;
    let mut original = Box::pin(ops::handle(
        &world.shared,
        Request::StartSession(new.clone()),
    ));
    let mut duplicate = Box::pin(ops::handle(&world.shared, Request::StartSession(new)));
    std::future::poll_fn(|cx| {
        use std::future::Future as _;
        assert!(original.as_mut().poll(cx).is_pending());
        assert!(duplicate.as_mut().poll(cx).is_pending());
        std::task::Poll::Ready(())
    })
    .await;
    drop(held);
    let Ok(Response::SessionStarted { summary }) = original.await else {
        panic!("the first open failed");
    };
    let first_feed = world.shared.live.hub.session(id).unwrap();
    assert!(matches!(
        duplicate.await,
        Err(Failure::InvalidRequest { field }) if field == "id"
    ));
    assert!(Arc::ptr_eq(
        &first_feed,
        &world.shared.live.hub.session(id).unwrap()
    ));
    assert_eq!(world.record(id).rank, summary.rank);

    let subject = Subject {
        kind: ensemblr_core::events::WORKSPACE,
        id: world.workspace.uuid(),
    };
    let entries = world.shared.state.store().subject_events(subject).unwrap();
    let events: Vec<_> = entries
        .iter()
        .filter_map(
            |entry| match serde_json::from_str::<WorkspaceEvent>(&entry.payload).unwrap() {
                WorkspaceEvent::SessionOpened { session, .. } if session == id => Some(None),
                WorkspaceEvent::SessionMoved { session, rank } if session == id => Some(Some(rank)),
                _ => None,
            },
        )
        .collect();
    assert_ne!(summary.rank, "");
    assert_eq!(events, [None, Some(summary.rank)]);
    world.close();
}

#[tokio::test]
async fn a_spawn_from_an_unproven_parent_is_a_rootless_leaf() {
    let world = world().await;
    let unproven = SessionId::from_uuid(uuid::Uuid::now_v7());
    let lineage = Lineage {
        parent: Some(SessionId::from_uuid(uuid::Uuid::now_v7())),
        root: None,
        depth: 1,
        ..Lineage::ROOT
    };
    let opened = WorkspaceEvent::SessionOpened {
        session: unproven,
        harness: HarnessId::Fake,
        model: Some("fake/hello".to_owned()),
        thinking: None,
        harness_session: None,
        branch_of: None,
        modes: SessionModes::default(),
        lineage,
        worktree: None,
    };
    workspaces::record(&world.shared, world.workspace, &opened, |_| Ok(())).unwrap();

    let tab = world
        .call(
            &world.origin(unproven),
            Op::SpawnChatTab,
            json!({"title": "Probe"}),
        )
        .await
        .unwrap();

    let spawned = world.record(id(&tab["chatTabId"])).lineage;
    assert_eq!((spawned.depth, spawned.root), (2, None));
    assert_eq!(spawned.parent, Some(unproven));
    world.close();
}

#[tokio::test]
async fn an_empty_tab_takes_the_conversation_its_opener_starts_in_it() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let me = world.origin(root);
    let tab = world
        .call(&me, Op::SpawnChatTab, json!({"title": "Later"}))
        .await
        .unwrap();
    let tab = id(&tab["chatTabId"]);
    assert!(
        world.shared.sessions.commands(tab).is_none(),
        "nothing runs yet"
    );

    let started = world
        .call(
            &me,
            Op::StartConversation,
            json!({"prompt": "Say hello.", "chatTabId": tab.to_string(), "wait": true}),
        )
        .await
        .unwrap();

    assert_eq!(id(&started["agentSessionId"]), tab);
    assert_eq!(started["report"], "Hello.");
    let again = world
        .call(
            &me,
            Op::StartConversation,
            json!({"prompt": "Again.", "chatTabId": tab.to_string()}),
        )
        .await;
    assert_eq!(
        code(&again),
        Some(Code::DeniedScope),
        "the tab isn't empty any more"
    );
    world.close();
}

#[tokio::test]
async fn a_review_is_one_per_caller_and_stays_a_review_after_a_restart() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let me = world.origin(root);

    let opened = world.call(&me, Op::StartReview, json!({})).await.unwrap();
    let again = world.call(&me, Op::StartReview, json!({})).await.unwrap();

    assert_eq!(opened["reused"], false, "{opened}");
    assert_eq!(again["reused"], true);
    assert_eq!(opened["agentSessionId"], again["agentSessionId"]);
    let review = id(&opened["agentSessionId"]);
    assert_eq!(world.record(review).lineage.spawn, Some(SpawnKind::Review));
    assert_eq!(world.record(review).lineage.depth, 0);
    let world = restarted(world);
    assert_eq!(
        world.record(review).lineage.spawn,
        Some(SpawnKind::Review),
        "the log remembers"
    );
    world.close();
}

#[tokio::test]
async fn a_control_tools_permission_request_is_answered_without_asking() {
    let world = world().await;
    let mode = Some(PermissionMode::ApprovalRequired);
    ops::handle(
        &world.shared,
        Request::SetPermissionMode {
            workspace: world.workspace,
            mode,
        },
    )
    .await
    .unwrap();

    let root = world
        .root("fake/control", None, Some("Check the status."))
        .await;

    world.settled(root).await;
    let page = ops::handle(
        &world.shared,
        Request::ReadTimeline {
            session: root,
            before: None,
            after: None,
            limit: 100,
        },
    )
    .await;
    let Ok(Response::Timeline { page }) = page else {
        panic!("{page:?}");
    };
    let kinds: Vec<&EntryKind> = page.entries.iter().map(|entry| &entry.kind).collect();
    assert!(
        !kinds
            .iter()
            .any(|kind| matches!(kind, EntryKind::ApprovalRequested { .. })),
        "{kinds:?}"
    );
    assert!(
        kinds.iter().any(|kind| matches!(
            kind,
            EntryKind::ToolResult {
                is_error: false,
                ..
            }
        )),
        "{kinds:?}"
    );
    world.close();
}

/// The questionnaire's arguments: one question with `header`.
fn questions(header: &str) -> Value {
    json!({"questions": [{
        "question": "Which parser?",
        "header": header,
        "options": [{"label": "pest", "description": "PEG"}, {"label": "nom"}],
    }]})
}

#[tokio::test]
async fn a_questionnaire_waits_for_its_answer_and_one_waits_at_a_time() {
    let world = world().await;
    let root = world.root("fake/long", None, Some("Plan the work.")).await;
    let header = "h".repeat(70);
    let asking = tokio::spawn(call(
        Arc::clone(&world.shared),
        world.origin(root),
        Op::AskUserQuestion,
        questions(&header),
    ));
    world.until_asked(root, true).await;
    let shown = world.detail(root).questions[0].clone();
    assert_eq!(
        shown.questions[0].header.chars().count(),
        64,
        "the header is trimmed"
    );

    let second = world
        .call(&world.origin(root), Op::AskUserQuestion, questions("Two"))
        .await
        .unwrap();
    assert_eq!(second["answers"], json!([]));
    assert!(
        second["summary"]
            .as_str()
            .unwrap()
            .contains("wasn't a decline")
    );
    let answer = QuestionAnswer::Replies {
        replies: vec![QuestionReply {
            picked: vec!["pest".to_owned()],
            ..QuestionReply::default()
        }],
    };
    ops::handle(
        &world.shared,
        Request::AnswerQuestion {
            session: root,
            request: shown.request.clone(),
            answer,
        },
    )
    .await
    .unwrap();

    let answered = timeout(PATIENCE, asking).await.unwrap().unwrap().unwrap();
    assert_eq!(answered["cancelled"], false);
    assert_eq!(answered["requestId"], shown.request);
    assert_eq!(answered["answers"][0]["picked"], json!(["pest"]));
    assert!(answered["summary"].as_str().unwrap().contains("pest"));
    assert_eq!(world.detail(root).questions, []);
    world.close();
}

#[tokio::test]
async fn a_questionnaire_whose_caller_goes_away_is_withdrawn() {
    let world = world().await;
    let root = world.root("fake/long", None, Some("Plan the work.")).await;
    let asking = tokio::spawn(call(
        Arc::clone(&world.shared),
        world.origin(root),
        Op::AskUserQuestion,
        questions("Parser"),
    ));
    world.until_asked(root, true).await;

    asking.abort();

    world.until_asked(root, false).await;
    world.close();
}

#[tokio::test]
async fn a_questionnaire_is_refused_while_afk() {
    let world = world().await;
    let afk = Some(SessionModes {
        plan: false,
        afk: true,
    });
    let root = world.root("fake/long", afk, Some("Work.")).await;

    let refused = world
        .call(
            &world.origin(root),
            Op::AskUserQuestion,
            questions("Parser"),
        )
        .await;

    assert_eq!(code(&refused), Some(Code::DeniedScope));
    let brief = world
        .call(&world.origin(root), Op::GetSessionBrief, json!({}))
        .await
        .unwrap();
    assert!(brief["afkDirective"].as_str().unwrap().contains("AFK"));
    world.close();
}

#[tokio::test]
async fn a_plan_is_submitted_only_while_planning() {
    let world = world().await;
    let doing = world.root("fake/hello", None, None).await;
    let plan = json!({"title": "Parser", "plan": "# Parser\n\n1. Read it."});
    let refused = world
        .call(&world.origin(doing), Op::ExitPlanMode, plan.clone())
        .await;
    assert_eq!(code(&refused), Some(Code::DeniedScope));
    let planning = Some(SessionModes {
        plan: true,
        afk: false,
    });
    let root = world.root("fake/hello", planning, None).await;

    let submitted = world
        .call(&world.origin(root), Op::ExitPlanMode, plan)
        .await
        .unwrap();

    let path = submitted["planPath"].as_str().unwrap();
    assert!(path.starts_with(".context/plans/"), "{path}");
    let written = std::fs::read_to_string(world.worktree().join(path)).unwrap();
    assert!(written.contains("1. Read it."));
    assert!(world.detail(root).plan.is_some());
    world.close();
}

#[tokio::test]
async fn the_reads_answer_for_the_caller() {
    let world = world().await;
    let root = world.root("fake/hello", None, Some("Fix the parser")).await;
    world.settled(root).await;
    let me = world.origin(root);

    let last = world
        .call(
            &me,
            Op::GetLastMessage,
            json!({"agentSessionId": root.to_string()}),
        )
        .await
        .unwrap();
    assert_eq!(
        (&last["message"], &last["truncated"]),
        (&json!("Hello."), &json!(false))
    );
    let stat = world
        .call(
            &me,
            Op::ReadConversation,
            json!({"agentSessionId": root.to_string(), "stat": true}),
        )
        .await
        .unwrap();
    assert!(stat["entries"].as_i64().unwrap() >= 2, "{stat}");
    let page = world
        .call(
            &me,
            Op::ReadConversation,
            json!({"agentSessionId": root.to_string(), "fromOrdinal": 1}),
        )
        .await
        .unwrap();
    assert_eq!(page["entries"][0]["type"], "user_prompt", "{page}");
    assert_eq!(page["entries"][0]["ordinal"], 1);
    let status = world
        .call(&me, Op::GetConversationStatus, json!({}))
        .await
        .unwrap();
    assert_eq!(
        (&status["status"], &status["hasFinalMessage"]),
        (&json!("idle"), &json!(true))
    );

    let models = world.call(&me, Op::ListModels, json!({})).await.unwrap();
    let shown: Vec<&str> = models["models"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|model| model["displayName"].as_str())
        .collect();
    assert!(shown.contains(&"hello"), "{models}");
    assert_eq!(models["callerRuntime"], "fake");
    assert_eq!(models["models"][0]["tier"], "standard");
    world.close();
}

#[tokio::test]
async fn the_records_keep_what_the_caller_set() {
    let world = world().await;
    let root = world.root("fake/hello", None, Some("Fix the parser")).await;
    world.settled(root).await;
    let me = world.origin(root);

    let named = world
        .call(&me, Op::SetName, json!({"title": "Parser fix"}))
        .await
        .unwrap();
    assert_eq!(
        named["applied"], true,
        "the first message's name isn't the user's"
    );
    ops::handle(
        &world.shared,
        Request::RenameSession {
            session: root,
            name: "Mine".to_owned(),
        },
    )
    .await
    .unwrap();
    let outranked = world
        .call(&me, Op::SetName, json!({"title": "Theirs"}))
        .await
        .unwrap();
    assert_eq!(
        (&outranked["applied"], &outranked["title"]),
        (&json!(false), &json!("Mine"))
    );
    let summary = world
        .call(
            &me,
            Op::SetSummary,
            json!({"title": "t".repeat(100), "summary": "Fixed it."}),
        )
        .await
        .unwrap();
    assert_eq!(summary["truncated"][0]["field"], "title");
    assert_eq!(summary["truncated"][0]["length"], 100);
    world
        .call(
            &me,
            Op::ReportToolInventory,
            json!({"tools": ["Read", "Bash"]}),
        )
        .await
        .unwrap();
    assert_eq!(
        world.detail(root).tools,
        Some(vec!["Read".to_owned(), "Bash".to_owned()])
    );
    world.close();
}

#[tokio::test]
async fn a_branch_name_that_is_taken_asks_for_another_one() {
    let world = world().await;
    let me = world.0.root(SessionModes::default());

    let taken = world
        .call(
            &me,
            Op::SetBranchName,
            json!({"name": "main", "userRequested": true}),
        )
        .await
        .unwrap_err();

    assert_eq!(taken.code, Code::Conflict, "{}", taken.error);
    assert!(taken.error.contains("`main`"), "{}", taken.error);
    world.close();
}

#[tokio::test]
async fn the_reads_redact_every_workspaces_tokens_and_secrets() {
    let world = world().await;
    let elsewhere = WorkspaceId::from_uuid(uuid::Uuid::from_u128(99));
    let token = crate::control::server::registry(&world.shared)
        .mint(Origin {
            memory: ensemblr_control::audience::MemoryUse::Off,
            kind: OriginKind::Session {
                session: SessionId::from_uuid(uuid::Uuid::from_u128(98)),
                harness: HarnessId::Fake,
            },
            workspace: Some(elsewhere),
            lineage: Lineage::ROOT,
            has_chat_tab: true,
            spelling: Spelling::Mcp,
        })
        .unwrap();
    let secret = ensemblr_secrets::Secret::from("Hello.".to_owned());
    world
        .shared
        .integrations
        .secrets
        .remember(elsewhere, &[("API_KEY".to_owned(), secret)]);
    let prompt = format!("env says ENSEMBLR_CONTROL_TOKEN={}", token.hex());
    let root = world.root("fake/hello", None, Some(&prompt)).await;
    world.settled(root).await;
    let me = world.origin(root);
    let target = json!({"agentSessionId": root.to_string()});

    let last = world
        .call(&me, Op::GetLastMessage, target.clone())
        .await
        .unwrap();
    let page = world
        .call(
            &me,
            Op::ReadConversation,
            json!({"agentSessionId": root.to_string(), "fromOrdinal": 1}),
        )
        .await
        .unwrap();
    let one = world
        .call(
            &me,
            Op::ReadConversation,
            json!({"agentSessionId": root.to_string(), "ordinal": 1}),
        )
        .await
        .unwrap();

    assert_eq!(last["message"], "[redacted:API_KEY]");
    for answer in [&page, &one] {
        let shown = answer.to_string();
        assert!(!shown.contains(&token.hex()), "{shown}");
        assert!(
            shown.contains("[redacted:ENSEMBLR_CONTROL_TOKEN]"),
            "{shown}"
        );
    }
    assert!(!page.to_string().contains("Hello."), "{page}");
    world.close();
}

/// A terminal of `world`'s Workspace, whose tabs are roots, and a Concierge
/// Task, which may start a conversation in one.
fn tab_origins(world: &World) -> (Origin, Origin) {
    let terminal = Origin {
        memory: ensemblr_control::audience::MemoryUse::Off,
        kind: OriginKind::Terminal {
            tree: format!("ws:{}:test", world.workspace),
        },
        workspace: Some(world.workspace),
        lineage: Lineage::ROOT,
        has_chat_tab: false,
        spelling: Spelling::Mcp,
    };
    let concierge = Origin {
        kind: OriginKind::Concierge {
            task: "task-1".to_owned(),
            title: "Plan".to_owned(),
            lease: ensemblr_control::LeaseId::from_bytes([1; 16]),
            projects: Vec::new(),
        },
        workspace: None,
        ..terminal.clone()
    };
    (terminal, concierge)
}

#[tokio::test]
async fn a_tab_whose_harness_failed_to_start_in_plan_mode_takes_the_conversation_again() {
    let world = world().await;
    let (terminal, concierge) = tab_origins(&world);
    let tab = world
        .call(&terminal, Op::SpawnChatTab, json!({}))
        .await
        .unwrap();
    let tab = id(&tab["chatTabId"]);
    let workspace = world.workspace;
    let start = |model: &str| {
        json!({
            "prompt": "Work.",
            "model": model,
            "workspaceId": workspace.to_string(),
            "chatTabId": tab.to_string(),
            "planMode": true,
        })
    };

    let failed = world
        .call(&concierge, Op::StartConversation, start("fake/unstartable"))
        .await;
    assert!(failed.is_err(), "{failed:?}");
    world
        .until("the mode notice is stored", |shared| {
            sessions::timeline_end(shared, tab).seq == 1
        })
        .await;
    world
        .call(&concierge, Op::StartConversation, start("fake/hello"))
        .await
        .unwrap();

    assert!(world.record(tab).modes.plan);
    world.settled(tab).await;
    let world = restarted(world);
    let used = world
        .call(&concierge, Op::StartConversation, start("fake/hello"))
        .await;
    assert_eq!(code(&used), Some(Code::DeniedScope), "{used:?}");
    world.close();
}

#[tokio::test]
async fn a_conversation_started_in_an_empty_tab_takes_the_modes_the_concierge_asks_for() {
    let world = world().await;
    let (terminal, concierge) = tab_origins(&world);

    for (asked, modes) in [
        (
            "planMode",
            SessionModes {
                plan: true,
                afk: false,
            },
        ),
        (
            "afkMode",
            SessionModes {
                plan: false,
                afk: true,
            },
        ),
    ] {
        let tab = world
            .call(&terminal, Op::SpawnChatTab, json!({}))
            .await
            .unwrap();
        let tab = id(&tab["chatTabId"]);
        let mut args = json!({
            "prompt": "Work.",
            "model": "fake/hello",
            "workspaceId": world.workspace.to_string(),
            "chatTabId": tab.to_string(),
        });
        args[asked] = json!(true);

        world
            .call(&concierge, Op::StartConversation, args)
            .await
            .unwrap();

        assert_eq!(world.record(tab).modes, modes, "{asked}");
    }
    world.close();
}

#[tokio::test]
async fn a_peer_is_refused_the_callers_own_empty_tab() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let me = world.origin(root);
    let tab = world.call(&me, Op::SpawnChatTab, json!({})).await.unwrap();
    let tab = id(&tab["chatTabId"]);

    let refused = world
        .call(
            &me,
            Op::StartConversation,
            json!({"prompt": "Work.", "title": "Peer", "peer": true, "chatTabId": tab.to_string()}),
        )
        .await;

    assert_eq!(code(&refused), Some(Code::InvalidArgs), "{refused:?}");
    assert_eq!(sessions::timeline_end(&world.shared, tab).seq, 0);
    world.close();
}

#[tokio::test]
async fn set_name_still_replaces_the_daemons_own_name_after_a_restart() {
    let world = world().await;
    let root = world.root("fake/hello", None, Some("Fix the parser")).await;
    world.settled(root).await;
    let world = restarted(world);

    let named = world
        .call(
            &world.origin(root),
            Op::SetName,
            json!({"title": "Parser fix"}),
        )
        .await
        .unwrap();

    assert_eq!(named["applied"], true, "{named}");
    world.close();
}

#[tokio::test]
async fn set_name_leaves_an_agents_name_the_user_chose_again_after_a_restart() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let named = world
        .call(&world.origin(root), Op::SetName, json!({"title": "Parser"}))
        .await
        .unwrap();
    assert_eq!(named["applied"], true, "{named}");
    for name in ["Review", "Parser"] {
        let request = Request::RenameSession {
            session: root,
            name: name.to_owned(),
        };
        ops::handle(&world.shared, request).await.unwrap();
    }
    let world = restarted(world);

    let refused = world
        .call(&world.origin(root), Op::SetName, json!({"title": "Theirs"}))
        .await
        .unwrap();

    assert_eq!(
        (&refused["applied"], &refused["title"]),
        (&json!(false), &json!("Parser"))
    );
    assert_eq!(world.record(root).name.as_deref(), Some("Parser"));
    world.close();
}

#[tokio::test]
async fn set_name_does_not_blame_the_user_when_it_cannot_read_who_named_the_tab() {
    let world = world().await;
    let root = world.root("fake/hello", None, Some("Fix the parser")).await;
    world.settled(root).await;
    world
        .shared
        .state
        .store()
        .local(|sql| {
            sql.execute("DROP TABLE local_settings", [])?;
            Ok(())
        })
        .unwrap();

    let refused = world
        .call(
            &world.origin(root),
            Op::SetName,
            json!({"title": "Parser fix"}),
        )
        .await;

    assert_eq!(code(&refused), Some(Code::Internal), "{refused:?}");
    world.close();
}

#[tokio::test]
async fn a_timeline_that_cannot_be_read_is_a_failure_not_an_empty_report() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let child = world.child(root, "fake/hello").await;
    world.settled(child).await;
    let me = world.origin(root);
    world
        .shared
        .state
        .store()
        .local(|sql| {
            sql.execute("DROP TABLE timeline", [])?;
            Ok(())
        })
        .unwrap();
    let target = child.to_string();

    for (op, args) in [
        (Op::GetLastMessage, json!({"agentSessionId": target})),
        (
            Op::ReadConversation,
            json!({"agentSessionId": target, "ordinal": 1}),
        ),
        (Op::ReadConversation, json!({"agentSessionId": target})),
    ] {
        let refused = world.call(&me, op, args).await;
        assert_eq!(code(&refused), Some(Code::Internal), "{refused:?}");
    }
    let waited = world
        .call(&me, Op::WaitForAgents, json!({"timeoutMs": 5000}))
        .await
        .unwrap();
    assert!(
        waited["completed"][0]["reportError"].is_string(),
        "{waited}"
    );
    assert!(
        waited["completed"][0].get("lastMessage").is_none(),
        "{waited}"
    );
    world.close();
}

/// Makes `world`'s store refuse to keep who named a tab, or lets it again
/// when `refuse` is false.
fn refuse_given_names(world: &World, refuse: bool) {
    let statement = if refuse {
        "CREATE TRIGGER no_given_names BEFORE INSERT ON local_settings \
         WHEN NEW.key LIKE 'tab_name/%' BEGIN SELECT RAISE(ABORT, 'no'); END"
    } else {
        "DROP TRIGGER no_given_names"
    };
    world
        .shared
        .state
        .store()
        .local(|sql| {
            sql.execute(statement, [])?;
            Ok(())
        })
        .unwrap();
}

#[tokio::test]
async fn set_name_renames_nothing_when_it_cannot_keep_who_named_the_tab() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let me = world.origin(root);
    let title = json!({"title": "Parser fix"});
    refuse_given_names(&world, true);

    let refused = world.call(&me, Op::SetName, title.clone()).await;

    assert_eq!(code(&refused), Some(Code::Internal), "{refused:?}");
    assert_eq!(world.record(root).name, None);
    refuse_given_names(&world, false);
    let retried = world.call(&me, Op::SetName, title).await.unwrap();
    assert_eq!(retried["applied"], true, "{retried}");
    world.close();
}

#[tokio::test]
async fn a_first_message_names_no_tab_when_it_cannot_keep_who_named_it() {
    let world = world().await;
    refuse_given_names(&world, true);
    let root = world.root("fake/hello", None, Some("Fix the parser")).await;
    world.settled(root).await;
    assert_eq!(world.record(root).name, None);
    refuse_given_names(&world, false);

    let named = world
        .call(
            &world.origin(root),
            Op::SetName,
            json!({"title": "Parser fix"}),
        )
        .await
        .unwrap();

    assert_eq!(named["applied"], true, "{named}");
    world.close();
}

#[tokio::test]
async fn set_name_replaces_the_title_of_a_tab_whose_harness_first_failed_to_start() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let me = world.origin(root);
    let tab = world.call(&me, Op::SpawnChatTab, json!({})).await.unwrap();
    let tab = id(&tab["chatTabId"]);
    let failed = world
        .call(
            &me,
            Op::StartConversation,
            json!({
                "prompt": "Work.",
                "title": "Parser",
                "model": "fake/unstartable",
                "chatTabId": tab.to_string(),
            }),
        )
        .await;
    assert!(failed.is_err(), "{failed:?}");
    assert_eq!(world.record(tab).name.as_deref(), Some("Parser"));
    world
        .call(
            &me,
            Op::StartConversation,
            json!({"prompt": "Work.", "model": "fake/hello", "chatTabId": tab.to_string()}),
        )
        .await
        .unwrap();
    let world = restarted(world);

    let named = world
        .call(
            &world.origin(tab),
            Op::SetName,
            json!({"title": "Parser fix"}),
        )
        .await
        .unwrap();

    assert_eq!(named["applied"], true, "{named}");
    world.close();
}

#[tokio::test]
async fn set_name_replaces_the_title_a_tab_was_opened_with_after_a_restart() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let tab = world
        .call(
            &world.origin(root),
            Op::SpawnChatTab,
            json!({"title": "Later"}),
        )
        .await
        .unwrap();
    let tab = id(&tab["chatTabId"]);
    let world = restarted(world);

    let named = world
        .call(&world.origin(tab), Op::SetName, json!({"title": "Now"}))
        .await
        .unwrap();

    assert_eq!(named["applied"], true, "{named}");
    world.close();
}

mod exact_wait;
