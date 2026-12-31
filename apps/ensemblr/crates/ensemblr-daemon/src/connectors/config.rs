//! What a Session's Harness will load, read before it starts (ADR 0145):
//! the repository's `.mcp.json` in the worktree, for Claude Code and Muse
//! Code. The
//! user's own settings (`~/.claude.json`, `~/.codex/config.toml`) are
//! never read: they can hold the Harness's credentials and account. Their
//! servers arrive with the Harness's own report once the Session starts.
//! Only each server's name and how it is reached are kept: its
//! environment, headers and tokens are skipped by the parser and never
//! land in a value. A URL is read only for its host, then dropped.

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

/// What `harness` will load for a Session in `worktree`, as far as the
/// repository says: Claude Code and Muse Code load its `.mcp.json`. A file that
/// is missing or doesn't parse names nothing. Codex loads its own settings; Pi
/// uses the servers Ensemblr supplies.
pub(crate) fn listed(harness: HarnessId, worktree: &Path) -> Vec<Listed> {
    match harness {
        HarnessId::ClaudeCode | HarnessId::Muse | HarnessId::Fake => {
            crate::files::read_small_text(&worktree.join(".mcp.json"), crate::files::SMALL_FILE_MAX)
                .map(|text| claude(&text))
                .unwrap_or_default()
        }
        HarnessId::Codex | HarnessId::Pi => Vec::new(),
    }
}

/// The servers in the repository's `.mcp.json`, from its text.
pub(crate) fn claude(project: &str) -> Vec<Listed> {
    let project: Servers = serde_json::from_str(project).unwrap_or_default();
    project
        .servers
        .into_iter()
        .map(|(name, definition)| Listed {
            kind: kind(&definition),
            name,
            source: ConnectorSource::Project,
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
/// Loopback is `localhost`, a name under it (either with a trailing dot),
/// `127.0.0.0/8` or `::1`, as Concierge reads it.
///
/// # Arguments
///
/// * `url` - the server's URL.
///
/// # Returns
///
/// The kind; a URL that can't be read is an online service.
pub(crate) fn reached_at(url: &str) -> ConnectorKind {
    let parsed = url::Url::parse(url).ok();
    let loopback = match parsed.as_ref().and_then(url::Url::host) {
        Some(url::Host::Domain(name)) => {
            let name = name.trim_end_matches('.').to_ascii_lowercase();
            name == "localhost" || name.ends_with(".localhost")
        }
        Some(url::Host::Ipv4(address)) => address.is_loopback(),
        Some(url::Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    };
    if loopback {
        ConnectorKind::AppOnThisComputer
    } else {
        ConnectorKind::OnlineService
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::HarnessId;
    use ensemblr_core::connector::{ConnectorKind, ConnectorSource};

    use super::{Listed, claude, reached_at};

    #[test]
    fn every_loopback_spelling_is_an_app_on_this_computer() {
        for url in [
            "http://127.0.0.2:3000/mcp",
            "http://app.localhost/mcp",
            "http://LocalHost./mcp",
            "ws://[::1]:9/mcp",
        ] {
            assert_eq!(reached_at(url), ConnectorKind::AppOnThisComputer, "{url}");
        }
        for url in ["https://localhost.example.test/mcp", "not a url"] {
            assert_eq!(reached_at(url), ConnectorKind::OnlineService, "{url}");
        }
    }

    fn names(listed: &[Listed]) -> Vec<(&str, ConnectorSource, ConnectorKind)> {
        listed
            .iter()
            .map(|server| (server.name.as_str(), server.source, server.kind))
            .collect()
    }

    #[test]
    fn claude_codes_servers_come_from_the_repositorys_mcp_json_without_their_secrets() {
        let project = r#"{"mcpServers": {
            "docs": {"command": "npx", "args": ["docs-mcp"], "env": {"TOKEN": "secret"}},
            "local": {"type": "http", "url": "http://127.0.0.1:9/mcp"},
            "linear": {"type": "http", "url": "https://mcp.linear.app/mcp",
                       "headers": {"Authorization": "Bearer x"}}
        }}"#;
        assert_eq!(
            names(&claude(project)),
            [
                (
                    "docs",
                    ConnectorSource::Project,
                    ConnectorKind::ProgramOnThisComputer
                ),
                (
                    "linear",
                    ConnectorSource::Project,
                    ConnectorKind::OnlineService
                ),
                (
                    "local",
                    ConnectorSource::Project,
                    ConnectorKind::AppOnThisComputer
                ),
            ]
        );
    }

    #[test]
    fn muse_code_lists_the_repositorys_mcp_json_before_it_starts() {
        let tree = tempfile::tempdir().unwrap();
        std::fs::write(
            tree.path().join(".mcp.json"),
            r#"{"mcpServers": {"docs": {"command": "npx"}}}"#,
        )
        .unwrap();
        assert_eq!(
            names(&super::listed(HarnessId::Muse, tree.path())),
            [(
                "docs",
                ConnectorSource::Project,
                ConnectorKind::ProgramOnThisComputer
            )]
        );
    }

    #[test]
    fn a_broken_mcp_json_names_nothing() {
        assert_eq!(claude("{not json"), Vec::<Listed>::new());
        assert_eq!(claude("[]"), Vec::<Listed>::new());
    }

    #[test]
    fn an_mcp_json_that_is_a_device_lists_nothing() {
        let home = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink("/dev/zero", home.path().join(".mcp.json")).unwrap();
        assert_eq!(
            super::listed(HarnessId::ClaudeCode, home.path()),
            Vec::<Listed>::new()
        );
    }

    #[test]
    fn nothing_is_read_from_the_users_own_settings() {
        let home = tempfile::tempdir().unwrap();
        let worktree = home.path().join("tree");
        std::fs::create_dir_all(&worktree).unwrap();
        // A worktree with no `.mcp.json`: Claude Code's list is empty, and
        // Codex's and Pi's always are, whatever the user's settings hold.
        for harness in [HarnessId::ClaudeCode, HarnessId::Codex, HarnessId::Pi] {
            assert_eq!(super::listed(harness, &worktree), Vec::<Listed>::new());
        }
    }
}
