//! What the control layer adds to every process that may call it (Builder
//! A; phase 12's §3.9): a Session's Harness gets its token and
//! `ENSEMBLR_CONTROL_*` after every other environment layer, the MCP
//! config that names the variable (never the value), the role playbook,
//! the staged `ensemblr` skill and, on Pi, the extension and its tools
//! file; an interactive shell gets the Workspace's terminal origin. No token ever goes on a command line.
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

mod stage;

use std::ffi::OsString;
use std::time::Duration;

use ensemblr_control::audience::{Audience, MemoryUse};
use ensemblr_control::origin::{Origin, OriginKind, Token};
use ensemblr_control::{Op, describe, policy};
use ensemblr_core::control::{Delegation, Lineage, SpawnKind};
use ensemblr_core::terminal::TerminalKind;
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
    decorate_with_token(shared, workspace, caller, settings, |origin| {
        server::registry(shared).mint(origin)
    })
}

/// Adds the caller's agent mark (ADR 0237), and the available control tools
/// after obtaining a token for the caller. The mark goes on even when the
/// server isn't listening. The tools file an earlier launch left goes first,
/// so none outlives its process.
fn decorate_with_token(
    shared: &Shared,
    workspace: WorkspaceId,
    caller: Option<Caller>,
    settings: SpawnSettings,
    mint: impl FnOnce(Origin) -> Option<Token>,
) -> SpawnSettings {
    let Some(caller) = caller else {
        return settings;
    };
    stage::forget_tools(shared, caller.session);
    let mut settings = appended(settings, ensemblr_chart::INSTRUCTIONS);
    settings
        .environment
        .push(crate::agent_mark::for_session(shared, caller.session));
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
        memory: memory_use(shared, &caller, &settings),
    };
    let audience = endpoint.dispatch.audience(&origin);
    let Some(token) = mint(origin) else {
        return settings;
    };
    wire(shared, &endpoint, caller, audience, token, settings)
}

/// What `caller`'s process may do with the shared memory, settled here for
/// as long as it runs: nothing with its own memory on; recall alone for a
/// review or an automation's Session and whatever one started; all
/// repositories for a Session the user opened; its repository for the rest.
fn memory_use(shared: &Shared, caller: &Caller, settings: &SpawnSettings) -> MemoryUse {
    if settings.native_memory {
        MemoryUse::Off
    } else if unattended(shared, caller) {
        MemoryUse::Recall
    } else if caller.lineage.depth == 0 && caller.lineage.spawn.is_none() {
        MemoryUse::Everywhere
    } else {
        MemoryUse::Repository
    }
}

/// Whether `caller`, or any Session above it, is a review or an
/// automation's. One whose chain can't be proven counts as one: a parent no
/// longer recorded, or a sub-agent with no proven root.
fn unattended(shared: &Shared, caller: &Caller) -> bool {
    let restricted = |lineage: &Lineage| {
        lineage.spawn == Some(SpawnKind::Review)
            || lineage.automation.is_some()
            || (lineage.depth > 0 && lineage.root.is_none())
    };
    if restricted(&caller.lineage) {
        return true;
    }
    let Some(parent) = caller.lineage.parent else {
        return false;
    };
    let records = shared.state.records();
    std::iter::once(parent)
        .chain(super::dispatch::look::above(&records, parent))
        .any(|id| {
            records
                .session(id)
                .is_none_or(|(_, record)| restricted(&record.lineage))
        })
}

/// `settings` with the Harness's share of the control layer. Its variables go
/// last, over every layer, so nothing a user or repository sets wins.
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
    if matches!(caller.harness, HarnessId::ClaudeCode | HarnessId::Fake) {
        settings.native_plan_mode = !policy::listed(&audience, Op::ExitPlanMode);
    }
    settings
        .skills
        .extend(stage::plugins(shared, caller.harness));
    let mut tools_file = None;
    match caller.harness {
        HarnessId::ClaudeCode | HarnessId::Muse | HarnessId::Fake => {
            settings.mcp_configs.push(claude_config(&endpoint.url));
        }
        HarnessId::Codex => settings.mcp_configs.push(codex_config(&endpoint.url)),
        HarnessId::Pi => {
            let extension = stage::pi_extension(shared);
            let tools = extension
                .as_ref()
                .and_then(|_| stage::tools_file(shared, caller.session, audience));
            if let (Some(extension), Some(tools)) = (extension, tools) {
                settings.extensions.push(extension);
                tools_file = Some(tools);
            }
        }
    }
    settings
        .environment
        .extend(variables(&endpoint.url, token, &caller.lineage));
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
fn variables(url: &str, token: Token, lineage: &Lineage) -> Vec<(OsString, Option<OsString>)> {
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
        (MCP_STARTUP_WAIT.0, MCP_STARTUP_WAIT.1.to_owned()),
    ]
    .into_iter()
    .map(|(name, value)| (OsString::from(name), Some(OsString::from(value))))
    .collect()
}

/// Claude Code's `--mcp-config`: the variable's name in the header, never
/// its value, and a day-long timeout for the blocking ops. Muse Code takes
/// the same shape, which its driver translates.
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

/// The control layer's share of a `kind` terminal of `workspace`, set over
/// its environment last: an interactive shell's terminal origin. `None`
/// for a script (Q7) or while the server isn't listening.
pub(crate) fn terminal(
    shared: &Shared,
    workspace: WorkspaceId,
    kind: &TerminalKind,
) -> Option<Vec<(OsString, Option<OsString>)>> {
    if !matches!(kind, TerminalKind::Shell { .. }) {
        return None;
    }
    let endpoint = server::endpoint(shared)?;
    let tree = format!("ws:{workspace}:{}", server::run_id(shared));
    let token = server::registry(shared).terminal(workspace, &tree)?;
    Some(variables(&endpoint.url, token, &Lineage::ROOT))
}

/// Waits, before a new Harness's first message, until it has connected to
/// the control server, at most [`READY_WAIT`]; then the message goes
/// anyway, and the wait says so. A Harness that reports no MCP status (Pi,
/// whose tools come from its extension, and the fake) doesn't wait.
///
/// `sessions/open.rs` and `sessions/branch.rs` call it between the
/// Harness's start and the actor's.
pub(crate) async fn ready(session: &mut dyn Session, harness: HarnessId) {
    if !matches!(
        harness,
        HarnessId::ClaudeCode | HarnessId::Codex | HarnessId::Muse
    ) {
        return;
    }
    let asked = || session.request_mcp_status().ok();
    if !connected_within(asked, READY_WAIT).await {
        tracing::warn!(
            harness = harness.word(),
            "the Harness is not connected to the control server; the message goes anyway"
        );
    }
}

/// Whether the launch that made `settings` gave Pi Ensemblr's extension and
/// its tools file, as [`decorate`] says by naming the file. Its process keeps
/// the answer: files an earlier launch left behind say nothing of it.
pub(crate) fn pi_wired(settings: &SpawnSettings) -> bool {
    settings
        .environment
        .iter()
        .any(|(name, value)| name == TOOLS_FILE && value.is_some())
}

/// Whether Session `id` on `harness` can reach Ensemblr's plan tool through
/// its live `session`: Pi, which reports no MCP server, when its launch was
/// `pi_wired` and both files are still in `shared`'s data directory, any other
/// Harness when it reports the control server connected within [`READY_WAIT`].
pub(crate) async fn plan_tool_connected(
    shared: &Shared,
    (id, harness): (SessionId, HarnessId),
    pi_wired: bool,
    session: &mut dyn Session,
) -> bool {
    if harness == HarnessId::Pi {
        return pi_wired && stage::pi_files(shared, id);
    }
    connected_within(|| session.request_mcp_status().ok(), READY_WAIT).await
}

/// Asks through `ask` every [`READY_POLL`] until the answer has the
/// control server connected, for at most `within`. Returns false immediately
/// for a terminal state or a failed request; a server that is Pending, or
/// that the Harness doesn't list yet, is asked for again.
async fn connected_within(
    mut ask: impl FnMut() -> Option<PendingMcpStatus>,
    within: Duration,
) -> bool {
    let waiting = async {
        loop {
            let Some(pending) = ask() else {
                return false;
            };
            let Ok(servers) = pending.await else {
                return false;
            };
            match servers
                .iter()
                .find(|server| server.name == SERVER)
                .map(|server| &server.state)
            {
                Some(McpServerState::Connected) => return true,
                Some(McpServerState::Pending) | None => tokio::time::sleep(READY_POLL).await,
                _ => return false,
            }
        }
    };
    tokio::time::timeout(within, waiting).await.unwrap_or(false)
}

#[cfg(test)]
pub(crate) mod tests;
