//! What the control layer adds to every process that may call it (Builder
//! A; phase 12's §3.9): a Session's Harness gets its token and
//! `ENSEMBLR_CONTROL_*` after every other environment layer, the MCP
//! config that names the variable (never the value), the role playbook,
//! the staged `ensemblr` skill and, on Pi, the extension and its tools
//! file; an interactive shell or Terminal agent gets the Workspace's
//! terminal origin. No token ever goes on a command line.
//!
//! - Claude Code (and the fake, which plays its shape): one `--mcp-config`
//!   with an `http` server whose header is `Bearer ${ENSEMBLR_CONTROL_TOKEN}`
//!   and a day-long timeout; `Agent` and `Task` taken away unless the root
//!   delegates natively.
//! - Codex: the same server with `bearer_token_env_var` and a day-long
//!   `tool_timeout_sec`, so Codex never writes the token into its rollout;
//!   multi-agent off unless native.
//! - Pi: the staged extension and a 0600 tools file cut by the same
//!   decision as `tools/list`.
//! - A Terminal agent: Claude's `--mcp-config`, Codex's `-c` keys, Vibe's
//!   `VIBE_MCP_SERVERS`, all naming the variable.

mod stage;

use std::ffi::{OsStr, OsString};
use std::time::Duration;

use ensemblr_control::audience::{Audience, Features};
use ensemblr_control::describe;
use ensemblr_control::origin::{Origin, OriginKind, Token};
use ensemblr_core::control::{Delegation, Lineage};
use ensemblr_core::terminal::{TerminalKind, TuiHarness};
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_harness::{McpServerState, PendingMcpStatus, Session, SpawnSettings};
use ensemblr_policy::Spelling;
use serde_json::json;

use super::server::{self, Endpoint};
use crate::shared::Shared;

/// The server's URL.
pub(crate) const URL: &str = "ENSEMBLR_CONTROL_URL";
/// The process's token.
pub(crate) const TOKEN: &str = "ENSEMBLR_CONTROL_TOKEN";
/// `orchestrator` at depth 0, `subagent` below (Q20).
pub(crate) const ROLE: &str = "ENSEMBLR_CONTROL_ROLE";
/// `0` to `2`.
pub(crate) const DEPTH: &str = "ENSEMBLR_CONTROL_DEPTH";
/// `app.experimental.tuiHarnesses`, `0` or `1`.
pub(crate) const TUI_HARNESSES: &str = "ENSEMBLR_CONTROL_TUI_HARNESSES";
/// `app.experimental.architectureDiagram`, `0` or `1`.
pub(crate) const ARCHITECTURE: &str = "ENSEMBLR_CONTROL_ARCHITECTURE";
/// Pi's tools file.
pub(crate) const TOOLS_FILE: &str = "ENSEMBLR_CONTROL_TOOLS_FILE";

/// Claude Code waits for no MCP server before its first turn: the daemon
/// waits for its own ([`ready`]), and a user's slow server never holds a
/// turn.
const MCP_STARTUP_WAIT: (&str, &str) = ("CLAUDE_CODE_MCP_STARTUP_WAIT_MS", "0");

/// The MCP server's name in every Harness's config.
pub(crate) const SERVER: &str = "ensemblr";

/// A day, the longest a blocking call may hold the Harness's MCP client.
const DAY: Duration = Duration::from_hours(24);

/// The longest the daemon waits for a Harness to connect to its server
/// before the first message.
const READY_WAIT: Duration = Duration::from_secs(10);

/// How often [`ready`] asks while it waits.
const READY_POLL: Duration = Duration::from_millis(100);

/// The Session a Harness process is started for (the lead's, frozen): set
/// on `sessions::launch::Launch` by every path that starts one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Caller {
    /// The Session.
    pub(crate) session: SessionId,
    /// Its Harness.
    pub(crate) harness: HarnessId,
    /// Where it sits in its delegation tree.
    pub(crate) lineage: Lineage,
}

/// `settings` for `caller`'s Harness in `workspace`, with what the control
/// layer adds; `None` is a launch the control layer doesn't serve. A
/// daemon whose server didn't start, or that has no randomness for a
/// token, starts the Harness without its tools, and says so.
pub(crate) fn decorate(
    shared: &Shared,
    workspace: WorkspaceId,
    caller: Option<Caller>,
    settings: SpawnSettings,
) -> SpawnSettings {
    let Some(caller) = caller else {
        return settings;
    };
    let settings = appended(settings, ensemblr_chart::INSTRUCTIONS);
    let Some(endpoint) = server::endpoint(shared) else {
        tracing::warn!(session = %caller.session, "the control server isn't listening: the Session starts without its tools");
        return settings;
    };
    let origin = Origin {
        kind: OriginKind::Session {
            session: caller.session,
            harness: caller.harness,
        },
        workspace: Some(workspace),
        lineage: caller.lineage,
        has_chat_tab: true,
        spelling: Spelling::of(caller.harness),
    };
    let audience = endpoint.dispatch.audience(&origin);
    let Some(token) = server::registry(shared).mint(origin) else {
        return settings;
    };
    wire(shared, &endpoint, caller, audience, token, settings)
}

/// `settings` with the Harness's share of the control layer.
fn wire(
    shared: &Shared,
    endpoint: &Endpoint,
    caller: Caller,
    audience: Audience,
    token: Token,
    mut settings: SpawnSettings,
) -> SpawnSettings {
    let spelling = Spelling::of(caller.harness);
    let playbook = describe::instructions(&audience, spelling);
    settings = appended(settings, &playbook);
    settings.native_subagents = caller.lineage.delegation == Delegation::Native;
    if settings.skills.is_none() {
        settings.skills = stage::plugin(shared);
    }
    let mut tools_file = None;
    match caller.harness {
        HarnessId::ClaudeCode | HarnessId::Fake => {
            settings.mcp_configs.push(claude_config(&endpoint.url));
        }
        HarnessId::Codex => settings.mcp_configs.push(codex_config(&endpoint.url)),
        HarnessId::Pi => {
            let extension = stage::pi_extension(shared);
            let tools = stage::tools_file(shared, caller.session, audience);
            if let (Some(extension), Some(tools)) = (extension, tools) {
                settings.extensions.push(extension);
                tools_file = Some(tools);
            }
        }
    }
    // Last, over every layer, so nothing a user or repository sets wins.
    settings.environment.extend(variables(
        &endpoint.url,
        token,
        &caller.lineage,
        audience.features,
    ));
    if let Some(file) = tools_file {
        settings
            .environment
            .push((TOOLS_FILE.into(), Some(file.into_os_string())));
    }
    settings
}

/// `settings` with `paragraph` after the extra system prompt it has, if
/// `paragraph` says anything. Only that prompt: nothing narrows where the
/// Harness reads its settings (ADR 0001).
fn appended(mut settings: SpawnSettings, paragraph: &str) -> SpawnSettings {
    if !paragraph.is_empty() {
        settings.append_system_prompt = Some(match settings.append_system_prompt.take() {
            Some(own) => format!("{own}\n\n{paragraph}"),
            None => paragraph.to_owned(),
        });
    }
    settings
}

/// The variables every process that calls the server gets.
fn variables(
    url: &str,
    token: Token,
    lineage: &Lineage,
    features: Features,
) -> Vec<(OsString, Option<OsString>)> {
    let flag = |on: bool| if on { "1" } else { "0" };
    let role = if lineage.depth == 0 {
        "orchestrator"
    } else {
        "subagent"
    };
    [
        (URL, url.to_owned()),
        (TOKEN, token.hex()),
        (ROLE, role.to_owned()),
        (DEPTH, lineage.depth.to_string()),
        (TUI_HARNESSES, flag(features.tui_harnesses).to_owned()),
        (ARCHITECTURE, flag(features.architecture_diagram).to_owned()),
        (MCP_STARTUP_WAIT.0, MCP_STARTUP_WAIT.1.to_owned()),
    ]
    .into_iter()
    .map(|(name, value)| (OsString::from(name), Some(OsString::from(value))))
    .collect()
}

/// Claude Code's `--mcp-config`: the variable's name in the header, never
/// its value, and a day-long timeout for the blocking ops.
pub(crate) fn claude_config(url: &str) -> String {
    json!({"mcpServers": {SERVER: {
        "type": "http",
        "url": format!("{url}/mcp"),
        "headers": {"Authorization": format!("Bearer ${{{TOKEN}}}")},
        "timeout": u64::try_from(DAY.as_millis()).unwrap_or(u64::MAX),
    }}})
    .to_string()
}

/// Codex's server: the token read from the variable Codex names, no
/// header, so its rollout never holds the token.
pub(crate) fn codex_config(url: &str) -> String {
    json!({"mcpServers": {SERVER: {
        "type": "http",
        "url": format!("{url}/mcp"),
        "bearer_token_env_var": TOKEN,
        "tool_timeout_sec": DAY.as_secs(),
    }}})
    .to_string()
}

/// `session`'s Harness process ended: its token goes, and its tools file.
pub(crate) fn released(shared: &Shared, session: SessionId) {
    if server::registry(shared).release_session(session) {
        stage::forget_tools(shared, session);
    }
}

/// `workspace` was archived or deleted: its terminals' token goes.
pub(crate) fn workspace_closed(shared: &Shared, workspace: WorkspaceId) {
    server::registry(shared).release_workspace(workspace);
}

/// What an interactive shell or a Terminal agent gets: the variables, the
/// arguments a Terminal agent adds after its own, and Vibe's servers.
#[derive(Debug, Default)]
pub(crate) struct TerminalControl {
    /// Set over the terminal's environment, last.
    pub(crate) environment: Vec<(OsString, Option<OsString>)>,
    /// Added after the Terminal agent's own arguments.
    pub(crate) arguments: Vec<OsString>,
}

/// The control layer's share of a `kind` terminal of `workspace`: `None`
/// for a script (Q7) or while the server isn't listening.
pub(crate) fn terminal(
    shared: &Shared,
    workspace: WorkspaceId,
    kind: &TerminalKind,
) -> Option<TerminalControl> {
    let agent = match kind {
        TerminalKind::Shell { .. } => None,
        TerminalKind::Agent { harness } => Some(*harness),
        TerminalKind::Setup | TerminalKind::Run { .. } => return None,
    };
    let endpoint = server::endpoint(shared)?;
    let tree = format!("ws:{workspace}:{}", server::run_id(shared));
    let registry = server::registry(shared);
    let token = registry.terminal(workspace, &tree)?;
    let origin = registry.resolve(&token.hex())?;
    let audience = endpoint.dispatch.audience(&origin);
    let mut control = TerminalControl {
        environment: variables(&endpoint.url, token, &Lineage::ROOT, audience.features),
        arguments: Vec::new(),
    };
    match agent {
        Some(TuiHarness::Claude) => {
            control
                .arguments
                .push(format!("--mcp-config={}", claude_config(&endpoint.url)).into());
            let playbook = describe::instructions(&audience, Spelling::Bare);
            // `--flag=value`, so the path stays one argument.
            let files = [
                (
                    "--append-system-prompt-file=",
                    stage::playbook(shared, workspace, &playbook),
                ),
                ("--plugin-dir=", stage::plugin(shared)),
            ];
            for (flag, path) in files {
                if let Some(path) = path {
                    control
                        .arguments
                        .push([OsStr::new(flag), path.as_os_str()].into_iter().collect());
                }
            }
        }
        Some(TuiHarness::Codex) => {
            let keys = [
                format!("mcp_servers.{SERVER}.url=\"{}/mcp\"", endpoint.url),
                format!("mcp_servers.{SERVER}.bearer_token_env_var=\"{TOKEN}\""),
                format!("mcp_servers.{SERVER}.tool_timeout_sec={}", DAY.as_secs()),
            ];
            for key in keys {
                control.arguments.extend(["-c".into(), key.into()]);
            }
        }
        Some(TuiHarness::Vibe) => {
            let servers = json!([{
                "name": SERVER,
                "transport": "streamable-http",
                "url": format!("{}/mcp", endpoint.url),
                "api_key_env": TOKEN,
                "tool_timeout_sec": DAY.as_secs(),
            }]);
            control
                .environment
                .push(("VIBE_MCP_SERVERS".into(), Some(servers.to_string().into())));
        }
        None => {}
    }
    Some(control)
}

/// Waits, before a new Harness's first message, until it has connected to
/// the control server, at most [`READY_WAIT`]; then the message goes
/// anyway, and the wait says so. A Harness that reports no MCP status (Pi,
/// whose tools come from its extension, and the fake) doesn't wait.
///
/// `sessions/open.rs` and `sessions/branch.rs` call it between the
/// Harness's start and the actor's.
pub(crate) async fn ready(session: &mut impl Session, harness: HarnessId) {
    if !matches!(harness, HarnessId::ClaudeCode | HarnessId::Codex) {
        return;
    }
    let asked = || session.request_mcp_status().ok();
    if !connected_within(asked, READY_WAIT).await {
        tracing::warn!(
            harness = harness.word(),
            "the Harness didn't connect to the control server in time; the message goes anyway"
        );
    }
}

/// Asks through `ask` every [`READY_POLL`] until the answer has the
/// control server connected, or `ask` has nothing to ask (the process
/// went), for at most `within`; whether it connected in time.
async fn connected_within(
    mut ask: impl FnMut() -> Option<PendingMcpStatus>,
    within: Duration,
) -> bool {
    let waiting = async {
        while let Some(pending) = ask() {
            let connected = pending.await.is_ok_and(|servers| {
                servers.iter().any(|server| {
                    server.name == SERVER && server.state == McpServerState::Connected
                })
            });
            if connected {
                return;
            }
            tokio::time::sleep(READY_POLL).await;
        }
    };
    tokio::time::timeout(within, waiting).await.is_ok()
}

#[cfg(test)]
mod tests;
