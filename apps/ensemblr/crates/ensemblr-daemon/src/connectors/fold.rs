//! A Session's Connectors as the panel lists them (ADR 0145), folded from
//! what its Harness said and the user's choices: its full status report
//! (`mcp_status`, Codex's `mcpServerStatus/list`) where it gave one, else
//! its turn's `Init`, else what its settings name, status unknown until it
//! starts. Ensemblr's own control server is never listed: the control
//! layer gates its tools itself.

use ensemblr_core::HarnessId;
use ensemblr_core::connector::{
    ConnectorChoices, ConnectorKind, ConnectorLock, ConnectorRule, ConnectorSetting,
    ConnectorSource, ConnectorStatus,
};
use ensemblr_harness::{McpServerConfig, McpServerState, McpServerStatus, mcp_tool_prefix};
use ensemblr_protocol::McpServerInfo;

use super::config::{Listed, reached_at};
use crate::control::launch::SERVER;

/// Why `harness`'s Connectors can't be set, if they can't: Codex runs a
/// tool its server marks read-only without asking, so the gate never sees
/// it (ADR 0121's open question, settled against Codex here).
pub(crate) const fn lock(harness: HarnessId) -> Option<ConnectorLock> {
    match harness {
        HarnessId::Codex => Some(ConnectorLock::HarnessSkipsGate),
        HarnessId::ClaudeCode | HarnessId::Pi | HarnessId::Muse | HarnessId::Fake => None,
    }
}

/// The gate's rules for `harness` from `choices`: one per Connector set
/// to Ask first or Off, none where the setting is locked.
pub(crate) fn rules(harness: HarnessId, choices: &ConnectorChoices) -> Vec<ConnectorRule> {
    if lock(harness).is_some() {
        return Vec::new();
    }
    choices
        .iter()
        .filter(|(server, setting)| **setting != ConnectorSetting::Allowed && *server != SERVER)
        .map(|(server, setting)| ConnectorRule {
            server: server.clone(),
            prefix: mcp_tool_prefix(server),
            setting: *setting,
        })
        .collect()
}

/// From a full status report.
pub(crate) fn of_status(
    harness: HarnessId,
    report: &[McpServerStatus],
    choices: &ConnectorChoices,
) -> Vec<McpServerInfo> {
    let infos = report.iter().map(|server| {
        let state = state(&server.state);
        McpServerInfo {
            status: word(state).to_owned(),
            state,
            error: server.error.clone(),
            tools: (state == ConnectorStatus::Connected)
                .then(|| u32::try_from(server.tools.len()).unwrap_or(u32::MAX)),
            source: source(harness, server),
            kind: kind(&server.config),
            ..McpServerInfo::named(server.name.clone(), "")
        }
    });
    finish(harness, infos.collect(), choices)
}

/// From a turn's `Init`: each server's name and its Harness's word, its
/// tools counted from `tools` where the Harness lists them. What `before`
/// knew of a server (where it comes from, a reason, a count) fills gaps.
pub(crate) fn of_init(
    harness: HarnessId,
    servers: &[McpServerInfo],
    tools: Option<&[String]>,
    before: &[McpServerInfo],
    choices: &ConnectorChoices,
) -> Vec<McpServerInfo> {
    let infos = servers.iter().map(|server| {
        let state = state_of_word(&server.status);
        let known = before.iter().find(|known| known.name == server.name);
        let counted = tools.map(|tools| {
            let prefix = mcp_tool_prefix(&server.name);
            let count = tools
                .iter()
                .filter(|tool| tool.starts_with(&prefix))
                .count();
            u32::try_from(count).unwrap_or(u32::MAX)
        });
        McpServerInfo {
            state,
            tools: counted
                .filter(|_| state == ConnectorStatus::Connected)
                .or_else(|| known.and_then(|known| known.tools)),
            error: server
                .error
                .clone()
                .or_else(|| known.and_then(|known| known.error.clone())),
            source: known.map_or(ConnectorSource::Other, |known| known.source),
            kind: known.map_or(ConnectorKind::ProgramOnThisComputer, |known| known.kind),
            ..McpServerInfo::named(server.name.clone(), server.status.clone())
        }
    });
    finish(harness, infos.collect(), choices)
}

/// From what the Harness's settings name, before it starts.
pub(crate) fn of_listed(
    harness: HarnessId,
    listed: Vec<Listed>,
    choices: &ConnectorChoices,
) -> Vec<McpServerInfo> {
    let infos = listed.into_iter().map(|server| McpServerInfo {
        source: server.source,
        kind: server.kind,
        ..McpServerInfo::named(server.name, word(ConnectorStatus::Unknown))
    });
    finish(harness, infos.collect(), choices)
}

/// `infos` with their settings and locks, without the control server,
/// grouped by where they come from and named in order within a group.
fn finish(
    harness: HarnessId,
    infos: Vec<McpServerInfo>,
    choices: &ConnectorChoices,
) -> Vec<McpServerInfo> {
    let lock = lock(harness);
    let mut infos: Vec<McpServerInfo> = infos
        .into_iter()
        .filter(|info| info.name != SERVER)
        .map(|info| McpServerInfo {
            setting: match lock {
                Some(_) => ConnectorSetting::Allowed,
                None => choices
                    .get(&info.name)
                    .copied()
                    .unwrap_or(ConnectorSetting::Allowed),
            },
            lock,
            ..info
        })
        .collect();
    infos.sort_by_key(|info| (info.source, info.name.to_lowercase()));
    infos
}

/// A driver's state, as Ensemblr reads it.
const fn state(state: &McpServerState) -> ConnectorStatus {
    match state {
        McpServerState::Connected => ConnectorStatus::Connected,
        McpServerState::Failed => ConnectorStatus::Failed,
        McpServerState::NeedsAuth => ConnectorStatus::NeedsAuth,
        McpServerState::Pending => ConnectorStatus::Pending,
        McpServerState::Disabled => ConnectorStatus::Disabled,
        McpServerState::Other(_) => ConnectorStatus::Unknown,
    }
}

/// A Harness's word for a state, from an `Init`.
fn state_of_word(word: &str) -> ConnectorStatus {
    match word {
        "connected" => ConnectorStatus::Connected,
        "failed" => ConnectorStatus::Failed,
        "needs-auth" => ConnectorStatus::NeedsAuth,
        "pending" => ConnectorStatus::Pending,
        "disabled" => ConnectorStatus::Disabled,
        _ => ConnectorStatus::Unknown,
    }
}

/// The word `McpServerInfo::status` carries for `state`.
pub(crate) const fn word(state: ConnectorStatus) -> &'static str {
    match state {
        ConnectorStatus::Connected => "connected",
        ConnectorStatus::Failed => "failed",
        ConnectorStatus::NeedsAuth => "needs-auth",
        ConnectorStatus::Pending => "pending",
        ConnectorStatus::Disabled => "disabled",
        ConnectorStatus::Unknown => "unknown",
    }
}

/// Where `server`'s definition comes from, as Claude Code's scope and
/// source name it; every one of Codex's is its settings'.
fn source(harness: HarnessId, server: &McpServerStatus) -> ConnectorSource {
    if harness == HarnessId::Codex {
        return ConnectorSource::Codex;
    }
    match (server.source.as_deref(), server.scope.as_deref()) {
        (Some("plugin"), _) => ConnectorSource::Plugin,
        (Some("claudeai"), _) | (_, Some("claudeai")) => ConnectorSource::ClaudeAi,
        (_, Some("project")) => ConnectorSource::Project,
        (_, Some("local")) => ConnectorSource::Local,
        (_, Some("user")) => ConnectorSource::User,
        (_, Some("managed" | "enterprise")) => ConnectorSource::Managed,
        _ => ConnectorSource::Other,
    }
}

/// What reaches a server Claude Code or Codex reaches through `config`.
fn kind(config: &McpServerConfig) -> ConnectorKind {
    match config {
        McpServerConfig::Http { url }
        | McpServerConfig::Sse { url }
        | McpServerConfig::WebSocket { url } => reached_at(url),
        McpServerConfig::ClaudeAiProxy { .. } | McpServerConfig::CodexApp { .. } => {
            ConnectorKind::OnlineService
        }
        McpServerConfig::Stdio { .. } | McpServerConfig::Other { .. } => {
            ConnectorKind::ProgramOnThisComputer
        }
    }
}

#[cfg(test)]
mod tests;
