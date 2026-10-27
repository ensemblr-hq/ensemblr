//! How the catalog of Connectors keeps each one (ADR 0056). The catalog is
//! this Machine's own and never replicates, so its record lives here and
//! not in the events' JSON.

use std::path::PathBuf;

use concierge_core::ConnectorName;
use serde::{Deserialize, Serialize};

use crate::catalog::{CatalogEntry, CatalogStatus, CatalogTool, CatalogTransport};

/// A catalog entry as the `record` of its row; its name and when it was
/// seen are columns of their own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StoredCatalogEntry {
    transport: StoredTransport,
    status: String,
    #[serde(default)]
    error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error_code: Option<String>,
    #[serde(default)]
    tools: Vec<StoredTool>,
    #[serde(default)]
    scope: Option<String>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    directory: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reported_in: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum StoredTransport {
    Program {
        command: String,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default)]
        env: Vec<(String, String)>,
    },
    Http {
        url: String,
    },
    Sse {
        url: String,
    },
    WebSocket {
        url: String,
    },
    ClaudeAi {
        #[serde(default)]
        url: Option<String>,
    },
    CodexApp {
        #[serde(default)]
        ids: Vec<String>,
        #[serde(default)]
        tool_prefixes: Vec<String>,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoredTool {
    name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    read_only: bool,
    #[serde(default)]
    destructive: bool,
}

impl StoredCatalogEntry {
    pub(crate) fn from_entry(entry: &CatalogEntry) -> Self {
        Self {
            transport: match &entry.transport {
                CatalogTransport::Program { command, args, env } => StoredTransport::Program {
                    command: command.clone(),
                    args: args.clone(),
                    env: env.clone(),
                },
                CatalogTransport::Http { url } => StoredTransport::Http { url: url.clone() },
                CatalogTransport::Sse { url } => StoredTransport::Sse { url: url.clone() },
                CatalogTransport::WebSocket { url } => {
                    StoredTransport::WebSocket { url: url.clone() }
                }
                CatalogTransport::ClaudeAi { url } => {
                    StoredTransport::ClaudeAi { url: url.clone() }
                }
                CatalogTransport::CodexApp { ids, tool_prefixes } => StoredTransport::CodexApp {
                    ids: ids.clone(),
                    tool_prefixes: tool_prefixes.clone(),
                },
                CatalogTransport::Unknown => StoredTransport::Unknown,
            },
            status: entry.status.word().to_owned(),
            error: entry.error.clone(),
            error_code: entry.error_code.clone(),
            tools: entry
                .tools
                .iter()
                .map(|tool| StoredTool {
                    name: tool.name.clone(),
                    description: tool.description.clone(),
                    read_only: tool.read_only,
                    destructive: tool.destructive,
                })
                .collect(),
            scope: entry.scope.clone(),
            source: entry.source.clone(),
            directory: entry.directory.clone(),
            reported_in: entry.reported_in.clone(),
        }
    }

    /// The entry for `name`, last seen at `seen`. A status this version
    /// doesn't know reads as failed.
    pub(crate) fn to_entry(&self, name: ConnectorName, seen: u64) -> CatalogEntry {
        CatalogEntry {
            name,
            transport: match &self.transport {
                StoredTransport::Program { command, args, env } => CatalogTransport::Program {
                    command: command.clone(),
                    args: args.clone(),
                    env: env.clone(),
                },
                StoredTransport::Http { url } => CatalogTransport::Http { url: url.clone() },
                StoredTransport::Sse { url } => CatalogTransport::Sse { url: url.clone() },
                StoredTransport::WebSocket { url } => {
                    CatalogTransport::WebSocket { url: url.clone() }
                }
                StoredTransport::ClaudeAi { url } => {
                    CatalogTransport::ClaudeAi { url: url.clone() }
                }
                StoredTransport::CodexApp { ids, tool_prefixes } => CatalogTransport::CodexApp {
                    ids: ids.clone(),
                    tool_prefixes: tool_prefixes.clone(),
                },
                StoredTransport::Unknown => CatalogTransport::Unknown,
            },
            status: CatalogStatus::from_word(&self.status).unwrap_or(CatalogStatus::Failed),
            error: self.error.clone(),
            error_code: self.error_code.clone(),
            tools: self
                .tools
                .iter()
                .map(|tool| CatalogTool {
                    name: tool.name.clone(),
                    description: tool.description.clone(),
                    read_only: tool.read_only,
                    destructive: tool.destructive,
                })
                .collect(),
            scope: self.scope.clone(),
            source: self.source.clone(),
            directory: self.directory.clone(),
            reported_in: self.reported_in.clone(),
            seen,
        }
    }
}
