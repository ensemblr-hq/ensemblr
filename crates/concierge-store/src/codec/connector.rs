//! How what a Project, an Automation, a Task or the defaults say about
//! Connectors is written down, and how the catalog of Connectors keeps
//! each one (ADR 0056).

use std::collections::BTreeMap;
use std::path::PathBuf;

use concierge_core::{ConnectorChange, ConnectorChoices, ConnectorName, ConnectorSetting};
use serde::{Deserialize, Serialize};

use crate::catalog::{CatalogEntry, CatalogStatus, CatalogTool, CatalogTransport};

/// [`ConnectorChoices`] as JSON: `{"named": {"linear": "off"}, "others":
/// "ask"}`, each setting by its word.
///
/// A name or a word this version can't read is left out rather than
/// refused, so choices a newer Concierge wrote on another Machine still
/// read, as far as they can (ADR 0011).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StoredConnectorChoices {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    named: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    others: Option<String>,
}

impl StoredConnectorChoices {
    pub(crate) fn from_choices(choices: &ConnectorChoices) -> Self {
        Self {
            named: choices
                .named()
                .map(|(name, setting)| (name.as_str().to_owned(), setting.word().to_owned()))
                .collect(),
            others: choices.others().map(|setting| setting.word().to_owned()),
        }
    }

    pub(crate) fn to_choices(&self) -> ConnectorChoices {
        let named = self.named.iter().filter_map(|(name, word)| {
            Some(ConnectorChange {
                connector: Some(ConnectorName::new(name.as_str()).ok()?),
                setting: Some(ConnectorSetting::from_word(word)?),
            })
        });
        let others = ConnectorChange {
            connector: None,
            setting: self.others.as_deref().and_then(ConnectorSetting::from_word),
        };
        named
            .chain([others])
            .fold(ConnectorChoices::new(), |choices, change| {
                choices.changed(&change)
            })
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.named.is_empty() && self.others.is_none()
    }
}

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

#[cfg(test)]
mod tests {
    use concierge_core::{ConnectorChange, ConnectorChoices, ConnectorName, ConnectorSetting};
    use serde_json::json;

    use super::StoredConnectorChoices;

    fn name(text: &str) -> ConnectorName {
        ConnectorName::new(text).unwrap()
    }

    #[test]
    fn choices_are_written_as_words_and_read_back() {
        let choices =
            ConnectorChoices::only([name("plugin:hm:mailspring")]).changed(&ConnectorChange {
                connector: Some(name("claude.ai Slack")),
                setting: Some(ConnectorSetting::AskFirst),
            });
        let stored = StoredConnectorChoices::from_choices(&choices);
        assert_eq!(
            serde_json::to_value(&stored).unwrap(),
            json!({"named": {"plugin:hm:mailspring": "allowed", "claude.ai Slack": "ask"},
                   "others": "off"})
        );
        assert_eq!(stored.to_choices(), choices);
    }

    #[test]
    fn a_word_or_name_this_version_cant_read_is_left_out() {
        let stored: StoredConnectorChoices = serde_json::from_value(
            json!({"named": {"linear": "sometimes", "": "off", "slack": "off"}, "others": "maybe"}),
        )
        .unwrap();
        let choices = stored.to_choices();
        assert_eq!(choices.get(&name("slack")), Some(ConnectorSetting::Off));
        assert_eq!(choices.get(&name("linear")), None);
        assert_eq!(choices.others(), None);
        assert_eq!(
            serde_json::from_value::<StoredConnectorChoices>(json!({})).unwrap(),
            StoredConnectorChoices::default()
        );
    }
}
