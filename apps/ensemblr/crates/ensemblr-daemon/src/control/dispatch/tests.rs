//! The dispatcher on a real daemon in a temporary directory (phase 12's
//! §8 test 6, the confirmation half, and ADR 0270's look): Approval required
//! raises one confirmation and the answer runs the call; AFK approves it; a
//! peer under AFK is refused; a settings change runs only on Concierge's
//! approval and raises no card; a frontier model asks once per Workspace; a hang-up withdraws the question and refunds the
//! spend; reach is asked again after an approval, and the mode isn't; a call
//! out of reach asks nobody and spends nothing; what a look finds.

use std::sync::Arc;
use std::time::Duration;

use ensemblr_control::args::workspace;
use ensemblr_control::{Code, ConfirmKind, Op, OpArgs, Origin, Reply};
use ensemblr_core::control::{ConfirmationId, Lineage, SpawnKind};
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::plan::{PlanRecord, PlanState};
use ensemblr_core::{BoardColumn, PermissionMode, SessionId};
use ensemblr_protocol::{
    ConfirmationKind, ControlUpdate, PendingConfirmation, ServerFrame, Update,
};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::automation_tests::{project, run_of};
use super::confirm::confirm;
use super::dispatch;
use super::look::look;
use crate::control::ops::workspace::tests::fixture::{Fixture, updates};
use crate::control::{feed, server};
use crate::shared::Shared;

const AFK: SessionModes = SessionModes {
    plan: false,
    afk: true,
};

/// Parses `arguments` for `op` as the server does.
pub(super) fn parsed(op: Op, arguments: Value) -> OpArgs {
    ensemblr_control::args::parse(op, arguments).unwrap()
}

/// Starts `op` for `origin` on its own task.
pub(super) fn call(
    shared: &Arc<Shared>,
    origin: &Origin,
    op: Op,
    arguments: Value,
) -> tokio::task::JoinHandle<Reply> {
    let (shared, origin, args) = (
        Arc::clone(shared),
        origin.clone(),
        parsed(op, arguments.clone()),
    );
    tokio::spawn(async move { dispatch(&shared, &origin, args, arguments).await })
}

/// The confirmations waiting once one does, or none after a while.
pub(super) async fn waiting(shared: &Shared) -> Vec<PendingConfirmation> {
    let deadline = tokio::time::Instant::now() + crate::PATIENCE;
    while tokio::time::Instant::now() < deadline {
        let pending = feed::pending(shared);
        if !pending.is_empty() {
            return pending;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    Vec::new()
}

fn column(fixture: &Fixture) -> BoardColumn {
    fixture.shared.state.records().workspaces[&fixture.workspace]
        .workspace
        .column
}

/// The code `reply` was refused with, if it was.
pub(super) fn code(reply: &Reply) -> Option<Code> {
    reply.as_ref().err().map(|envelope| envelope.code)
}

#[tokio::test]
async fn approval_required_raises_one_confirmation_and_the_answer_runs_the_call() {
    let fixture = Fixture::new().await;
    fixture.mode(PermissionMode::ApprovalRequired);
    let origin = fixture.root(SessionModes::OFF);
    let mut app = fixture.app();

    let asked = call(
        &fixture.shared,
        &origin,
        Op::SetWorkspaceStatus,
        json!({"status": "done"}),
    );
    let pending = waiting(&fixture.shared).await;
    assert_eq!(pending.len(), 1);
    let confirmation = &pending[0];
    assert_eq!(confirmation.session, origin.session());
    assert_eq!(
        confirmation.kind,
        ConfirmationKind::ControlWrite {
            op: "setWorkspaceStatus".to_owned()
        }
    );
    assert_eq!(column(&fixture), BoardColumn::InProgress, "nothing ran yet");

    feed::answer(&fixture.shared, confirmation.id, true).unwrap();
    let reply = asked.await.unwrap();
    assert_eq!(reply.unwrap()["status"], "done");
    assert_eq!(column(&fixture), BoardColumn::Done);
    let seen = updates(&mut app);
    assert!(
        matches!(
            seen.as_slice(),
            [
                ControlUpdate::ConfirmationPending { .. },
                ControlUpdate::ConfirmationResolved { .. },
            ]
        ),
        "{seen:#?}"
    );

    let declined = call(
        &fixture.shared,
        &origin,
        Op::SetWorkspaceStatus,
        json!({"status": "backlog"}),
    );
    let pending = waiting(&fixture.shared).await;
    feed::answer(&fixture.shared, pending[0].id, false).unwrap();
    assert_eq!(code(&declined.await.unwrap()), Some(Code::DeniedPermission));
    assert_eq!(
        column(&fixture),
        BoardColumn::Done,
        "a decline changes nothing"
    );
}

#[tokio::test]
async fn afk_approves_a_control_write_and_refuses_a_peer() {
    let fixture = Fixture::new().await;
    fixture.mode(PermissionMode::ApprovalRequired);
    let origin = fixture.root(AFK);

    let reply = call(
        &fixture.shared,
        &origin,
        Op::SetWorkspaceStatus,
        json!({"status": "in-review"}),
    )
    .await
    .unwrap();
    assert!(reply.is_ok(), "{reply:?}");
    assert_eq!(
        feed::pending(&fixture.shared),
        Vec::<PendingConfirmation>::new(),
        "nobody was asked"
    );

    let peer = call(
        &fixture.shared,
        &origin,
        Op::StartConversation,
        json!({"prompt": "Review it", "peer": true, "title": "Second opinion"}),
    )
    .await
    .unwrap();
    assert_eq!(code(&peer), Some(Code::DeniedPermission));
    assert_eq!(
        feed::pending(&fixture.shared),
        Vec::<PendingConfirmation>::new()
    );
}

/// Asks the confirmation itself whether `origin` may change the settings as
/// `arguments` say, and returns what it answered.
///
/// `update_app_settings` is the Concierge's alone, so a Session's call is
/// refused by `dispatch` as out of its reach before it gets this far. Asking
/// directly shows that the confirmation would refuse it too.
async fn confirmation_asked_directly(
    shared: &Arc<Shared>,
    origin: &Origin,
    arguments: Value,
) -> Reply {
    let args = parsed(Op::UpdateAppSettings, arguments);
    let seen = look(shared, origin, &args).unwrap();
    let asked = confirm(shared, origin, &seen, ConfirmKind::AppSettings, &args);
    tokio::time::timeout(crate::PATIENCE, asked)
        .await
        .expect("refused without waiting for an answer")
        .map(|()| Value::Null)
}

#[tokio::test]
async fn a_sessions_settings_change_is_refused_and_raises_no_card() {
    let fixture = Fixture::new().await;
    for modes in [SessionModes::OFF, AFK] {
        let origin = fixture.root(modes);
        let arguments = json!({"git": {"setUpstreamOnPush": false}});

        let sent = call(
            &fixture.shared,
            &origin,
            Op::UpdateAppSettings,
            arguments.clone(),
        )
        .await
        .unwrap();
        let asked = confirmation_asked_directly(&fixture.shared, &origin, arguments).await;

        assert_eq!(code(&sent), Some(Code::DeniedScope));
        assert_eq!(code(&asked), Some(Code::DeniedPermission));
        assert_eq!(
            feed::pending(&fixture.shared),
            Vec::<PendingConfirmation>::new(),
            "nobody was asked"
        );
    }
}

#[tokio::test]
async fn a_settings_change_concierge_approved_applies_once() {
    let fixture = Fixture::new().await;
    let registry = server::registry(&fixture.shared);
    let token = registry
        .mint_concierge("task-1", "Plan", vec![project(&fixture)])
        .unwrap();
    let origin = registry.resolve(&token.hex()).unwrap();
    let approved = json!({"git": {"setUpstreamOnPush": false}});
    let other = json!({"git": {"setUpstreamOnPush": true}});
    let change = |arguments: &Value| {
        call(
            &fixture.shared,
            &origin,
            Op::UpdateAppSettings,
            arguments.clone(),
        )
    };
    let denied = Some(Code::DeniedPermission);
    let upstream = || fixture.shared.state.user_config().git.set_upstream_on_push;
    let before = fixture.shared.state.user_config();
    assert!(upstream(), "the default");

    assert_eq!(
        code(&change(&approved).await.unwrap()),
        denied,
        "no approval"
    );
    let OpArgs::Workspace(workspace::Args::UpdateAppSettings(input)) =
        parsed(Op::UpdateAppSettings, approved.clone())
    else {
        panic!("settings arguments");
    };
    assert!(registry.permit_concierge_settings(&token.hex(), *input));
    assert_eq!(code(&change(&other).await.unwrap()), denied, "different");
    assert!(upstream(), "a refused call changes nothing");
    let applied = change(&approved).await.unwrap();
    assert!(applied.is_ok(), "{applied:?}");
    assert!(!upstream(), "the approved call changes it");
    fixture.shared.state.set_user_config(before);
    assert_eq!(code(&change(&approved).await.unwrap()), denied, "used");
    assert!(upstream(), "the replay changes nothing");
    assert_eq!(
        feed::pending(&fixture.shared),
        Vec::<PendingConfirmation>::new(),
        "nobody was asked"
    );
}

/// Past the confirmation, the handler refuses a model the caller's Harness
/// doesn't run (`invalid-args`), which refunds the spawn.
#[tokio::test]
async fn a_frontier_model_asks_once_per_workspace() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::OFF);
    let start = json!({"prompt": "Think hard", "model": " gpt-6-pro "});

    let first = call(
        &fixture.shared,
        &origin,
        Op::StartConversation,
        start.clone(),
    );
    let pending = waiting(&fixture.shared).await;
    assert_eq!(
        pending[0].kind,
        ConfirmationKind::Frontier {
            model: "gpt-6-pro".to_owned()
        }
    );
    feed::answer(&fixture.shared, pending[0].id, true).unwrap();
    assert_eq!(code(&first.await.unwrap()), Some(Code::InvalidArgs));

    let again = call(&fixture.shared, &origin, Op::StartConversation, start)
        .await
        .unwrap();
    assert_eq!(code(&again), Some(Code::InvalidArgs));
    assert_eq!(
        feed::pending(&fixture.shared),
        Vec::<PendingConfirmation>::new(),
        "not asked twice"
    );

    let peer = call(
        &fixture.shared,
        &origin,
        Op::StartConversation,
        json!({"prompt": "x", "peer": true, "title": "Peer", "model": "other-ultra"}),
    );
    let pending = waiting(&fixture.shared).await;
    assert_eq!(
        pending[0].kind,
        ConfirmationKind::Peer {
            title: Some("Peer".to_owned())
        }
    );
    feed::answer(&fixture.shared, pending[0].id, true).unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let pending = waiting(&fixture.shared).await;
    assert!(
        matches!(&pending[0].kind, ConfirmationKind::Frontier { model } if model == "other-ultra")
    );
    feed::answer(&fixture.shared, pending[0].id, false).unwrap();
    assert_eq!(code(&peer.await.unwrap()), Some(Code::DeniedPermission));
}

#[tokio::test]
async fn a_confirmation_nobody_answers_ends_with_the_calls_deadline() {
    let fixture = Fixture::new().await;
    fixture.mode(PermissionMode::ApprovalRequired);
    let mut config = fixture.shared.state.user_config();
    config.control.dispatch_timeout_ms = 50;
    fixture.shared.state.set_user_config(config);
    let origin = fixture.root(SessionModes::OFF);

    let asked = call(
        &fixture.shared,
        &origin,
        Op::SetWorkspaceStatus,
        json!({"status": "done"}),
    );
    let reply = tokio::time::timeout(crate::PATIENCE, asked)
        .await
        .expect("the confirmation outlived the call's deadline")
        .unwrap();

    assert_eq!(code(&reply), Some(Code::DeniedPermission), "{reply:?}");
    assert_eq!(
        feed::pending(&fixture.shared),
        Vec::<PendingConfirmation>::new(),
        "a late approval has no card to run"
    );
    assert_eq!(column(&fixture), BoardColumn::InProgress);
}

#[tokio::test]
async fn a_caller_that_hangs_up_withdraws_its_question_and_spends_nothing() {
    let fixture = Fixture::new().await;
    fixture.mode(PermissionMode::ApprovalRequired);
    let origin = fixture.root(SessionModes::OFF);
    let mut app = fixture.app();
    let tab = json!({"variant": "file", "filePath": "README.md"});

    let asked = call(&fixture.shared, &origin, Op::OpenTab, tab.clone());
    assert_eq!(waiting(&fixture.shared).await.len(), 1);
    asked.abort();
    let _ = asked.await;
    assert_eq!(
        feed::pending(&fixture.shared),
        Vec::<PendingConfirmation>::new()
    );
    let seen = updates(&mut app);
    assert!(
        matches!(
            seen.last(),
            Some(ControlUpdate::ConfirmationResolved { .. })
        ),
        "{seen:#?}"
    );

    // Ten tabs in a minute is the tree's rate; the one dropped didn't count.
    fixture.mode(PermissionMode::WorkspaceTrusted);
    for _ in 0..10 {
        let reply = call(&fixture.shared, &origin, Op::OpenTab, tab.clone())
            .await
            .unwrap();
        assert!(reply.is_ok(), "{reply:?}");
    }
    let eleventh = call(&fixture.shared, &origin, Op::OpenTab, tab)
        .await
        .unwrap();
    assert_eq!(code(&eleventh), Some(Code::DeniedRate));
}

/// The origin of a Concierge Task token minted for `task`, linking the
/// fixture's Project.
pub(super) fn concierge_for(fixture: &Fixture, task: &str) -> Origin {
    let registry = server::registry(&fixture.shared);
    let token = registry
        .mint_concierge(task, &format!("Title {task}"), vec![project(fixture)])
        .unwrap();
    Arc::unwrap_or_clone(registry.resolve(&token.hex()).unwrap())
}

#[tokio::test]
async fn a_concierge_follow_up_asks_in_the_target_workspace_when_it_requires_approval() {
    let fixture = Fixture::new().await;
    fixture.mode(PermissionMode::ApprovalRequired);
    let target = fixture.session(Lineage::ROOT, SessionModes::OFF);
    let origin = concierge_for(&fixture, "task-1");

    let asked = call(
        &fixture.shared,
        &origin,
        Op::SendFollowUp,
        json!({"agentSessionId": target.to_string(), "prompt": "Go on."}),
    );
    let pending = waiting(&fixture.shared).await;

    assert_eq!(pending.len(), 1, "the Workspace's app is asked");
    feed::answer(&fixture.shared, pending[0].id, false).unwrap();
    assert_eq!(code(&asked.await.unwrap()), Some(Code::DeniedPermission));
}

/// The id of the next confirmation `app` is told of.
async fn card(app: &mut mpsc::Receiver<ServerFrame>) -> ConfirmationId {
    loop {
        let frame = app.recv().await.expect("the app stays subscribed");
        if let ServerFrame::Update {
            update: Update::Control(ControlUpdate::ConfirmationPending { confirmation }),
            ..
        } = frame
        {
            return confirmation.id;
        }
    }
}

/// A Manager under a new root, and its origin.
fn manager(fixture: &Fixture) -> (SessionId, Lineage, Origin) {
    let root = fixture.session(Lineage::ROOT, SessionModes::OFF);
    let lineage = Lineage::spawned(root, Some(&Lineage::ROOT), true, SpawnKind::Child);
    let manager = fixture.session(lineage, SessionModes::OFF);
    (manager, lineage, fixture.origin(manager, lineage))
}

#[tokio::test]
async fn a_leaf_promoted_while_the_user_is_asked_is_out_of_reach() {
    let fixture = Fixture::new().await;
    fixture.mode(PermissionMode::ApprovalRequired);
    let (parent, lineage, origin) = manager(&fixture);
    let below = Lineage::spawned(parent, Some(&lineage), true, SpawnKind::Child);
    let leaf = fixture.session(below, SessionModes::OFF);
    let mut app = fixture.app();

    let asked = call(
        &fixture.shared,
        &origin,
        Op::CloseTab,
        json!({"chatTabId": leaf.to_string()}),
    );
    let confirmation = card(&mut app).await;
    let promoted = WorkspaceEvent::SessionPromoted { session: leaf };
    crate::workspaces::record(&fixture.shared, fixture.workspace, &promoted, |_| Ok(())).unwrap();
    feed::answer(&fixture.shared, confirmation, true).unwrap();

    assert_eq!(code(&asked.await.unwrap()), Some(Code::DeniedScope));
    let records = fixture.shared.state.records();
    assert!(!records.workspaces[&fixture.workspace].workspace.sessions[&leaf].closed);
}

#[tokio::test]
async fn a_read_only_set_while_the_user_is_asked_doesnt_undo_their_approval() {
    let fixture = Fixture::new().await;
    fixture.mode(PermissionMode::ApprovalRequired);
    let origin = fixture.root(SessionModes::OFF);
    let mut app = fixture.app();

    let asked = call(
        &fixture.shared,
        &origin,
        Op::SetWorkspaceStatus,
        json!({"status": "done"}),
    );
    let confirmation = card(&mut app).await;
    fixture.mode(PermissionMode::ReadOnly);
    feed::answer(&fixture.shared, confirmation, true).unwrap();

    let reply = asked.await.unwrap();
    assert!(reply.is_ok(), "{reply:?}");
    assert_eq!(column(&fixture), BoardColumn::Done);
}

#[tokio::test]
async fn a_call_out_of_reach_asks_nobody_and_spends_nothing() {
    let fixture = Fixture::new().await;
    fixture.mode(PermissionMode::ApprovalRequired);
    let mut config = fixture.shared.state.user_config();
    config.control.spawns_per_tree = 0;
    fixture.shared.state.set_user_config(config);
    let (_, _, origin) = manager(&fixture);

    let reply = call(
        &fixture.shared,
        &origin,
        Op::StartConversation,
        json!({"prompt": "Plan it", "planMode": true}),
    )
    .await
    .unwrap();

    assert_eq!(code(&reply), Some(Code::DeniedScope), "{reply:?}");
    assert_eq!(
        feed::pending(&fixture.shared),
        Vec::<PendingConfirmation>::new(),
        "nobody was asked"
    );
}

#[tokio::test]
async fn a_look_finds_the_workspace_a_call_acts_in() {
    let fixture = Fixture::new().await;
    let own = fixture.root(SessionModes::OFF);
    let task = concierge_for(&fixture, "task-1");
    let project = task.linked().unwrap()[0];
    let target = fixture.session(Lineage::ROOT, SessionModes::OFF);
    let closed = fixture.session(Lineage::ROOT, SessionModes::OFF);
    let close = WorkspaceEvent::SessionClosed {
        session: closed,
        at: None,
    };
    crate::workspaces::record(&fixture.shared, fixture.workspace, &close, |_| Ok(())).unwrap();
    let workspace = fixture.workspace.to_string();
    let look = |origin: &Origin, op, arguments| {
        look(&fixture.shared, origin, &parsed(op, arguments)).unwrap()
    };

    let acting = [
        look(&own, Op::ListTabs, json!({})),
        look(&task, Op::ListTabs, json!({"workspaceId": workspace})),
        look(
            &task,
            Op::ListTabs,
            json!({"workspaceId": format!(" {workspace} ")}),
        ),
        look(
            &task,
            Op::SendFollowUp,
            json!({"agentSessionId": target.to_string(), "prompt": "Go on."}),
        ),
        look(
            &task,
            Op::GetLastMessage,
            json!({"agentSessionId": closed.to_string()}),
        ),
    ];
    for seen in &acting {
        assert_eq!(seen.workspace, Some(fixture.workspace), "{seen:?}");
    }
    for seen in &acting[1..] {
        assert_eq!(seen.projects[0].id, project, "{seen:?}");
    }
    let created = look(
        &task,
        Op::CreateWorkspace,
        json!({"projectId": project.to_string(), "name": "Fix login"}),
    );
    assert_eq!(created.projects[0].id, project);
    let unknown = look(
        &task,
        Op::CloseTab,
        json!({"chatTabId": "0190f0e2-6c1e-7b1a-9f00-0000000000ff"}),
    );
    assert_eq!(unknown.workspace, None);
    assert!(unknown.projects.is_empty() && unknown.sessions.is_empty());

    crate::state::lock(&fixture.shared.control.policy.frontier)
        .insert((fixture.workspace, "gpt-5.2-pro".to_owned()));
    let spawn = json!({"workspaceId": workspace, "prompt": "Hi.", "model": " gpt-5.2-pro "});
    let approved = look(&own, Op::StartConversation, spawn.clone());
    assert!(!approved.frontier, "the user approved it here");
    let run = look(&run_of(project), Op::StartConversation, spawn);
    assert!(run.frontier, "nobody approves for an automation run");
}

/// Checks single-use, input, Session and turn isolation of root authorizations.
#[tokio::test]
async fn claude_memory_authorizations_are_scoped_and_single_use() {
    let fixture = Fixture::new().await;
    let mut origin = fixture.root(SessionModes::OFF);
    let session = origin.session().unwrap();
    origin.kind = ensemblr_control::OriginKind::Session {
        session,
        harness: ensemblr_core::HarnessId::ClaudeCode,
    };
    origin.memory = ensemblr_control::audience::MemoryUse::Everywhere;
    let input = json!({"name":"style", "type":"feedback", "description":"Answer style", "text":"Be brief.", "place":"all"});
    let policy = &fixture.shared.control.policy;
    let note = |input: Value, child: bool| {
        policy.note_root_call(session, "mcp__ensemblr__ensemblr_save_memory", input, child);
    };
    note(input.clone(), true);
    let refused = dispatch(
        &fixture.shared,
        &origin,
        parsed(Op::SaveMemory, input.clone()),
        input.clone(),
    )
    .await;
    assert_eq!(code(&refused), Some(Code::DeniedScope));
    note(input.clone(), false);
    let other = SessionId::from_uuid(uuid::Uuid::now_v7());
    assert!(!policy.take_root_call(other, &parsed(Op::SaveMemory, input.clone()), &input));
    let mut different = input.clone();
    different["text"] = json!("Be verbose.");
    let refused = dispatch(
        &fixture.shared,
        &origin,
        parsed(Op::SaveMemory, different.clone()),
        different.clone(),
    )
    .await;
    assert_eq!(code(&refused), Some(Code::DeniedScope));
    let saved = dispatch(
        &fixture.shared,
        &origin,
        parsed(Op::SaveMemory, input.clone()),
        input.clone(),
    )
    .await
    .unwrap();
    assert_eq!(saved["saved"], true);
    let refused = dispatch(
        &fixture.shared,
        &origin,
        parsed(Op::SaveMemory, input.clone()),
        input.clone(),
    )
    .await;
    assert_eq!(code(&refused), Some(Code::DeniedScope));
    note(input.clone(), false);
    policy.clear_root_calls(session);
    let refused = dispatch(
        &fixture.shared,
        &origin,
        parsed(Op::SaveMemory, input.clone()),
        input.clone(),
    )
    .await;
    assert_eq!(code(&refused), Some(Code::DeniedScope));
    let deletion = json!({"id":saved["id"], "place":"all"});
    policy.note_root_call(
        session,
        "mcp__ensemblr__ensemblr_delete_memory",
        deletion.clone(),
        false,
    );
    let deleted = dispatch(
        &fixture.shared,
        &origin,
        parsed(Op::DeleteMemory, deletion.clone()),
        deletion.clone(),
    )
    .await
    .unwrap();
    assert_eq!(deleted["deleted"], true);
    let refused = dispatch(
        &fixture.shared,
        &origin,
        parsed(Op::DeleteMemory, deletion.clone()),
        deletion.clone(),
    )
    .await;
    assert_eq!(code(&refused), Some(Code::DeniedScope));
}

/// Posts `input` as `op` to `path` on `url` with `token`, returning the wire answer.
async fn control_http(url: &str, token: &str, path: &str, op: Op, input: Value) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let address = url.strip_prefix("http://").unwrap();
    let body = if path == "/invoke" {
        json!({"op": op.name(), "args": input})
    } else {
        json!({"jsonrpc":"2.0", "id":1, "method":"tools/call", "params":{"name":op.tool().unwrap(), "arguments":input}})
    }.to_string();
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = Vec::new();
    tokio::time::timeout(Duration::from_secs(10), stream.read_to_end(&mut answer))
        .await
        .unwrap()
        .unwrap();
    String::from_utf8(answer).unwrap()
}

/// Both control transports require a root hook and leave stored memory unchanged on refusal.
#[tokio::test]
async fn claude_memory_endpoints_require_the_exact_root_input() {
    use ensemblr_core::memory::{MemoryDraft, MemoryKind, MemoryPlace, SavedBy};
    let fixture = Fixture::new().await;
    let mut origin = fixture.root(SessionModes::OFF);
    let session = origin.session().unwrap();
    origin.kind = ensemblr_control::OriginKind::Session {
        session,
        harness: ensemblr_core::HarnessId::ClaudeCode,
    };
    origin.memory = ensemblr_control::audience::MemoryUse::Everywhere;
    let registry = Arc::new(ensemblr_control::registry::Registry::default());
    let token = registry.mint(origin).unwrap().hex();
    let server = ensemblr_control::server::start(
        ensemblr_control::server::Config::default(),
        registry,
        super::dispatcher(&fixture.shared),
    )
    .unwrap();
    let stored = crate::memory::save(
        &fixture.shared,
        MemoryPlace::All,
        MemoryDraft {
            name: "existing".to_owned(),
            kind: MemoryKind::Feedback,
            description: "Existing rule".to_owned(),
            text: "Keep me.".to_owned(),
        },
        &crate::memory::Replaces::User(None),
        SavedBy::Imported,
    )
    .unwrap();
    let save = json!({"name":"style", "type":"feedback", "description":"Answer style", "text":"Be brief.", "place":"all"});
    let delete = json!({"id":stored.id.to_string(), "place":"all"});
    for path in ["/invoke", "/mcp"] {
        for (op, input) in [
            (Op::SaveMemory, save.clone()),
            (Op::DeleteMemory, delete.clone()),
        ] {
            let answer = control_http(&server.url(), &token, path, op, input).await;
            assert!(answer.contains("denied-scope"), "{answer}");
            assert!(
                answer.contains("Don't save it for this repository instead."),
                "{answer}"
            );
            assert_eq!(
                crate::memory::read(&fixture.shared, None).unwrap(),
                vec![stored.clone()]
            );
        }
        fixture.shared.control.policy.note_root_call(
            session,
            "mcp__ensemblr__ensemblr_save_memory",
            save.clone(),
            true,
        );
        let answer = control_http(&server.url(), &token, path, Op::SaveMemory, save.clone()).await;
        assert!(answer.contains("denied-scope"), "{answer}");
    }
    let with_null = {
        let mut input = save.clone();
        input["replaces"] = Value::Null;
        input
    };
    fixture.shared.control.policy.note_root_call(
        session,
        "mcp__ensemblr__ensemblr_save_memory",
        save.clone(),
        false,
    );
    let changed = control_http(&server.url(), &token, "/mcp", Op::SaveMemory, with_null).await;
    assert!(changed.contains("denied-scope"), "{changed}");
    let saved = control_http(&server.url(), &token, "/mcp", Op::SaveMemory, save.clone()).await;
    assert!(
        saved.contains("saved") && !saved.contains("denied-scope"),
        "{saved}"
    );
    let repeated = control_http(&server.url(), &token, "/invoke", Op::SaveMemory, save).await;
    assert!(repeated.contains("denied-scope"), "{repeated}");
    let repository = json!({"name":"local-style", "type":"feedback", "description":"Local answer style", "text":"Be brief here.", "place":"repository"});
    fixture.shared.control.policy.note_root_call(
        session,
        "mcp__ensemblr__ensemblr_save_memory",
        repository.clone(),
        true,
    );
    let local = control_http(&server.url(), &token, "/invoke", Op::SaveMemory, repository).await;
    assert!(
        local.contains("saved") && !local.contains("denied-scope"),
        "{local}"
    );
}

/// Plan Mode on, AFK off.
const PLANNING: SessionModes = SessionModes {
    plan: true,
    afk: false,
};

/// Turns `origin` of a test Session into one of Claude Code's and returns the Session.
fn on_claude(origin: &mut Origin) -> SessionId {
    let session = origin.session().unwrap();
    origin.kind = ensemblr_control::OriginKind::Session {
        session,
        harness: ensemblr_core::HarnessId::ClaudeCode,
    };
    session
}

/// Records in `fixture` that the gate passed `session`'s call submitting
/// `input` as a plan, made by a native sub-agent when `sub_agent`.
fn note_plan(fixture: &Fixture, session: SessionId, input: &Value, sub_agent: bool) {
    fixture.shared.control.policy.note_root_call(
        session,
        "mcp__ensemblr__ensemblr_exit_plan_mode",
        input.clone(),
        sub_agent,
    );
}

/// The plan `session` has in `fixture`, with the text of its file.
fn plan_of(fixture: &Fixture, session: SessionId) -> Option<(PlanRecord, String)> {
    let records = fixture.shared.state.records();
    let plan = records.session(session)?.1.plan.clone()?;
    let text = std::fs::read_to_string(fixture.worktree.join(&plan.path)).unwrap();
    Some((plan, text))
}

/// Both control transports take a plan from Claude Code only after the root's
/// own hook, once per call, and a refused post leaves a waiting plan alone.
#[tokio::test]
async fn claude_plan_endpoints_require_the_exact_root_input() {
    let fixture = Fixture::new().await;
    let mut origin = fixture.root(PLANNING);
    let session = on_claude(&mut origin);
    let registry = Arc::new(ensemblr_control::registry::Registry::default());
    let token = registry.mint(origin).unwrap().hex();
    let server = ensemblr_control::server::start(
        ensemblr_control::server::Config::default(),
        registry,
        super::dispatcher(&fixture.shared),
    )
    .unwrap();
    let url = server.url();
    let submit =
        |path, input: &Value| control_http(&url, &token, path, Op::ExitPlanMode, input.clone());
    let plan = json!({"title":"Parser", "plan":"# Parser\n\n1. Read it."});
    let changed = json!({"title":"Parser", "plan":"# Parser\n\n1. Delete it."});
    let long = json!({"title":"Parser", "plan":"x".repeat(60_001)});

    let unmatched = submit("/invoke", &plan).await;
    assert!(unmatched.contains("denied-scope"), "{unmatched}");
    assert!(!fixture.worktree.join(".context/plans").exists());

    for (path, revision) in [("/invoke", 1), ("/mcp", 3)] {
        let before = plan_of(&fixture, session);
        let unmatched = submit(path, &plan).await;
        assert!(unmatched.contains("denied-scope"), "{unmatched}");
        assert!(
            unmatched.contains(ensemblr_policy::reason::PLAN_UNMATCHED),
            "{unmatched}"
        );
        note_plan(&fixture, session, &plan, true);
        let sub_agent = submit(path, &plan).await;
        assert!(sub_agent.contains("denied-scope"), "{sub_agent}");
        note_plan(&fixture, session, &plan, false);
        let other_input = submit(path, &changed).await;
        assert!(other_input.contains("denied-scope"), "{other_input}");
        assert_eq!(plan_of(&fixture, session), before);

        let submitted = submit(path, &plan).await;
        assert!(submitted.contains("planPath"), "{submitted}");
        let waiting = plan_of(&fixture, session);
        let (record, text) = waiting.as_ref().unwrap();
        assert_eq!(
            (record.revision, record.state),
            (revision, PlanState::Pending)
        );
        assert!(text.contains("1. Read it."), "{text}");

        let repeated = submit(path, &plan).await;
        assert!(repeated.contains("denied-scope"), "{repeated}");
        note_plan(&fixture, session, &plan, false);
        fixture.shared.control.policy.clear_root_calls(session);
        let next_turn = submit(path, &plan).await;
        assert!(next_turn.contains("denied-scope"), "{next_turn}");
        note_plan(&fixture, session, &long, false);
        let too_long = submit(path, &long).await;
        assert!(too_long.contains("Shorten it"), "{too_long}");
        assert_eq!(plan_of(&fixture, session), waiting);

        note_plan(&fixture, session, &changed, false);
        let shorter = submit(path, &changed).await;
        assert!(shorter.contains("planPath"), "{shorter}");
        let (revised, text) = plan_of(&fixture, session).unwrap();
        assert_eq!(revised.revision, revision + 1);
        assert!(text.contains("1. Delete it."), "{text}");
    }
}

/// The root's own call still learns that Plan Mode is off.
#[tokio::test]
async fn a_claude_root_still_hears_that_plan_mode_is_off() {
    let fixture = Fixture::new().await;
    let mut origin = fixture.root(SessionModes::OFF);
    let session = on_claude(&mut origin);
    let input = json!({"title":"Parser", "plan":"1. Read it."});
    note_plan(&fixture, session, &input, false);

    let args = parsed(Op::ExitPlanMode, input.clone());
    let refused = dispatch(&fixture.shared, &origin, args, input).await;

    assert_eq!(
        refused.unwrap_err().error,
        ensemblr_policy::reason::NOT_PLANNING
    );
}

/// Newer calls of one tool push out that tool's oldest note and no other tool's.
#[test]
fn a_root_call_is_pushed_out_only_by_its_own_tool() {
    let policy = super::Policy::default();
    let session = SessionId::from_uuid(uuid::Uuid::now_v7());
    let plan = json!({"title":"Parser", "plan":"1. Read it."});
    let saves: Vec<Value> = (0..=super::ROOT_CALLS_MAX)
        .map(|n| json!({"name":format!("note-{n}"), "type":"feedback", "description":"A rule", "text":"Be brief.", "place":"all"}))
        .collect();
    let take =
        |op, input: &Value| policy.take_root_call(session, &parsed(op, input.clone()), input);

    let tool = "mcp__ensemblr__ensemblr_exit_plan_mode";
    policy.note_root_call(session, tool, plan.clone(), false);
    for save in &saves {
        let tool = "mcp__ensemblr__ensemblr_save_memory";
        policy.note_root_call(session, tool, save.clone(), false);
    }

    assert!(take(Op::ExitPlanMode, &plan));
    assert!(!take(Op::SaveMemory, &saves[0]));
    assert!(take(Op::SaveMemory, &saves[1]));
}
