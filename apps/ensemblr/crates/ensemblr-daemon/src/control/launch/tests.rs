//! What each launch gets from the control layer (§8 test 7 and the
//! wiring of §3.9): the token in the environment and on no command line,
//! the MCP config per Harness naming the variable, native sub-agents only
//! for a natively delegating root, Pi's extension and 0600 tools file, and
//! the token gone with its process.

use std::ffi::{OsStr, OsString};
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_control::OriginKind;
use ensemblr_control::audience::MemoryUse;
use ensemblr_core::control::{Delegation, Lineage, SpawnKind};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::paths::Places;
use ensemblr_core::terminal::TerminalKind;
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_harness::{
    McpServerConfig, McpServerState, McpServerStatus, PendingMcpStatus, SpawnSettings,
};
use serde_json::Value;

use super::{
    Caller, TOKEN, TOOLS_FILE, URL, connected_within, decorate, released, terminal,
    workspace_closed,
};
use crate::config::Config;
use crate::control::ops::workspace::tests::fixture::{Fixture, picked_up_lineage};
use crate::control::server;
use crate::shared::Shared;

fn open(top: &std::path::Path) -> Arc<Shared> {
    let shared = Shared::open(Config {
        harnesses: false,
        ..Config::new(Places::under(&top.join("dirs"))).without_file_watching()
    })
    .unwrap();
    server::started(&shared);
    shared
}

fn workspace() -> WorkspaceId {
    WorkspaceId::from_uuid(uuid::Uuid::from_u128(1))
}

fn caller(harness: HarnessId, lineage: Lineage) -> Caller {
    Caller {
        session: SessionId::from_uuid(uuid::Uuid::from_u128(2)),
        harness,
        lineage,
    }
}

/// The value `settings` sets `name` to last.
pub(crate) fn variable<'a>(
    environment: &'a [(OsString, Option<OsString>)],
    name: &str,
) -> Option<&'a OsStr> {
    environment
        .iter()
        .rev()
        .find(|(known, _)| known == name)
        .and_then(|(_, value)| value.as_deref())
}

/// Everything of `settings` a driver puts on a command line.
fn argv_fields(settings: &SpawnSettings) -> Vec<String> {
    let mut fields = settings.mcp_configs.clone();
    fields.extend(settings.append_system_prompt.clone());
    fields.extend(settings.settings.clone());
    fields.extend(settings.model.clone());
    fields.extend(
        settings
            .skills
            .iter()
            .map(|path| path.display().to_string()),
    );
    fields.extend(
        settings
            .extensions
            .iter()
            .map(|path| path.display().to_string()),
    );
    fields.extend(
        settings
            .additional_directories
            .iter()
            .map(|path| path.display().to_string()),
    );
    fields
}

fn only_bridge_lives(shared: &Shared) -> bool {
    let registry = server::registry(shared);
    let tokens = registry.tokens(None);
    matches!(
        tokens.as_slice(),
        [token]
            if registry
                .resolve(&token.hex())
                .is_some_and(|origin| origin.kind == OriginKind::Bridge)
    )
}

#[tokio::test]
async fn every_harness_carries_its_sessions_agent_mark_under_a_name_codex_keeps() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let name = crate::agent_mark::VARIABLE;
    for word in ["TOKEN", "KEY", "SECRET"] {
        assert!(!name.contains(word), "{name}");
    }
    let expected = format!(
        "session:{}@{}",
        caller(HarnessId::Fake, Lineage::ROOT).session,
        shared.config.places.socket.display()
    );
    for harness in [
        HarnessId::ClaudeCode,
        HarnessId::Codex,
        HarnessId::Pi,
        HarnessId::Muse,
        HarnessId::Fake,
    ] {
        let settings = decorate(
            &shared,
            workspace(),
            Some(caller(harness, Lineage::ROOT)),
            SpawnSettings::new(top.path()),
        );
        let mark = variable(&settings.environment, name).and_then(OsStr::to_str);
        assert_eq!(mark, Some(expected.as_str()), "{harness:?}");
    }
    shared.close();
}

#[tokio::test]
async fn a_token_never_reaches_a_command_line() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    for harness in [
        HarnessId::ClaudeCode,
        HarnessId::Codex,
        HarnessId::Pi,
        HarnessId::Muse,
        HarnessId::Fake,
    ] {
        let settings = decorate(
            &shared,
            workspace(),
            Some(caller(harness, Lineage::ROOT)),
            SpawnSettings::new(top.path()),
        );
        let token = variable(&settings.environment, TOKEN)
            .and_then(OsStr::to_str)
            .unwrap()
            .to_owned();
        assert_eq!(token.len(), 32, "{harness:?}");
        for field in argv_fields(&settings) {
            assert!(!field.contains(&token), "{harness:?}: {field}");
        }
        assert!(variable(&settings.environment, URL).is_some());
        let prompt = settings.append_system_prompt.as_deref().unwrap();
        assert!(prompt.contains("Prefer a model tagged for the sub-agent's advisory role"));
        assert!(prompt.contains("Choose thinking separately for each task"));
        assert!(!settings.native_subagents, "{harness:?}");
    }
    shared.close();
}

#[tokio::test]
async fn each_harness_is_told_the_server_by_the_variables_name() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let wired = |harness| {
        decorate(
            &shared,
            workspace(),
            Some(caller(harness, Lineage::ROOT)),
            SpawnSettings::new(top.path()),
        )
    };

    let claude = wired(HarnessId::ClaudeCode);
    let config: Value = serde_json::from_str(&claude.mcp_configs[0]).unwrap();
    let ensemblr = &config["mcpServers"]["ensemblr"];
    assert_eq!(ensemblr["type"], "http");
    assert!(ensemblr["url"].as_str().unwrap().ends_with("/mcp"));
    assert_eq!(
        ensemblr["headers"]["Authorization"],
        "Bearer ${ENSEMBLR_CONTROL_TOKEN}"
    );
    assert_eq!(ensemblr["timeout"], 86_400_000);
    assert!(!claude.native_subagents);
    assert_eq!(
        variable(&claude.environment, "CLAUDE_CODE_MCP_STARTUP_WAIT_MS"),
        Some(OsStr::new("0"))
    );
    assert_eq!(
        variable(&claude.environment, "ENSEMBLR_CONTROL_ROLE"),
        Some(OsStr::new("orchestrator"))
    );

    let codex = wired(HarnessId::Codex);
    let config: Value = serde_json::from_str(&codex.mcp_configs[0]).unwrap();
    let ensemblr = &config["mcpServers"]["ensemblr"];
    assert_eq!(ensemblr["bearer_token_env_var"], "ENSEMBLR_CONTROL_TOKEN");
    assert_eq!(ensemblr["tool_timeout_sec"], 86_400);
    assert!(ensemblr.get("headers").is_none());

    let muse = wired(HarnessId::Muse);
    assert_eq!(muse.mcp_configs, claude.mcp_configs);
    assert!(!muse.native_subagents);

    let pi = wired(HarnessId::Pi);
    assert_eq!(pi.mcp_configs.len(), 0);
    let extension = &pi.extensions[0];
    assert!(extension.ends_with("ensemblr-control.ts"));
    assert_eq!(
        std::fs::read_to_string(extension).unwrap(),
        ensemblr_control::server::PI_EXTENSION
    );
    let tools = std::path::PathBuf::from(variable(&pi.environment, TOOLS_FILE).unwrap());
    let mode = std::fs::metadata(&tools).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    let listed: Value = serde_json::from_str(&std::fs::read_to_string(&tools).unwrap()).unwrap();
    assert!(listed.is_array());

    released(&shared, caller(HarnessId::Pi, Lineage::ROOT).session);
    assert!(!tools.exists());
    assert!(only_bridge_lives(&shared));
    shared.close();
}

#[tokio::test]
async fn a_native_root_keeps_its_own_sub_agents() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let native = Lineage {
        delegation: Delegation::Native,
        ..Lineage::ROOT
    };
    let settings = decorate(
        &shared,
        workspace(),
        Some(caller(HarnessId::ClaudeCode, native)),
        SpawnSettings::new(top.path()),
    );
    assert!(settings.native_subagents);
    let untouched = decorate(&shared, workspace(), None, SpawnSettings::new(top.path()));
    assert_eq!(untouched, SpawnSettings::new(top.path()));
    shared.close();
}

#[tokio::test]
async fn a_shell_gets_the_workspaces_terminal_origin_and_a_script_none() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let shell = terminal(&shared, workspace(), &TerminalKind::Shell { ordinal: 1 }).unwrap();
    let again = terminal(&shared, workspace(), &TerminalKind::Shell { ordinal: 2 }).unwrap();
    assert_eq!(variable(&shell, TOKEN), variable(&again, TOKEN));
    assert!(terminal(&shared, workspace(), &TerminalKind::Setup).is_none());
    assert!(
        terminal(
            &shared,
            workspace(),
            &TerminalKind::Run {
                script: "dev".to_owned()
            }
        )
        .is_none()
    );

    workspace_closed(&shared, workspace());
    assert!(only_bridge_lives(&shared));
    shared.close();
}

fn status(name: &str, state: McpServerState) -> McpServerStatus {
    McpServerStatus {
        name: name.to_owned(),
        state,
        error: None,
        error_code: None,
        scope: Some("dynamic".to_owned()),
        source: Some("dynamic".to_owned()),
        config: McpServerConfig::Http {
            url: "http://127.0.0.1:1/mcp".to_owned(),
        },
        tools: Vec::new(),
    }
}

#[tokio::test(start_paused = true)]
async fn a_first_message_waits_until_the_control_server_connects() {
    let mut asked = 0_u32;
    let ask = || {
        asked += 1;
        let state = if asked < 3 {
            McpServerState::Pending
        } else {
            McpServerState::Connected
        };
        // A user's own server connecting first doesn't end the wait.
        let servers = vec![
            status("notes", McpServerState::Connected),
            status(super::SERVER, state),
        ];
        let pending: PendingMcpStatus = Box::pin(std::future::ready(Ok(servers)));
        Some(pending)
    };
    assert!(connected_within(ask, Duration::from_secs(10)).await);
    assert_eq!(asked, 3);
}

/// A pending server waits to the total deadline, while a lost process is refused.
#[tokio::test(start_paused = true)]
async fn a_harness_that_never_connects_holds_its_first_message_only_so_long() {
    let ask = || {
        let servers = vec![status(super::SERVER, McpServerState::Pending)];
        let pending: PendingMcpStatus = Box::pin(std::future::ready(Ok(servers)));
        Some(pending)
    };
    let before = tokio::time::Instant::now();
    assert!(!connected_within(ask, Duration::from_secs(10)).await);
    assert!(before.elapsed() >= Duration::from_secs(10));
    assert!(!connected_within(|| None, Duration::from_secs(10)).await);
}

#[tokio::test]
async fn every_session_is_told_how_a_chart_block_draws_a_chart() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    for harness in [HarnessId::ClaudeCode, HarnessId::Codex, HarnessId::Pi] {
        let mut own = SpawnSettings::new(top.path());
        own.append_system_prompt = Some("The repository's own words.".to_owned());
        let settings = decorate(
            &shared,
            workspace(),
            Some(caller(harness, Lineage::ROOT)),
            own,
        );
        let prompt = settings.append_system_prompt.unwrap_or_default();
        assert!(
            prompt.starts_with("The repository's own words."),
            "{harness:?}: {prompt}"
        );
        assert!(
            prompt.contains(ensemblr_chart::INSTRUCTIONS),
            "{harness:?}: {prompt}"
        );
    }
}

/// Checks that only launches offering the control plan tool hide the native tools.
#[tokio::test]
async fn native_plan_mode_tools_depend_on_the_wired_plan_tool() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let root = caller(HarnessId::ClaudeCode, Lineage::ROOT);
    let settings = || SpawnSettings::new(top.path());
    assert!(!decorate(&shared, workspace(), Some(root), settings()).native_plan_mode);
    let failed = super::decorate_with_token(&shared, workspace(), Some(root), settings(), |_| None);
    assert!(failed.native_plan_mode);
    assert_eq!(failed.mcp_configs, [] as [String; 0]);
    let mut leaf = root;
    leaf.lineage.depth = 2;
    let restricted = decorate(&shared, workspace(), Some(leaf), settings());
    assert!(restricted.native_plan_mode);
    assert_eq!(restricted.mcp_configs.len(), 1);
    server::stopping(&shared);
    assert!(decorate(&shared, workspace(), Some(root), settings()).native_plan_mode);
    shared.close();
}

/// Whether `session` on Pi can plan, launched with `settings`.
async fn pi_plans(
    shared: &Shared,
    caller: Caller,
    settings: &SpawnSettings,
    session: &mut dyn ensemblr_harness::Session,
) -> bool {
    let wired = super::pi_wired(settings);
    super::plan_tool_connected(shared, (caller.session, HarnessId::Pi), wired, session).await
}

/// A fake Harness's session in `top`, which Pi's check never asks.
async fn fake_session(top: &std::path::Path) -> impl ensemblr_harness::Session + use<> {
    use ensemblr_fake_harness::{FakeBackend, FakeConfig, Script};
    use ensemblr_harness::{Backend as _, SessionStart};
    let hello = r#"{"step":"text","literal":"Hello"}"#;
    let script = Script::parse(std::path::Path::new("hello.jsonl"), hello).unwrap();
    let scripts = std::collections::BTreeMap::from([("hello".to_owned(), script)]);
    let mut settings = SpawnSettings::new(top);
    settings.model = Some("hello".to_owned());
    FakeBackend::new(FakeConfig::new(scripts))
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap()
}

/// Pi planning stops when either launch file disappears, without recreating it.
#[tokio::test]
async fn pi_planning_requires_both_launch_files() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let mut session = fake_session(top.path()).await;
    let caller = caller(HarnessId::Pi, Lineage::ROOT);
    let launch = || {
        let settings = SpawnSettings::new(top.path());
        decorate(&shared, workspace(), Some(caller), settings)
    };
    let settings = launch();
    assert!(pi_plans(&shared, caller, &settings, &mut session).await);
    let tools = variable(&settings.environment, TOOLS_FILE).unwrap();
    std::fs::remove_file(tools).unwrap();
    assert!(!pi_plans(&shared, caller, &settings, &mut session).await);
    let settings = launch();
    assert!(pi_plans(&shared, caller, &settings, &mut session).await);
    std::fs::remove_file(&settings.extensions[0]).unwrap();
    assert!(!pi_plans(&shared, caller, &settings, &mut session).await);
    shared.close();
}

/// A sub-agent may not submit a plan and writes it in its final message
/// (ADR 0223), so its planning turn is let through on every Harness.
#[tokio::test]
async fn a_planning_sub_agent_is_let_through_on_every_harness() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let mut session = fake_session(top.path()).await;
    for harness in [
        HarnessId::ClaudeCode,
        HarnessId::Codex,
        HarnessId::Pi,
        HarnessId::Muse,
    ] {
        for depth in [1, 2] {
            let mut sub = caller(harness, Lineage::ROOT);
            sub.lineage.depth = depth;
            let settings = SpawnSettings::new(top.path());
            let settings = decorate(&shared, workspace(), Some(sub), settings);
            let connected = super::plan_tool_connected(
                &shared,
                (sub.session, harness),
                super::pi_wired(&settings),
                &mut session,
            )
            .await;
            assert!(connected, "{harness:?} at depth {depth}");
        }
    }
    shared.close();
}

/// A launch that couldn't be wired isn't ready on files an earlier one left
/// behind: with no server to call, with a tools file that can't be removed,
/// and with one that is there but couldn't be written.
#[tokio::test]
async fn pi_files_left_behind_do_not_make_an_unwired_launch_ready() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let mut session = fake_session(top.path()).await;
    let caller = caller(HarnessId::Pi, Lineage::ROOT);
    let settings = || SpawnSettings::new(top.path());
    let wired = decorate(&shared, workspace(), Some(caller), settings());
    let tools = std::path::PathBuf::from(variable(&wired.environment, TOOLS_FILE).unwrap());
    let directory = tools.parent().unwrap();
    let mode = |path: &std::path::Path, mode| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    };

    mode(directory, 0o500);
    let no_token =
        super::decorate_with_token(&shared, workspace(), Some(caller), settings(), |_| None);
    assert!(tools.is_file(), "the unlink failed");
    assert!(!pi_plans(&shared, caller, &no_token, &mut session).await);

    mode(&tools, 0o400);
    let unwritten = decorate(&shared, workspace(), Some(caller), settings());
    assert!(tools.is_file());
    assert_eq!(unwritten.extensions, [] as [std::path::PathBuf; 0]);
    assert!(!pi_plans(&shared, caller, &unwritten, &mut session).await);

    mode(&tools, 0o600);
    mode(directory, 0o700);
    let again = decorate(&shared, workspace(), Some(caller), settings());
    assert!(pi_plans(&shared, caller, &again, &mut session).await);
    shared.close();
}

/// Planning waits for a pending plan server to connect instead of refusing its first report.
#[tokio::test(start_paused = true)]
async fn planning_waits_through_pending_reports_until_connected() {
    use ensemblr_fake_harness::{FakeBackend, FakeConfig, FakeJournal};
    use ensemblr_harness::{Backend as _, SessionStart};
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let journal = FakeJournal::default();
    journal.plan_tool_reports(vec![
        McpServerState::Pending,
        McpServerState::Pending,
        McpServerState::Connected,
    ]);
    let backend = FakeBackend::new(FakeConfig {
        journal: Some(journal.clone()),
        ..FakeConfig::new(std::collections::BTreeMap::from([(
            "hello".to_owned(),
            ensemblr_fake_harness::Script::parse(
                std::path::Path::new("hello.jsonl"),
                r#"{"step":"text","literal":"Hello"}"#,
            )
            .unwrap(),
        )]))
    });
    let mut settings = SpawnSettings::new(top.path());
    settings.model = Some("hello".to_owned());
    let mut session = backend
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();
    let before = tokio::time::Instant::now();
    let id = caller(HarnessId::Fake, Lineage::ROOT).session;
    assert!(super::plan_tool_connected(&shared, (id, HarnessId::Fake), false, &mut session).await);
    assert_eq!(journal.plan_queries(), 3);
    assert_eq!(before.elapsed(), super::READY_POLL * 2);
    shared.close();
}

/// A server the Harness doesn't list yet is asked for again, until the deadline.
#[tokio::test(start_paused = true)]
async fn a_server_missing_from_a_report_is_asked_for_again() {
    let mut asked = 0;
    let connected = connected_within(
        || {
            asked += 1;
            let servers = if asked < 3 {
                Vec::new()
            } else {
                vec![status(super::SERVER, McpServerState::Connected)]
            };
            Some(Box::pin(std::future::ready(Ok(servers))) as PendingMcpStatus)
        },
        super::READY_WAIT,
    )
    .await;
    assert!(connected);
    assert_eq!(asked, 3);

    let before = tokio::time::Instant::now();
    let never_listed = || Some(Box::pin(std::future::ready(Ok(Vec::new()))) as PendingMcpStatus);
    assert!(!connected_within(never_listed, super::READY_WAIT).await);
    assert_eq!(before.elapsed(), super::READY_WAIT);
}

/// A definitive failure or a status that can't be asked for is refused without polling.
#[tokio::test(start_paused = true)]
async fn terminal_plan_connection_reports_are_refused_immediately() {
    for state in [
        McpServerState::Failed,
        McpServerState::Disabled,
        McpServerState::NeedsAuth,
        McpServerState::Other("unknown".to_owned()),
    ] {
        let mut asked = 0;
        let before = tokio::time::Instant::now();
        let connected = connected_within(
            || {
                asked += 1;
                Some(Box::pin(std::future::ready(Ok(vec![status(
                    super::SERVER,
                    state.clone(),
                )]))) as PendingMcpStatus)
            },
            super::READY_WAIT,
        )
        .await;
        assert!(!connected);
        assert_eq!(asked, 1);
        assert_eq!(before.elapsed(), Duration::ZERO);
    }
    assert!(!connected_within(|| None, super::READY_WAIT).await);
}

/// An unanswered status request is bounded by the same readiness timeout.
#[tokio::test(start_paused = true)]
async fn an_unanswered_plan_status_is_bounded_by_the_readiness_deadline() {
    let before = tokio::time::Instant::now();
    assert!(!connected_within(|| Some(Box::pin(std::future::pending())), super::READY_WAIT).await);
    assert_eq!(before.elapsed(), super::READY_WAIT);
}

/// What a launch of `lineage` lets its process do with the memory, in
/// `fixture`'s Workspace, with the Harness's own memory `native`.
fn settled(fixture: &Fixture, lineage: Lineage, native: bool) -> MemoryUse {
    let mut settings = SpawnSettings::new(&fixture.worktree);
    settings.native_memory = native;
    let mut seen = None;
    let _launched = super::decorate_with_token(
        &fixture.shared,
        fixture.workspace,
        Some(caller(HarnessId::ClaudeCode, lineage)),
        settings,
        |origin| {
            seen = Some(origin.memory);
            None
        },
    );
    seen.unwrap()
}

#[tokio::test]
async fn who_may_save_is_settled_at_launch() {
    let fixture = Fixture::new().await;
    server::started(&fixture.shared);
    let opened = |lineage| fixture.session(lineage, SessionModes::OFF);
    let spawned =
        |parent: SessionId, of: &Lineage, kind| Lineage::spawned(parent, Some(of), true, kind);
    let user = Lineage::ROOT;
    let user_id = opened(user);
    let manager = spawned(user_id, &user, SpawnKind::Child);
    let manager_id = opened(manager);
    let automation = picked_up_lineage();
    let automation_id = opened(automation);
    let review = Lineage {
        spawn: Some(SpawnKind::Review),
        ..Lineage::ROOT
    };
    let review_id = opened(review);
    let started_by_a_task = Lineage {
        spawn: Some(SpawnKind::Peer),
        ..Lineage::ROOT
    };
    let unrecorded = SessionId::from_uuid(uuid::Uuid::from_u128(99));

    let cases = [
        ("the user's root", user, MemoryUse::Everywhere),
        (
            "a peer",
            spawned(user_id, &user, SpawnKind::Peer),
            MemoryUse::Repository,
        ),
        ("a Manager", manager, MemoryUse::Repository),
        (
            "a Leaf",
            spawned(manager_id, &manager, SpawnKind::Child),
            MemoryUse::Repository,
        ),
        ("a Task's root", started_by_a_task, MemoryUse::Repository),
        ("the app's review", review, MemoryUse::Recall),
        (
            "an agent's review",
            spawned(user_id, &user, SpawnKind::Review),
            MemoryUse::Recall,
        ),
        (
            "a review's child",
            spawned(review_id, &review, SpawnKind::Child),
            MemoryUse::Recall,
        ),
        ("an automation's root", automation, MemoryUse::Recall),
        (
            "its child",
            spawned(automation_id, &automation, SpawnKind::Child),
            MemoryUse::Recall,
        ),
        (
            "its peer",
            spawned(automation_id, &automation, SpawnKind::Peer),
            MemoryUse::Recall,
        ),
        (
            "a child of no recorded parent",
            spawned(unrecorded, &user, SpawnKind::Child),
            MemoryUse::Recall,
        ),
        (
            "a sub-agent with no proven root",
            Lineage::spawned(user_id, None, true, SpawnKind::Child),
            MemoryUse::Recall,
        ),
    ];
    for (who, lineage, expected) in cases {
        assert_eq!(settled(&fixture, lineage, false), expected, "{who}");
        assert_eq!(settled(&fixture, lineage, true), MemoryUse::Off, "{who}");
    }
}

#[tokio::test]
async fn a_terminals_and_a_concierge_tasks_tokens_have_no_part_in_the_memory() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let registry = server::registry(&shared);
    let terminal = registry.terminal(workspace(), "ws:1:run").unwrap();
    let task = registry
        .mint_concierge("task-1", "Title", Vec::new())
        .unwrap();

    let terminal = registry.resolve(&terminal.hex()).unwrap();
    let task = registry.resolve(&task.hex()).unwrap();

    assert_eq!(terminal.memory, MemoryUse::Off);
    assert_eq!(task.memory, MemoryUse::Off);
    shared.close();
}
