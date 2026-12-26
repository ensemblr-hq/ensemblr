//! The Concierge Bridge on Ensemblr's side (phase 13, ADR 0124), against
//! a daemon on the fake in temporary places (`ENSEMBLR_DIRS`'
//! layout): the control file, private and beside the socket, rotated at
//! every start and gone at a clean stop; the Bridge token's six ops; a
//! Concierge Task token driving `/mcp` as the Concierge, inside the
//! Projects its Task links; and an agent's `message_concierge`, persisted as a
//! notification with nobody polling and delivered to a poller played by the test, naming
//! the Task whose orchestrator wrote it. Every body is built and read with
//! `ensemblr_bridge`, as Concierge's daemon does. No Concierge daemon is
//! started, and nothing reaches the user's own.
#![expect(clippy::unwrap_used, reason = "a test fails on a broken fixture")]

mod review_and_updates;

use crate::support;
use crate::support::PATIENCE;
use crate::support::control;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use crate::support::control::{Answer, control_fake, endpoint, http};
use crate::support::sessions::World;
use ensemblr_bridge::ControlFile;
use ensemblr_bridge::ops::{
    self, Ack, ApproveConciergeSettings, Approved, EnsemblrProject, LIVE_TOKENS_MAX,
    ListConciergeProjects, MintConciergeToken, Minted, Projects, ReleaseConciergeToken, Released,
    RenewConciergeToken, Renewed, TakeConciergeMessages, Taken,
};
use ensemblr_client::ControlEvent;
use ensemblr_core::SessionId;
use ensemblr_core::timeline::EntryKind;
use ensemblr_protocol::{FocusTarget, SourceRequest};
use serde_json::{Value, json};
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

/// `listConciergeProjects` with the Bridge token.
async fn projects(file: &ControlFile) -> Vec<EnsemblrProject> {
    let args = json!(ListConciergeProjects {});
    let answer = invoke(file, &file.token, ops::LIST_PROJECTS, &args).await;
    ops::answer::<Projects>(&answer.body).unwrap().projects
}

/// `mintConciergeToken` for `task`, linking `projects`, with the Bridge
/// token.
async fn mint_for(
    file: &ControlFile,
    task: &str,
    projects: Vec<String>,
) -> Result<Minted, ops::AnswerError> {
    let args = MintConciergeToken::new(task, "Plan the week", projects);
    let answer = invoke(file, &file.token, ops::MINT, &json!(args)).await;
    ops::answer::<Minted>(&answer.body)
}

/// `mintConciergeToken` for `task`, linking every Project.
async fn mint(file: &ControlFile, task: &str) -> Result<String, ops::AnswerError> {
    let every = projects(file).await;
    let ids = every
        .into_iter()
        .map(|project| project.project_id)
        .collect();
    mint_for(file, task, ids).await.map(|minted| minted.token)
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
const CONCIERGE_TOOLS: usize = 44;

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

/// Verifies an unlistened message replays until opened and an acknowledged message reaches Concierge.
/// The test opens the Bridge poll before sending the second message so it can be delivered.
#[tokio::test(flavor = "multi_thread")]
async fn message_concierge_is_a_notification_with_nobody_polling_and_delivered_to_a_poller() {
    let world = World::new(control_fake(), None).await;
    let file = control_file(&world);
    let agent = endpoint(&world).await;
    let message = json!({"reason": "blocked", "message": "The rate limit tests need a key."});

    let notified = control::invoke(&agent, "messageConcierge", &message).await;
    assert_eq!(notified["ok"], true, "{notified}");
    assert_eq!(
        notified["result"],
        json!({"status": "delivered", "delivered": "notification"})
    );
    let feed = world.client.subscribe_control().await.unwrap();
    let [notice] = feed.notifications() else {
        panic!("one notification");
    };
    assert_eq!(notice.message, "The rate limit tests need a key.");
    assert_eq!(notice.workspace, world.workspace);
    world
        .client
        .clear_concierge_notification(notice.id.clone())
        .await
        .unwrap();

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
    listening(&file).await;
    let open = tokio::spawn(poll(Vec::new()));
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
    assert_eq!(
        answered["result"],
        json!({"status": "delivered", "delivered": "concierge"})
    );
    assert_eq!(
        world
            .client
            .subscribe_control()
            .await
            .unwrap()
            .notifications(),
        []
    );
    next.abort();
    world.shutdown().await;
}

/// A second Project, cloned from the World's origin under another name,
/// with a Workspace of its own: the Project's id and that Workspace's.
async fn second_project(world: &World) -> (String, String) {
    let top = world.fixture.temp.path();
    let root = top.join("src/other");
    let origin = support::path(&world.fixture.origin);
    support::git(top, &["clone", "--quiet", origin, support::path(&root)]);
    let project = world.client.add_project(&root).await.unwrap();
    let new = support::new_workspace(project.id, SourceRequest::DefaultBranch);
    let workspace = world.client.create_workspace(new).await.unwrap().summary.id;
    (project.id.to_string(), workspace.to_string())
}

/// The token and address a Session's environment dump shows, as its
/// endpoint, and the first prompt it was sent.
async fn endpoint_of(world: &World, session: SessionId) -> (control::Endpoint, String) {
    let mut follow = world.follow(session).await;
    follow.until_idle().await;
    let prompt = support::sessions::prompts(&follow.view.entries)[0]
        .0
        .to_owned();
    let dump = follow
        .view
        .entries
        .iter()
        .find_map(|entry| match &entry.kind {
            EntryKind::ToolResult { output, .. } => Some(output.clone()),
            _ => None,
        })
        .unwrap();
    let variables: std::collections::BTreeMap<String, String> = dump
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect();
    let endpoint = control::Endpoint {
        session,
        address: variables["ENSEMBLR_CONTROL_URL"]
            .strip_prefix("http://")
            .unwrap()
            .to_owned(),
        token: variables["ENSEMBLR_CONTROL_TOKEN"].clone(),
        variables,
    };
    (endpoint, prompt)
}

/// `tool`, which must be refused `denied-scope` with `sentence`.
async fn out_of_scope(file: &ControlFile, token: &str, name: &str, args: &Value, sentence: &str) {
    let (refused, error) = tool(file, token, name, args).await;
    assert!(
        error && refused["code"] == "denied-scope",
        "{name}: {refused}"
    );
    assert!(refused.to_string().contains(sentence), "{name}: {refused}");
}

/// The Projects and Workspaces `token` lists are `linked`'s alone, and it
/// is refused on `other`'s Workspace and on a Workspace made in it.
async fn assert_linked_only(
    file: &ControlFile,
    token: &str,
    linked: &EnsemblrProject,
    other: &EnsemblrProject,
    other_workspace: &str,
) {
    let (seen, _) = tool(file, token, "ensemblr_list_projects", &json!({})).await;
    assert_eq!(seen["projects"].as_array().unwrap().len(), 1, "{seen}");
    assert_eq!(seen["projects"][0]["projectId"], linked.project_id.as_str());
    let (seen, _) = tool(file, token, "ensemblr_list_workspaces", &json!({})).await;
    let rows = seen["workspaces"].as_array().unwrap();
    assert!(
        !rows.is_empty()
            && rows
                .iter()
                .all(|row| row["projectId"] == linked.project_id.as_str()),
        "{seen}"
    );
    let sentence = format!(
        "{} isn't linked to this Concierge Task. Ask the user to link it in Concierge.",
        other.name
    );
    let status = json!({"workspaceId": other_workspace});
    out_of_scope(
        file,
        token,
        "ensemblr_get_workspace_status",
        &status,
        &sentence,
    )
    .await;
    let create = json!({"projectId": other.project_id, "name": "rate-limit-headers"});
    out_of_scope(file, token, "ensemblr_create_workspace", &create, &sentence).await;
    assert_nothing_unnamed(file, token, other_workspace, &sentence).await;
}

/// With no `workspaceId` or `targets`, the Concierge's Workspace reads and
/// its wait reach nothing: each asks for one. Naming `other_workspace`, a
/// Workspace of a Project it doesn't link, is refused with `sentence`.
async fn assert_nothing_unnamed(
    file: &ControlFile,
    token: &str,
    other_workspace: &str,
    sentence: &str,
) {
    for name in [
        "ensemblr_list_tabs",
        "ensemblr_list_terminals",
        "ensemblr_get_workspace_status",
        "ensemblr_wait_for_agents",
    ] {
        let (refused, error) = tool(file, token, name, &json!({})).await;
        assert!(
            error && refused["code"] == "invalid-args",
            "{name}: {refused}"
        );
    }
    let named = json!({"workspaceId": other_workspace});
    for name in ["ensemblr_list_tabs", "ensemblr_list_terminals"] {
        out_of_scope(file, token, name, &named, sentence).await;
    }
}

/// In `workspace` the Concierge reads the run scripts, and may not start a
/// shell.
async fn assert_scripts_only(file: &ControlFile, token: &str, workspace: &Value) {
    let named = json!({"workspaceId": workspace});
    let (scripts, error) = tool(file, token, "ensemblr_list_run_scripts", &named).await;
    assert!(!error && scripts["scripts"].is_array(), "{scripts}");
    let shell = json!({"workspaceId": workspace, "kind": "spawn"});
    let (refused, error) = tool(file, token, "ensemblr_start_terminal", &shell).await;
    assert!(error && refused["code"] == "denied-permission", "{refused}");
}

/// Has the daemon reached by `file` treat Concierge as listening, by one
/// short empty poll: a message sent within the grace that follows is kept for
/// the next poll, however late that one arrives.
async fn listening(file: &ControlFile) {
    let args = json!(TakeConciergeMessages {
        wait_ms: Some(1_000),
        acks: Vec::new()
    });
    let answer = invoke(file, &file.token, ops::TAKE, &args).await;
    let taken = ops::answer::<Taken>(&answer.body).unwrap();
    assert!(taken.messages.is_empty(), "{taken:?}");
}

/// The one message `sender` writes with `message_concierge` while the
/// test polls.
async fn written_by(file: &ControlFile, sender: control::Endpoint) -> ops::ConciergeMessage {
    listening(file).await;
    let open = {
        let file = file.clone();
        tokio::spawn(async move {
            let args = json!(TakeConciergeMessages {
                wait_ms: Some(10_000),
                acks: Vec::new()
            });
            let answer = invoke(&file, &file.token, ops::TAKE, &args).await;
            ops::answer::<Taken>(&answer.body).unwrap()
        })
    };
    let message = json!({"reason": "done", "message": "Linked work is done."});
    let sending =
        tokio::spawn(async move { control::invoke(&sender, "messageConcierge", &message).await });
    let polled = timeout(PATIENCE, open).await.unwrap().unwrap();
    sending.abort();
    let [message] = polled.messages.as_slice() else {
        panic!("one message: {polled:?}");
    };
    message.clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_concierge_task_reaches_only_the_projects_it_links() {
    let world = World::new(control_fake(), None).await;
    let file = control_file(&world);
    let (other_id, other_workspace) = second_project(&world).await;
    let every = projects(&file).await;
    assert_eq!(every.len(), 2, "{every:?}");
    let (others, linked): (Vec<_>, Vec<_>) = every
        .into_iter()
        .partition(|project| project.project_id == other_id);
    let (linked, other) = (linked[0].clone(), others[0].clone());

    let unknown = "0192f2a0-7c1e-7d3a-9b4e-000000000000".to_owned();
    let none = mint_for(&file, "task-z", vec![unknown.clone()]).await;
    assert!(
        matches!(&none, Err(ops::AnswerError::Refused { code, error })
            if code == "not-found" && error == "None of these Ensemblr Projects is on this computer."),
        "{none:?}"
    );
    let ids = vec![
        linked.project_id.clone(),
        unknown,
        linked.project_id.clone(),
    ];
    let minted = mint_for(&file, "task-a", ids).await.unwrap();
    let [project] = minted.projects.as_slice() else {
        panic!("the unknown and the repeat go: {:?}", minted.projects);
    };
    assert_eq!(
        (&project.project_id, &project.name),
        (&linked.project_id, &linked.name)
    );
    let checkout = project.checkout.as_ref().expect("a mint names the clone");
    assert_eq!(
        checkout.canonicalize().unwrap(),
        world.fixture.root.canonicalize().unwrap()
    );
    let workspaces = project
        .workspaces
        .clone()
        .expect("a mint names the Workspaces' directory");
    assert!(
        workspaces.is_dir(),
        "the mint makes it before the first Workspace, so a Task's sandbox can show it"
    );
    let token = minted.token;
    assert_linked_only(&file, &token, &linked, &other, &other_workspace).await;

    let create = json!({"projectId": linked.project_id, "name": "linked-work"});
    let (created, error) = tool(&file, &token, "ensemblr_create_workspace", &create).await;
    assert!(!error, "{created}");
    assert!(
        workspaces.join("linked-work").is_dir(),
        "a new Workspace's worktree is in the directory the mint named"
    );
    assert_scripts_only(&file, &token, &created["workspaceId"]).await;
    let start = json!({
        "workspaceId": created["workspaceId"],
        "prompt": "Dump the environment.",
        "model": "fake/control-env",
        "title": "Orchestrator",
    });
    let (started, error) = tool(&file, &token, "ensemblr_start_conversation", &start).await;
    assert!(!error, "{started}");
    let agent: SessionId = started["agentSessionId"].as_str().unwrap().parse().unwrap();
    let (orchestrator, brief) = endpoint_of(&world, agent).await;
    assert!(
        brief.starts_with("The Concierge Task \"Plan the week\" started you.")
            && brief.ends_with("Dump the environment."),
        "{brief}"
    );
    let steer = json!({"agentSessionId": agent.to_string(), "prompt": "Once more."});
    let (steered, error) = tool(&file, &token, "ensemblr_send_follow_up", &steer).await;
    assert!(!error, "{steered}");

    let message = written_by(&file, orchestrator).await;
    assert_eq!(message.task.as_deref(), Some("task-a"));
    assert_eq!(message.sender.project_id, linked.project_id);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_that_steers_a_root_it_did_not_start_becomes_its_reply_target() {
    let world = World::new(control_fake(), None).await;
    let file = control_file(&world);
    let first_token = mint(&file, "task-b").await.unwrap();
    let second_token = mint(&file, "task-a").await.unwrap();
    let workspace = create_workspace_as_concierge(&world, &file, &first_token).await;
    let start = json!({
        "workspaceId": workspace,
        "prompt": "Dump the environment.",
        "model": "fake/control-env",
        "title": "Orchestrator",
    });
    let (started, error) = tool(&file, &first_token, "ensemblr_start_conversation", &start).await;
    assert!(!error, "{started}");
    let agent: SessionId = started["agentSessionId"].as_str().unwrap().parse().unwrap();
    let (orchestrator, _) = endpoint_of(&world, agent).await;

    let steer = json!({"agentSessionId": agent.to_string(), "prompt": "Take this over."});
    let (reply, error) = tool(&file, &second_token, "ensemblr_send_follow_up", &steer).await;
    assert!(!error, "{reply}");

    let message = written_by(&file, orchestrator).await;
    assert_eq!(message.task.as_deref(), Some("task-a"));
    world.shutdown().await;
}

/// Bridge origins are normalised and local-path remotes have none.
#[tokio::test(flavor = "multi_thread")]
async fn bridge_projects_report_only_normalised_origins() {
    let world = World::new(control_fake(), None).await;
    let file = control_file(&world);
    assert!(
        projects(&file)
            .await
            .iter()
            .all(|project| project.origin.is_none())
    );
    support::git(
        &world.fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "git@github.com:Octocat/Demo.git",
        ],
    );
    let listed = projects(&file).await;
    assert_eq!(listed[0].origin.as_deref(), Some("github.com/octocat/demo"));
    let minted = mint_for(&file, "task-1", vec![listed[0].project_id.clone()])
        .await
        .unwrap();
    assert_eq!(minted.projects[0].origin, listed[0].origin);
    support::git(
        &world.fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://user:password@github.com:443/Octocat/Demo.git",
        ],
    );
    assert_eq!(
        projects(&file).await[0].origin.as_deref(),
        Some("github.com/octocat/demo")
    );
    world.shutdown().await;
}
