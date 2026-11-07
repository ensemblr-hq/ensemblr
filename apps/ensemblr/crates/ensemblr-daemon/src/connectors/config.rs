//! What a Session's Harness will load, read from its settings before it
//! starts (ADR 0145): Claude Code's `.mcp.json` in the worktree and the
//! user's `~/.claude.json` (their own servers and this directory's), and
//! Codex's `~/.codex/config.toml`. Only each server's name and how it is
//! reached are kept: its environment, headers and tokens are skipped by
//! the parser and never land in a value. A URL is read only for its
//! host, then dropped.

use std::path::Path;

use ensemblr_core::HarnessId;
use ensemblr_core::connector::{ConnectorKind, ConnectorSource};
use serde::Deserialize;

/// A server a Harness's settings name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listed {
    /// Its name.
    pub(crate) name: String,
    /// Which settings name it.
    pub(crate) source: ConnectorSource,
    /// What reaches it.
    pub(crate) kind: ConnectorKind,
}

/// One server's definition, as far as it is read.
#[derive(Debug, Deserialize)]
struct Definition {
    #[serde(rename = "type")]
    transport: Option<String>,
    url: Option<String>,
}

/// A `mcpServers` object, by name.
#[derive(Debug, Default, Deserialize)]
struct Servers {
    #[serde(default, rename = "mcpServers")]
    servers: std::collections::BTreeMap<String, Definition>,
}

/// `~/.claude.json`: the user's servers, and each directory's.
#[derive(Debug, Default, Deserialize)]
struct ClaudeJson {
    #[serde(default, rename = "mcpServers")]
    servers: std::collections::BTreeMap<String, Definition>,
    #[serde(default)]
    projects: std::collections::BTreeMap<String, Servers>,
}

/// `~/.codex/config.toml`'s `[mcp_servers.<name>]` tables.
#[derive(Debug, Default, Deserialize)]
struct CodexToml {
    #[serde(default)]
    mcp_servers: std::collections::BTreeMap<String, Definition>,
}

/// What `harness` will load for a Session in `worktree`, the user's
/// settings under `home`. A file that is missing or doesn't parse names
/// nothing.
pub(crate) fn listed(harness: HarnessId, worktree: &Path, home: &Path) -> Vec<Listed> {
    let read = |path: &Path| std::fs::read_to_string(path).ok();
    match harness {
        HarnessId::ClaudeCode | HarnessId::Fake => {
            let project = read(&worktree.join(".mcp.json"));
            let user = read(&home.join(".claude.json"));
            claude(project.as_deref(), user.as_deref(), worktree)
        }
        HarnessId::Codex => read(&home.join(".codex/config.toml"))
            .map(|text| codex(&text))
            .unwrap_or_default(),
        // Pi's servers are the ones Ensemblr hands it; it reads none itself.
        HarnessId::Pi => Vec::new(),
    }
}

/// Claude Code's servers: `project` is `.mcp.json`'s text, `user`
/// `~/.claude.json`'s, `worktree` the directory its `projects` key.
pub(crate) fn claude(project: Option<&str>, user: Option<&str>, worktree: &Path) -> Vec<Listed> {
    let project: Servers = project
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default();
    let user: ClaudeJson = user
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default();
    let local = user
        .projects
        .into_iter()
        .find(|(dir, _)| Path::new(dir) == worktree)
        .map(|(_, servers)| servers.servers)
        .unwrap_or_default();
    let mut listed = Vec::new();
    // Claude Code takes a name from the nearest scope: local, then the
    // project's, then the user's.
    for (servers, source) in [
        (local, ConnectorSource::Local),
        (project.servers, ConnectorSource::Project),
        (user.servers, ConnectorSource::User),
    ] {
        for (name, definition) in servers {
            if !listed.iter().any(|known: &Listed| known.name == name) {
                listed.push(Listed {
                    kind: kind(&definition),
                    name,
                    source,
                });
            }
        }
    }
    listed
}

/// Codex's servers, from `config.toml`'s text.
pub(crate) fn codex(text: &str) -> Vec<Listed> {
    let config: CodexToml = toml::from_str(text).unwrap_or_default();
    config
        .mcp_servers
        .into_iter()
        .map(|(name, definition)| Listed {
            kind: kind(&definition),
            name,
            source: ConnectorSource::Codex,
        })
        .collect()
}

/// What reaches a server defined as `definition`: a program it starts,
/// an app on the loopback, or a service elsewhere.
fn kind(definition: &Definition) -> ConnectorKind {
    match (&definition.url, definition.transport.as_deref()) {
        (Some(url), _) => reached_at(url),
        (None, Some("http" | "sse" | "ws")) => ConnectorKind::OnlineService,
        _ => ConnectorKind::ProgramOnThisComputer,
    }
}

/// An app on this computer for a loopback URL, else an online service.
pub(crate) fn reached_at(url: &str) -> ConnectorKind {
    let host = url::Url::parse(url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned));
    match host.as_deref() {
        Some("localhost" | "127.0.0.1" | "[::1]" | "::1") => ConnectorKind::AppOnThisComputer,
        _ => ConnectorKind::OnlineService,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ensemblr_core::connector::{ConnectorKind, ConnectorSource};

    use super::{Listed, claude, codex};

    fn names(listed: &[Listed]) -> Vec<(&str, ConnectorSource, ConnectorKind)> {
        listed
            .iter()
            .map(|server| (server.name.as_str(), server.source, server.kind))
            .collect()
    }

    #[test]
    fn claude_codes_servers_come_from_the_project_the_user_and_this_directory() {
        let project = r#"{"mcpServers": {
            "docs": {"command": "npx", "args": ["docs-mcp"], "env": {"TOKEN": "secret"}},
            "broken": {"type": "http", "url": "http://127.0.0.1:9/mcp"}
        }}"#;
        let user = r#"{
            "oauthAccount": {"emailAddress": "a@b.c"},
            "mcpServers": {
                "linear": {"type": "http", "url": "https://mcp.linear.app/mcp",
                           "headers": {"Authorization": "Bearer x"}},
                "docs": {"command": "other"}
            },
            "projects": {
                "/work/tree": {"mcpServers": {"notes": {"command": "notes-mcp"}}},
                "/elsewhere": {"mcpServers": {"hidden": {"command": "x"}}}
            }
        }"#;
        let listed = claude(Some(project), Some(user), Path::new("/work/tree"));
        assert_eq!(
            names(&listed),
            [
                (
                    "notes",
                    ConnectorSource::Local,
                    ConnectorKind::ProgramOnThisComputer
                ),
                (
                    "broken",
                    ConnectorSource::Project,
                    ConnectorKind::AppOnThisComputer
                ),
                (
                    "docs",
                    ConnectorSource::Project,
                    ConnectorKind::ProgramOnThisComputer
                ),
                (
                    "linear",
                    ConnectorSource::User,
                    ConnectorKind::OnlineService
                ),
            ]
        );
    }

    #[test]
    fn missing_or_broken_settings_name_nothing() {
        let none: Vec<Listed> = Vec::new();
        assert_eq!(claude(None, None, Path::new("/w")), none);
        assert_eq!(claude(Some("{not json"), Some("[]"), Path::new("/w")), none);
        assert_eq!(codex("not = [toml"), none);
    }

    #[test]
    fn codexs_servers_come_from_its_config_toml() {
        let text = r#"
            model = "gpt-5"
            [mcp_servers.github]
            url = "https://api.githubcopilot.com/mcp/"
            bearer_token_env_var = "GH_TOKEN"
            [mcp_servers.files]
            command = "files-mcp"
            env = { KEY = "secret" }
        "#;
        assert_eq!(
            names(&codex(text)),
            [
                (
                    "files",
                    ConnectorSource::Codex,
                    ConnectorKind::ProgramOnThisComputer
                ),
                (
                    "github",
                    ConnectorSource::Codex,
                    ConnectorKind::OnlineService
                ),
            ]
        );
    }
}
