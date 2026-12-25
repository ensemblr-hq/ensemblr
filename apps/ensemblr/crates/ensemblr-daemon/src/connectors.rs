//! A Session's Connectors (ADR 0145): the MCP servers its Harness loads,
//! listed in its feed's detail (`SessionDetail::mcp_servers`), and the
//! user's setting for each, kept for the Session alone in the local table
//! `session_connectors` (server names are per Machine, as linked
//! directories' paths are). The gate reads the settings from the
//! Session's `Facts` (`fold::rules`); nothing narrows what the Harness
//! loads (ADR 0104).
//!
//! The list comes from the Harness when it says: a full status report
//! after each `Init` ([`after_init`]), the `Init`'s own names and words
//! until it answers. Before the Harness starts, it is what the
//! repository's `.mcp.json` names ([`config`]), status unknown, or no
//! list yet when that names nothing.

mod config;
mod fold;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::connector::{ConnectorChoices, ConnectorRule, ConnectorSetting};
use ensemblr_core::{HarnessId, SessionId};
use ensemblr_harness::{McpServerState, McpServerStatus, PendingMcpStatus, mcp_tool_prefix};
use ensemblr_protocol::{AgentFailure, AgentResponse, Failure, McpServerInfo, Response};
use rusqlite::params;

pub(crate) use self::fold::{lock, of_init};
use crate::shared::Shared;
use crate::workspaces;

/// The local table (the store's `LOCAL_V12`). A server it doesn't name is
/// Allowed, so Allowed is never written.
pub(crate) const LOCAL: &str = r"
CREATE TABLE session_connectors (
    session TEXT NOT NULL,
    server TEXT NOT NULL,
    setting TEXT NOT NULL,
    PRIMARY KEY (session, server)
) STRICT;
";

/// How often a report with a server still starting is asked again.
const SETTLE_POLL: Duration = Duration::from_secs(2);

/// How many times, at most.
pub(crate) const SETTLE_TRIES: u32 = 5;

/// `session`'s choices, from the store. One that can't be read is none:
/// every Connector is Allowed, as before the user chose.
pub(crate) fn choices(shared: &Shared, session: SessionId) -> ConnectorChoices {
    shared
        .state
        .store()
        .read(|sql| {
            let mut select = sql.prepare_cached(
                "SELECT server, setting FROM session_connectors WHERE session = ?1",
            )?;
            let rows = select
                .query_map([session.to_string()], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .map_or_else(
            |error| {
                tracing::warn!(%session, %error, "couldn't read a Session's Connector settings");
                ConnectorChoices::new()
            },
            |rows| {
                rows.into_iter()
                    .filter_map(|(server, word)| {
                        ConnectorSetting::from_word(&word).map(|setting| (server, setting))
                    })
                    .collect()
            },
        )
}

/// The gate's rules for `session` on `harness`.
pub(crate) fn rules(shared: &Shared, session: SessionId, harness: HarnessId) -> Vec<ConnectorRule> {
    fold::rules(harness, &choices(shared, session))
}

/// `SetSessionConnector` → `Agent(Connectors)`: kept, handed to the gate
/// at once (the next call meets it, mid-turn too), and shown.
pub(crate) fn set(
    shared: &Arc<Shared>,
    session: SessionId,
    server: &str,
    setting: ConnectorSetting,
) -> Result<Response, Failure> {
    let (_, record) = crate::sessions::recorded(shared, session)?;
    if lock(record.harness).is_some() || server == crate::control::launch::SERVER {
        return Err(Failure::Agent(AgentFailure::ConnectorLocked {
            server: server.to_owned(),
        }));
    }
    keep(shared, session, server, setting)?;
    let rules = rules(shared, session, record.harness);
    shared
        .agent
        .modes
        .change(session, |facts| facts.connectors = rules);
    let servers = match shared.live.hub.session(session) {
        Some(feed) => {
            feed.update_detail(|detail| {
                if let Some(servers) = detail.mcp_servers.as_mut() {
                    for info in servers.iter_mut().filter(|info| info.name == server) {
                        info.setting = setting;
                    }
                }
            });
            feed.detail().mcp_servers.unwrap_or_default()
        }
        None => Vec::new(),
    };
    Ok(Response::Agent(AgentResponse::Connectors { servers }))
}

/// Writes `setting` for `server` in `session`; Allowed deletes the row.
fn keep(
    shared: &Shared,
    session: SessionId,
    server: &str,
    setting: ConnectorSetting,
) -> Result<(), Failure> {
    let session = session.to_string();
    shared
        .state
        .store()
        .local(|sql| {
            if setting == ConnectorSetting::Allowed {
                sql.execute(
                    "DELETE FROM session_connectors WHERE session = ?1 AND server = ?2",
                    params![session, server],
                )?;
            } else {
                sql.execute(
                    "INSERT INTO session_connectors (session, server, setting) VALUES (?1, ?2, ?3) \
                     ON CONFLICT (session, server) DO UPDATE SET setting = excluded.setting",
                    params![session, server, setting.word()],
                )?;
            }
            Ok(())
        })
        .map_err(|error| workspaces::internal(&error))
}

/// What `harness` in `worktree` will load, from its settings: the list a
/// Session shows before its Harness reports.
pub(crate) fn listed(
    shared: &Shared,
    session: SessionId,
    harness: HarnessId,
    worktree: &Path,
) -> Vec<McpServerInfo> {
    let listed = config::listed(harness, worktree);
    fold::of_listed(harness, listed, &choices(shared, session))
}

/// A Session's actor starts: its feed lists what the repository names
/// until the Harness says more. Pi's list is final; for the others an
/// empty one is left unsaid, so the app shows the list as still coming,
/// not as none.
pub(crate) fn starting(shared: &Shared, session: SessionId, harness: HarnessId, worktree: &Path) {
    let Some(feed) = shared.live.hub.session(session) else {
        return;
    };
    if feed.detail().mcp_servers.is_some() {
        return;
    }
    let servers = listed(shared, session, harness, worktree);
    if servers.is_empty() && harness != HarnessId::Pi {
        return;
    }
    feed.update_detail(|detail| detail.mcp_servers = Some(servers));
}

/// The `mcp__<server>__<tool>` names of the tools `report`'s servers
/// annotate read-only and not destructive: the gate passes them while
/// classifying on Claude Code, as Claude Code's own plan mode does.
fn read_only_tools(report: &[McpServerStatus]) -> Vec<String> {
    report
        .iter()
        .flat_map(|server| {
            let prefix = mcp_tool_prefix(&server.name);
            server
                .tools
                .iter()
                .filter(|tool| tool.read_only && !tool.destructive)
                .map(move |tool| format!("{prefix}{}", tool.name))
        })
        .collect()
}

/// After an `Init`, or a refresh: shows the Harness's full report once
/// `pending` answers, and while a server is still starting asks `session`'s
/// actor to ask again, `tries` more times at most.
pub(crate) fn after_init(
    shared: &Arc<Shared>,
    session: SessionId,
    harness: HarnessId,
    pending: PendingMcpStatus,
    tries: u32,
) {
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        let Ok(report) = pending.await else { return };
        // A Harness that lists nothing (Pi, the fake) keeps the
        // repository's list, or now says it has none.
        if report.is_empty() {
            if let Some(feed) = shared.live.hub.session(session) {
                feed.update_detail(|detail| {
                    detail.mcp_servers.get_or_insert_with(Vec::new);
                });
            }
            return;
        }
        shared
            .agent
            .modes
            .annotate(session, read_only_tools(&report));
        let servers = fold::of_status(harness, &report, &choices(&shared, session));
        if let Some(feed) = shared.live.hub.session(session) {
            feed.update_detail(|detail| detail.mcp_servers = Some(servers));
        }
        let starting = report
            .iter()
            .any(|server| server.state == McpServerState::Pending);
        if !starting || tries == 0 {
            return;
        }
        tokio::time::sleep(SETTLE_POLL).await;
        if let Some(commands) = shared.sessions.commands(session) {
            let refresh = crate::sessions::Command::RefreshConnectors { tries: tries - 1 };
            let _gone = commands.send(refresh).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use ensemblr_harness::{McpServerConfig, McpServerState, McpServerStatus, McpTool};

    use super::read_only_tools;

    /// A tool called `name`, annotated `read_only` and `destructive`.
    fn tool(name: &str, read_only: bool, destructive: bool) -> McpTool {
        McpTool {
            name: name.to_owned(),
            description: None,
            read_only,
            destructive,
        }
    }

    #[test]
    fn only_tools_annotated_read_only_and_harmless_are_named_with_their_prefix() {
        let server = McpServerStatus {
            name: "plugin:context-mode:context-mode".to_owned(),
            state: McpServerState::Connected,
            error: None,
            error_code: None,
            scope: None,
            source: None,
            config: McpServerConfig::Http {
                url: "http://localhost".to_owned(),
            },
            tools: vec![
                tool("ctx_search", true, false),
                tool("ctx_execute", false, false),
                tool("ctx_purge", true, true),
            ],
        };

        assert_eq!(
            read_only_tools(&[server]),
            ["mcp__plugin_context-mode_context-mode__ctx_search"]
        );
    }
}
