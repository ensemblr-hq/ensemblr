//! The Concierge Bridge on Ensemblr's side (phase 13, ADR 0124), against
//! a daemon on the fake in temporary places (`ENSEMBLR_NEXT_DIRS`'
//! layout): the control file, private and beside the socket, rotated at
//! every start and gone at a clean stop; the Bridge token's five ops; a
//! Concierge Task token driving `/mcp` as the Concierge; and an agent's
//! `message_concierge`, refused with nobody polling and delivered to a
//! poller played by the test. Every body is built and read with
//! `ensemblr_bridge`, as Concierge's daemon does. No Concierge daemon is
//! started, and nothing reaches the user's own.
#![expect(clippy::unwrap_used, reason = "a test fails on a broken fixture")]

#[expect(
    dead_code,
    reason = "each test binary uses a different part of the control helpers"
)]
#[path = "control_transport/support.rs"]
mod control;
#[expect(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::io;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use control::{Answer, control_fake, endpoint, http};
use ensemblr_bridge::ControlFile;
use ensemblr_bridge::ops::{
    self, Ack, ApproveConciergeSettings, Approved, LIVE_TOKENS_MAX, MintConciergeToken, Minted,
    ReleaseConciergeToken, Released, RenewConciergeToken, Renewed, TakeConciergeMessages, Taken,
};
use ensemblr_client::ControlEvent;
use ensemblr_protocol::FocusTarget;
use serde_json::{Value, json};
use support::sessions::{PATIENCE, World};
use tokio::time::timeout;

/// Everything every daemon in this binary logs, at every level.
fn log() -> Arc<Mutex<Vec<u8>>> {
    static LOG: OnceLock<Arc<Mutex<Vec<u8>>>> = OnceLock::new();
    Arc::clone(LOG.get_or_init(|| {
        let log = Arc::new(Mutex::new(Vec::new()));
        let writer = Arc::clone(&log);
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_writer(move || Capture(Arc::clone(&writer)))
            .finish();
        tracing::subscriber::set_global_default(subscriber).unwrap();
        log
    }))
}

struct Capture(Arc<Mutex<Vec<u8>>>);

impl io::Write for Capture {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn logged() -> String {
    String::from_utf8_lossy(&log().lock().unwrap()).into_owned()
}

/// The control file `world`'s daemon wrote.
fn control_file(world: &World) -> ControlFile {
    let bytes = std::fs::read(world.fixture.places.control_file()).unwrap();
    ControlFile::parse(&bytes).unwrap()
}

/// `127.0.0.1:<port>`, as `http` takes it.
fn address(file: &ControlFile) -> String {
    file.url.strip_prefix("http://").unwrap().to_owned()
}

/// `POST /invoke` of `op` with `args` and `token`.
async fn invoke(file: &ControlFile, token: &str, op: &str, args: &Value) -> Answer {
    let body = ops::invoke_body(op, args).to_string();
    let answer = http(&address(file), "POST", "/invoke", Some(token), &body).await;
    assert_eq!(answer.status, 200, "{op}");
    answer
}

/// `mintConciergeToken` for `task` with the Bridge token.
async fn mint(file: &ControlFile, task: &str) -> Result<String, ops::AnswerError> {
    let args = MintConciergeToken::new(task, "Plan the week");
    let answer = invoke(file, &file.token, ops::MINT, &json!(args)).await;
    ops::answer::<Minted>(&answer.body).map(|minted| minted.token)
}

/// Approves one exact settings input for `token` with the Bridge token.
async fn approve(
    file: &ControlFile,
    token: &str,
    input: Value,
) -> Result<Approved, ops::AnswerError> {
    let args = ApproveConciergeSettings {
        token: token.to_owned(),
        input,
    };
    let answer = invoke(file, &file.token, ops::APPROVE_SETTINGS, &json!(args)).await;
    ops::answer(&answer.body)
}

/// One JSON-RPC call to `/mcp` with `token`.
async fn mcp(file: &ControlFile, token: &str, method: &str, params: &Value) -> Answer {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    http(&address(file), "POST", "/mcp", Some(token), &body).await
}

/// A tool call's result as the Concierge reads it: its text as JSON, and
/// whether it is a refusal.
async fn tool(file: &ControlFile, token: &str, name: &str, arguments: &Value) -> (Value, bool) {
    let params = json!({"name": name, "arguments": arguments});
    let answer = mcp(file, token, "tools/call", &params).await;
    assert_eq!(answer.status, 200, "{name}");
    let result = answer.json()["result"].clone();
    let text = result["content"][0]["text"].as_str().unwrap().to_owned();
    (
        serde_json::from_str(&text).unwrap(),
        result["isError"] == true,
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn the_control_file_is_private_rotates_at_each_start_and_goes_at_a_clean_stop() {
    log();
    let mut world = World::new(control_fake(), None).await;
    let path = world.fixture.places.control_file();
    assert!(path.starts_with(world.fixture.temp.path()));
    let mode = |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode();
    assert_eq!(mode(&path) & 0o777, 0o600);
    assert_eq!(mode(path.parent().unwrap()) & 0o777, 0o700);
    let first = control_file(&world);
    let port = world.client.control_status().await.unwrap().port.unwrap();
    assert_eq!(first.port(), Some(port));
    assert_eq!(first.app_version, env!("CARGO_PKG_VERSION"));
    assert_eq!(
        std::path::Path::new(&first.root),
        world.fixture.places.root.as_path()
    );
    let health = http(&address(&first), "GET", "/health", Some(&first.token), "").await;
    assert_eq!((health.status, health.json()), (200, json!({"ok": true})));
    let bridge_list = mcp(&first, &first.token, "tools/list", &json!({})).await;
    assert_eq!(bridge_list.json()["result"]["tools"], json!([]));
    let initialized = mcp(&first, &first.token, "initialize", &json!({})).await;
    assert!(initialized.json()["result"].get("instructions").is_none());

    world.restart(None).await;
    let second = control_file(&world);
    assert_ne!(second.token, first.token);
    let stale = http(&address(&second), "GET", "/health", Some(&first.token), "").await;
    assert_eq!(stale.status, 401);

    world.daemon.take().unwrap().shutdown().await;
    assert!(!path.exists(), "a clean stop removes the file");
    let text = logged();
    assert!(text.contains("control file"), "the log was captured");
    for token in [&first.token, &second.token] {
        assert!(
            !text.contains(token.as_str()),
            "a Bridge token is in the log"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_bridge_mints_and_releases_concierge_task_tokens() {
    log();
    let world = World::new(control_fake(), None).await;
    let file = control_file(&world);

    let token = mint(&file, "task-1").await.unwrap();
    let health = http(&address(&file), "GET", "/health", Some(&token), "").await;
    assert_eq!(health.status, 200);
    let refused = invoke(&file, &file.token, "listProjects", &json!({})).await;
    assert_eq!(refused.json()["code"], "denied-scope");
    let refused = invoke(&file, &token, ops::TAKE, &json!({})).await;
    assert_eq!(refused.json()["code"], "denied-scope");
    let refused = invoke(&file, &file.token, ops::MINT, &json!({"task": "a b"})).await;
    assert_eq!(refused.json()["code"], "invalid-args");
    let renew = RenewConciergeToken {
        token: token.clone(),
    };
    let answer = invoke(&file, &file.token, ops::RENEW, &json!(renew)).await;
    assert_eq!(
        ops::answer::<Renewed>(&answer.body),
        Ok(Renewed { renewed: true })
    );

    let release = json!(ReleaseConciergeToken {
        token: token.clone()
    });
    let answer = invoke(&file, &file.token, ops::RELEASE, &release).await;
    assert_eq!(
        ops::answer::<Released>(&answer.body),
        Ok(Released { released: true })
    );
    let gone = http(&address(&file), "GET", "/health", Some(&token), "").await;
    assert_eq!(gone.status, 401);
    let answer = invoke(
        &file,
        &file.token,
        ops::RENEW,
        &json!(RenewConciergeToken {
            token: token.clone()
        }),
    )
    .await;
    assert!(
        matches!(ops::answer::<Renewed>(&answer.body), Err(ops::AnswerError::Refused { code, .. }) if code == "denied-permission")
    );
    let answer = invoke(&file, &file.token, ops::RELEASE, &release).await;
    assert_eq!(
        ops::answer::<Released>(&answer.body),
        Ok(Released { released: false })
    );

    for task in 0..LIVE_TOKENS_MAX {
        mint(&file, &format!("t{task}")).await.unwrap();
    }
    let full = mint(&file, "one-too-many").await;
    assert!(
        matches!(&full, Err(ops::AnswerError::Refused { code, .. }) if code == "denied-quota"),
        "{full:?}"
    );
    let text = logged();
    assert!(!text.contains(token.as_str()), "a Task token is in the log");
    world.shutdown().await;
}

/// The Concierge's tools, as `tools/list` names them.
const CONCIERGE_TOOLS: usize = 32;

/// Checks the instructions and tool catalogue a Concierge Task token sees.
async fn assert_concierge_tools(file: &ControlFile, token: &str) {
    let initialized = mcp(file, token, "initialize", &json!({})).await;
    let instructions = initialized.json()["result"]["instructions"].clone();
    assert!(
        instructions
            .as_str()
            .unwrap()
            .contains("from a Concierge Task")
    );
    let listed = mcp(file, token, "tools/list", &json!({})).await.json();
    let tools = listed["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), CONCIERGE_TOOLS);
}

/// Creates a Workspace through the Concierge origin and observes its focus.
async fn create_workspace_as_concierge(world: &World, file: &ControlFile, token: &str) -> String {
    let (projects, _) = tool(file, token, "ensemblr_list_projects", &json!({})).await;
    let project = projects["projects"][0]["projectId"]
        .as_str()
        .unwrap()
        .to_owned();
    let (refused, error) = tool(
        file,
        token,
        "ensemblr_create_workspace",
        &json!({"projectId": project, "name": "wip"}),
    )
    .await;
    assert!(error && refused["code"] == "invalid-args", "{refused}");
    let mut feed = world.client.subscribe_control().await.unwrap();
    let (created, error) = tool(
        file,
        token,
        "ensemblr_create_workspace",
        &json!({"projectId": project, "name": "rate-limit-headers"}),
    )
    .await;
    assert!(!error, "{created}");
    let workspace = created["workspaceId"].as_str().unwrap().to_owned();
    let focused = timeout(PATIENCE, async {
        loop {
            if let ControlEvent::Focus { workspace, target } = feed.next().await.unwrap() {
                return (workspace.to_string(), target);
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(focused, (workspace.clone(), FocusTarget::Workspace));
    workspace
}

#[tokio::test(flavor = "multi_thread")]
async fn a_concierge_task_token_drives_ensemblr_as_the_concierge() {
    let defaults = json!({"app": {"models": {"defaultModel": "fake/hello"}}}).to_string();
    let world = World::new(control_fake(), Some(&defaults)).await;
    let file = control_file(&world);
    let token = mint(&file, "task-1").await.unwrap();

    assert_concierge_tools(&file, &token).await;

    let workspace = create_workspace_as_concierge(&world, &file, &token).await;

    let (refused, error) = tool(&file, &token, "ensemblr_get_workspace_status", &json!({})).await;
    assert!(error && refused["code"] == "invalid-args", "{refused}");
    let (status, error) = tool(
        &file,
        &token,
        "ensemblr_get_workspace_status",
        &json!({"workspaceId": workspace}),
    )
    .await;
    assert!(!error, "{status}");
    let (refused, error) = tool(&file, &token, "ensemblr_wait_for_agents", &json!({})).await;
    assert!(error && refused["code"] == "invalid-args", "{refused}");

    let control = world.client.subscribe_control().await.unwrap();
    let sessions_before = world
        .client
        .subscribe_workspaces()
        .await
        .unwrap()
        .sessions()
        .len();
    let peer = json!({
        "workspaceId": workspace,
        "prompt": "Coordinate the work.",
        "model": "fake/hello",
        "peer": true,
        "title": "Coordinator",
    });
    let (refused, error) = tool(&file, &token, "ensemblr_start_conversation", &peer).await;
    assert!(error && refused["code"] == "denied-scope", "{refused}");
    assert!(control.pending().is_empty(), "a confirmation was created");
    let sessions_after = world
        .client
        .subscribe_workspaces()
        .await
        .unwrap()
        .sessions()
        .len();
    assert_eq!(sessions_after, sessions_before, "a Session was created");

    let start = json!({
        "workspaceId": workspace,
        "prompt": "Say hello.",
        "model": "fake/hello",
        "title": "Hello",
    });
    let (started, error) = tool(&file, &token, "ensemblr_start_conversation", &start).await;
    assert!(!error, "{started}");
    let agent = started["agentSessionId"].as_str().unwrap().to_owned();
    let wait = json!({"targets": [agent], "mode": "all"});
    let (waited, error) = tool(&file, &token, "ensemblr_wait_for_agents", &wait).await;
    assert!(!error, "{waited}");
    let read = json!({"agentSessionId": agent});
    let (last, error) = tool(&file, &token, "ensemblr_get_last_message", &read).await;
    assert!(!error && last.to_string().contains("Hello."), "{last}");
    let unnamed = json!({"workspaceId": workspace, "prompt": "Go.", "wait": true});
    let (started, error) = tool(&file, &token, "ensemblr_start_conversation", &unnamed).await;
    assert!(
        !error,
        "a spawn naming no model gets the default: {started}"
    );
    assert!(started.to_string().contains("Hello."), "{started}");

    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_concierges_settings_ops_leave_out_and_refuse_the_concierge_section() {
    let world = World::new(control_fake(), None).await;
    let file = control_file(&world);
    let token = mint(&file, "task-1").await.unwrap();
    let config = world.fixture.places.config_file();
    let read = || std::fs::read(&config).ok();

    let (settings, error) = tool(&file, &token, "ensemblr_get_app_settings", &json!({})).await;
    assert!(!error, "{settings}");
    assert!(settings.get("general").is_some(), "{settings}");
    assert!(settings.get("concierge").is_none(), "{settings}");

    let before = read();
    for patch in [
        json!({"concierge": {"model": "opus"}}),
        json!({"general": {"noSuchKey": true}}),
    ] {
        let (refused, error) = tool(&file, &token, "ensemblr_update_app_settings", &patch).await;
        assert!(
            error && refused["code"] == "invalid-args",
            "{patch}: {refused}"
        );
        assert_eq!(read(), before, "a refused patch changes nothing");
    }

    let patch = json!({"general": {"desktopNotifications": false}});
    let other = json!({"general": {"desktopNotifications": true}});
    for invalid_input in [
        json!({"general": {"noSuchKey": true}}),
        json!({"general": {"desktopNotifications": "yes"}}),
        json!({"appearance": {"theme": "ultraviolet"}}),
        json!({"providers": {"piReadOnlyTools": []}}),
    ] {
        let invalid = approve(&file, &token, invalid_input.clone()).await;
        assert!(
            matches!(&invalid, Err(ops::AnswerError::Refused { code, .. }) if code == "invalid-args"),
            "{invalid_input}: {invalid:?}"
        );
    }
    let (refused, error) = tool(&file, &token, "ensemblr_update_app_settings", &patch).await;
    assert!(error && refused["code"] == "denied-permission", "{refused}");

    assert_eq!(
        approve(&file, &token, other.clone()).await,
        Ok(Approved { approved: true })
    );
    let (refused, error) = tool(&file, &token, "ensemblr_update_app_settings", &patch).await;
    assert!(error && refused["code"] == "denied-permission", "{refused}");
    let (saved, error) = tool(&file, &token, "ensemblr_update_app_settings", &other).await;
    assert!(!error, "{saved}");
    let (refused, error) = tool(&file, &token, "ensemblr_update_app_settings", &other).await;
    assert!(error && refused["code"] == "denied-permission", "{refused}");

    assert_eq!(
        approve(&file, &token, patch.clone()).await,
        Ok(Approved { approved: true })
    );
    let (saved, error) = tool(&file, &token, "ensemblr_update_app_settings", &patch).await;
    assert!(!error, "{saved}");
    assert_eq!(saved["general"]["desktopNotifications"], false);
    let written: Value = serde_json::from_slice(&read().unwrap()).unwrap();
    assert_eq!(written["app"]["general"]["desktopNotifications"], false);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn message_concierge_is_not_found_with_nobody_polling_and_delivered_to_a_poller() {
    let world = World::new(control_fake(), None).await;
    let file = control_file(&world);
    let agent = endpoint(&world).await;
    let message = json!({"reason": "blocked", "message": "The rate limit tests need a key."});

    let refused = control::refused(&agent, "messageConcierge", &message).await;
    assert_eq!(refused.0, "not-found");
    assert!(
        refused.1.contains("No Concierge is listening"),
        "{}",
        refused.1
    );

    let poll = |acks: Vec<Ack>| {
        let file = file.clone();
        async move {
            let args = json!(TakeConciergeMessages {
                wait_ms: Some(10_000),
                acks
            });
            let answer = invoke(&file, &file.token, ops::TAKE, &args).await;
            ops::answer::<Taken>(&answer.body).unwrap()
        }
    };
    let open = tokio::spawn(poll(Vec::new()));
    // The poll must be open before the agent writes: nothing waits for one.
    tokio::time::sleep(Duration::from_millis(300)).await;
    let sending = {
        let agent = agent.clone();
        let message = message.clone();
        tokio::spawn(async move { control::invoke(&agent, "messageConcierge", &message).await })
    };
    let taken = timeout(PATIENCE, open).await.unwrap().unwrap();
    let [taken] = taken.messages.as_slice() else {
        panic!("one message: {taken:?}");
    };
    assert_eq!(taken.reason, "blocked");
    assert_eq!(taken.message, "The rate limit tests need a key.");
    assert_eq!(taken.sender.workspace_id, world.workspace.to_string());
    assert_eq!(
        taken.sender.session_id.as_deref(),
        Some(agent.session.to_string().as_str())
    );
    assert_ne!(taken.sender.project_name, "");

    let ack = Ack {
        id: taken.id.clone(),
        delivered: true,
        reason: None,
    };
    let next = tokio::spawn(poll(vec![ack]));
    let answered = timeout(PATIENCE, sending).await.unwrap().unwrap();
    assert_eq!(answered["ok"], true, "{answered}");
    assert_eq!(answered["result"], json!({"status": "delivered"}));
    next.abort();
    world.shutdown().await;
}
