//! The catalog of Connectors: every MCP server a `claude` on this Machine
//! reported, how it is reached and whether it worked (ADR 0056).
//!
//! It is what this Machine's Claude Code configuration holds, not history,
//! so it lives in a table of its own beside the log. It never replicates,
//! [`Store::rebuild_projections`](crate::Store::rebuild_projections) leaves
//! it alone, and a program's environment, which can hold secrets, stays in
//! it and never reaches the log.

use std::path::{Path, PathBuf};

use concierge_core::{ConnectorChoices, ConnectorName};
use rusqlite::{Connection, OptionalExtension as _, Transaction, params};

use concierge_event::codec::{StoredConnectorChoices, from_json, to_json};

use crate::error::StoreError;
use crate::record::StoredCatalogEntry;

/// The meta key of the defaults every Task starts from.
pub(crate) const DEFAULTS_KEY: &str = "connector_defaults";

/// One Connector as the last `claude` that loaded it reported it.
///
/// A server from one directory's configuration (a Project's `.mcp.json`, or
/// the user's settings for that directory) is its directory's alone, so the
/// catalog keeps one entry per name and directory: [`CatalogEntry::key`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    /// Its name, as Claude Code has it.
    pub name: ConnectorName,
    /// How Claude Code reaches it.
    pub transport: CatalogTransport,
    /// Whether it worked.
    pub status: CatalogStatus,
    /// Why it didn't, in Claude Code's words.
    pub error: Option<String>,
    /// Claude Code's code for why it didn't, when it gave one:
    /// `APPROVAL_REQUIRED` for a project's server the user hasn't approved.
    pub error_code: Option<String>,
    /// The tools it offered the last time it connected.
    pub tools: Vec<CatalogTool>,
    /// The scope Claude Code read its definition from: `user`, `project`,
    /// `local`, `dynamic`, `claudeai` and so on.
    pub scope: Option<String>,
    /// Where its definition comes from: `plugin`, `user`, `project`,
    /// `claudeai` and so on.
    pub source: Option<String>,
    /// The working directory of the `claude` that reported it, for a server
    /// a directory's own configuration defines.
    pub directory: Option<PathBuf>,
    /// The working directory of the `claude` whose report turned it off in
    /// Claude Code or gave a code for why it didn't start. Claude Code keeps
    /// both per directory (disabled servers and approvals are a project's),
    /// so they hold there alone. `None` when the status says neither, or
    /// for an entry written before Concierge kept it.
    pub reported_in: Option<PathBuf>,
    /// When a `claude` last reported it, in milliseconds since the Unix
    /// epoch.
    pub seen: u64,
}

impl CatalogEntry {
    /// What tells this entry from every other in the catalog.
    #[must_use]
    pub fn key(&self) -> CatalogKey {
        CatalogKey {
            name: self.name.clone(),
            directory: self.directory.clone(),
        }
    }
}

/// What tells a catalog entry from every other: its Connector's name, and
/// the directory whose configuration defines it, `None` for a server every
/// `claude` loads wherever it runs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CatalogKey {
    /// The Connector's name.
    pub name: ConnectorName,
    /// The directory whose configuration defines it, if one does.
    pub directory: Option<PathBuf>,
}

/// How Claude Code reaches a Connector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogTransport {
    /// A program it starts, with its arguments and the environment its
    /// configuration gives it.
    Program {
        /// The program.
        command: String,
        /// Its arguments.
        args: Vec<String>,
        /// Its environment, in name order.
        env: Vec<(String, String)>,
    },
    /// A URL it reaches over streamable HTTP.
    Http {
        /// The URL.
        url: String,
    },
    /// A URL it reaches over server-sent events.
    Sse {
        /// The URL.
        url: String,
    },
    /// A URL it reaches over a WebSocket.
    WebSocket {
        /// The URL.
        url: String,
    },
    /// A connector claude.ai provides, reached through Anthropic's API.
    ClaudeAi {
        /// The URL claude.ai reaches it at, when Claude Code said.
        url: Option<String>,
    },
    /// An app of the user's Codex account, reached through Codex's own
    /// `codex_apps` server (ADR 0095). Only a Codex Task gets it.
    CodexApp {
        /// The ids Codex knows the app by, one for each app of its name.
        ids: Vec<String>,
        /// The prefixes of the names a Codex session gives the calls to
        /// its tools.
        tool_prefixes: Vec<String>,
    },
    /// A transport Concierge doesn't know, or one never reported.
    Unknown,
}

/// Whether a Connector worked the last time a `claude` loaded it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CatalogStatus {
    /// It connected.
    Connected,
    /// It needs the user to sign in first.
    NeedsSignIn,
    /// It didn't start or didn't answer.
    Failed,
    /// It was still starting.
    Starting,
    /// The user turned it off in Claude Code.
    Disabled,
}

impl CatalogStatus {
    const ALL: [Self; 5] = [
        Self::Connected,
        Self::NeedsSignIn,
        Self::Failed,
        Self::Starting,
        Self::Disabled,
    ];

    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::Connected => "connected",
            Self::NeedsSignIn => "needs_sign_in",
            Self::Failed => "failed",
            Self::Starting => "starting",
            Self::Disabled => "disabled",
        }
    }

    pub(crate) fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.word() == word)
    }
}

/// A tool a Connector offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogTool {
    /// Its name, without Claude Code's `mcp__<server>__` prefix.
    pub name: String,
    /// What it does, in the server's words.
    pub description: Option<String>,
    /// Whether the server says it only reads.
    pub read_only: bool,
    /// Whether the server says it may destroy something.
    pub destructive: bool,
}

/// The `directory` column for `directory`: its path, or empty for none.
fn directory_column(directory: Option<&Path>) -> String {
    directory.map_or_else(String::new, |directory| {
        directory.to_string_lossy().into_owned()
    })
}

/// Writes each of `save` down, replacing the entry with the same key, and
/// forgets each entry `remove` names.
pub(crate) fn update(
    transaction: &Transaction<'_>,
    save: &[CatalogEntry],
    remove: &[CatalogKey],
) -> Result<(), StoreError> {
    for entry in save {
        let record = to_json(&StoredCatalogEntry::from_entry(entry)).map_err(|error| {
            StoreError::Unwritable {
                reason: error.to_string(),
            }
        })?;
        transaction.execute(
            "INSERT OR REPLACE INTO connectors (name, directory, seen, record)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                entry.name.as_str(),
                directory_column(entry.directory.as_deref()),
                i64::try_from(entry.seen).unwrap_or(i64::MAX),
                record
            ],
        )?;
    }
    for key in remove {
        transaction.execute(
            "DELETE FROM connectors WHERE name = ?1 AND directory = ?2",
            params![
                key.name.as_str(),
                directory_column(key.directory.as_deref())
            ],
        )?;
    }
    Ok(())
}

/// Every entry, in name order, then by directory with the one of none
/// first. One whose name or record this version can't read is left out.
pub(crate) fn entries(connection: &Connection) -> Result<Vec<CatalogEntry>, StoreError> {
    let mut statement = connection
        .prepare_cached("SELECT name, seen, record FROM connectors ORDER BY name, directory")?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    let mut entries = Vec::new();
    for row in rows {
        let (name, seen, record) = row?;
        let Ok(name) = ConnectorName::new(name) else {
            continue;
        };
        let Ok(stored) = from_json::<StoredCatalogEntry>(&record) else {
            continue;
        };
        entries.push(stored.to_entry(name, u64::try_from(seen).unwrap_or(0)));
    }
    Ok(entries)
}

/// The meta pair that keeps `defaults` as the defaults every Task starts
/// from, for [`Store::append_with_meta`](crate::Store::append_with_meta).
/// Choices that say nothing remove the key.
#[must_use]
pub fn defaults_meta(defaults: &ConnectorChoices) -> (String, String) {
    let stored = StoredConnectorChoices::from_choices(defaults);
    let value = if stored.is_empty() {
        String::new()
    } else {
        to_json(&stored).unwrap_or_default()
    };
    (DEFAULTS_KEY.to_owned(), value)
}

/// The defaults every Task starts from; none when nothing set them.
pub(crate) fn defaults(connection: &Connection) -> Result<ConnectorChoices, StoreError> {
    let value: Option<String> = connection
        .query_row(
            "SELECT value FROM meta WHERE key = ?1",
            params![DEFAULTS_KEY],
            |row| row.get(0),
        )
        .optional()?;
    choices(value.as_deref())
}

/// The choices kept in a `connectors` column: none for `NULL`.
pub(crate) fn choices(column: Option<&str>) -> Result<ConnectorChoices, StoreError> {
    match column {
        None => Ok(ConnectorChoices::new()),
        Some(json) => Ok(from_json::<StoredConnectorChoices>(json)?.to_choices()),
    }
}

/// The choices in the `connectors` column of the row of `table` with
/// `id`: none when the row says nothing, `None` when there is no such row.
pub(crate) fn of_row(
    connection: &Connection,
    table: &str,
    id: [u8; 16],
) -> Result<Option<ConnectorChoices>, StoreError> {
    let column: Option<Option<String>> = connection
        .query_row(
            &format!("SELECT connectors FROM {table} WHERE id = ?1"),
            params![id],
            |row| row.get(0),
        )
        .optional()?;
    column.map(|column| choices(column.as_deref())).transpose()
}

#[cfg(test)]
mod tests {
    use concierge_core::{ConnectorChoices, ConnectorName};
    use tempfile::TempDir;

    use super::{CatalogEntry, CatalogStatus, CatalogTool, CatalogTransport, defaults_meta};
    use crate::Store;

    fn entry(name: &str, transport: CatalogTransport) -> CatalogEntry {
        CatalogEntry {
            name: ConnectorName::new(name).unwrap(),
            transport,
            status: CatalogStatus::Connected,
            error: None,
            error_code: None,
            tools: vec![CatalogTool {
                name: "list".to_owned(),
                description: Some("Lists".to_owned()),
                read_only: true,
                destructive: false,
            }],
            scope: Some("user".to_owned()),
            source: Some("user".to_owned()),
            directory: None,
            reported_in: None,
            seen: 7,
        }
    }

    #[test]
    fn the_catalog_keeps_entries_until_they_are_removed() {
        let directory = TempDir::new().unwrap();
        let mut store = Store::open(directory.path().join("c.db")).unwrap();
        let program = entry(
            "rea",
            CatalogTransport::Program {
                command: "rea".to_owned(),
                args: vec!["serve".to_owned()],
                env: vec![("TOKEN".to_owned(), "x".to_owned())],
            },
        );
        let service = entry(
            "linear",
            CatalogTransport::Http {
                url: "https://mcp.linear.app/mcp".to_owned(),
            },
        );
        store
            .update_catalog(&[program.clone(), service.clone()], &[])
            .unwrap();
        let reader = store.reader().unwrap();
        assert_eq!(
            reader.catalog().unwrap(),
            vec![service.clone(), program.clone()]
        );

        let failed = CatalogEntry {
            status: CatalogStatus::Failed,
            error: Some("502".to_owned()),
            error_code: Some("HTTP_502".to_owned()),
            tools: Vec::new(),
            reported_in: Some("/work/mail".into()),
            seen: 9,
            ..service
        };
        store
            .update_catalog(
                std::slice::from_ref(&failed),
                std::slice::from_ref(&program.key()),
            )
            .unwrap();
        assert_eq!(reader.catalog().unwrap(), vec![failed]);

        store.rebuild_projections().unwrap();
        assert_eq!(reader.catalog().unwrap().len(), 1);
    }

    #[test]
    fn a_codex_app_keeps_its_ids_and_the_prefixes_of_its_calls() {
        let directory = TempDir::new().unwrap();
        let mut store = Store::open(directory.path().join("c.db")).unwrap();
        let app = CatalogEntry {
            scope: None,
            source: Some("codex".to_owned()),
            ..entry(
                "Codex GitHub",
                CatalogTransport::CodexApp {
                    ids: vec!["connector_76".to_owned()],
                    tool_prefixes: vec!["mcp__codex_apps__github.".to_owned()],
                },
            )
        };

        store
            .update_catalog(std::slice::from_ref(&app), &[])
            .unwrap();

        assert_eq!(store.reader().unwrap().catalog().unwrap(), vec![app]);
    }

    #[test]
    fn a_name_in_two_directories_is_two_entries() {
        let directory = TempDir::new().unwrap();
        let mut store = Store::open(directory.path().join("c.db")).unwrap();
        let in_directory = |path: &str, url: &str| CatalogEntry {
            directory: Some(path.into()),
            scope: Some("project".to_owned()),
            source: Some("project".to_owned()),
            ..entry(
                "files",
                CatalogTransport::Http {
                    url: url.to_owned(),
                },
            )
        };
        let global = entry(
            "files",
            CatalogTransport::Http {
                url: "https://global/".to_owned(),
            },
        );
        let taxes = in_directory("/work/taxes", "https://taxes/");
        let mail = in_directory("/work/mail", "https://mail/");
        store
            .update_catalog(&[taxes.clone(), global.clone(), mail.clone()], &[])
            .unwrap();
        let reader = store.reader().unwrap();
        assert_eq!(
            reader.catalog().unwrap(),
            vec![global.clone(), mail.clone(), taxes.clone()]
        );

        store
            .update_catalog(&[], std::slice::from_ref(&taxes.key()))
            .unwrap();
        assert_eq!(reader.catalog().unwrap(), vec![global, mail]);
    }

    #[test]
    fn the_defaults_live_in_meta_and_never_in_the_log() {
        let directory = TempDir::new().unwrap();
        let mut store = Store::open(directory.path().join("c.db")).unwrap();
        let reader = store.reader().unwrap();
        assert_eq!(
            reader.connector_defaults().unwrap(),
            ConnectorChoices::new()
        );

        let defaults = ConnectorChoices::only([ConnectorName::new("linear").unwrap()]);
        let (key, value) = defaults_meta(&defaults);
        store
            .append_with_meta(Vec::new(), &[(key.as_str(), value.as_str())])
            .unwrap();
        assert_eq!(reader.connector_defaults().unwrap(), defaults);

        let (key, value) = defaults_meta(&ConnectorChoices::new());
        assert_eq!(value, "");
        store
            .append_with_meta(Vec::new(), &[(key.as_str(), value.as_str())])
            .unwrap();
        assert_eq!(
            reader.connector_defaults().unwrap(),
            ConnectorChoices::new()
        );
    }
}
