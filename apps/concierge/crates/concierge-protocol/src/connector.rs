//! Connectors as clients see them: every MCP server Claude Code would load,
//! what each is, whether it works, and what the defaults, a Project, an
//! Automation or a Task say about it (ADR 0056).

use concierge_core::{AutomationId, ConnectorKind, ConnectorSetting, ProjectId, TaskId};
use serde::{Deserialize, Serialize};

use crate::ensemblr::EnsemblrBridge;
use crate::wire;

/// Whose say about Connectors a request reads or changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConnectorScope {
    /// The defaults every Task starts from.
    Defaults,
    /// One Project's, for every Task in it.
    Project {
        /// The Project.
        #[serde(with = "wire::id")]
        project: ProjectId,
    },
    /// One Automation's, for each of its Runs.
    Automation {
        /// The Automation.
        #[serde(with = "wire::id")]
        automation: AutomationId,
    },
    /// One Task's own.
    Task {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
    },
}

/// Every Connector this Machine knows, and what one scope says about them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectorsReport {
    /// The Connectors, in the order Settings lists them: by title, then by
    /// name.
    pub connectors: Vec<ConnectorInfo>,
    /// What the scope says about Connectors by name, in name order. It can
    /// name one the Machine hasn't seen, such as a Connector an Automation
    /// was limited to on another Machine.
    #[serde(default)]
    pub named: Vec<NamedConnectorSetting>,
    /// What the scope says about every Connector it doesn't name, or
    /// `None` when it leaves them to the layer below.
    #[serde(default, with = "wire::optional_connector_setting")]
    pub others: Option<ConnectorSetting>,
    /// The Ensemblr Connector's link to Ensemblr and its Bridge Task
    /// (ADR 0124), in a report for [`ConnectorScope::Defaults`]; `None` in
    /// every other.
    #[serde(default)]
    pub ensemblr: Option<EnsemblrBridge>,
}

/// One Connector, as the last `claude` that loaded it reported it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectorInfo {
    /// Its name, as Claude Code has it: `plugin:hm:mailspring`,
    /// `claude.ai Slack`.
    pub name: String,
    /// What it is.
    #[serde(with = "wire::connector_kind")]
    pub kind: ConnectorKind,
    /// Whether it worked the last time a `claude` loaded it.
    pub status: ConnectorStatus,
    /// Why it didn't, in Claude Code's words, when it failed.
    #[serde(default)]
    pub error: Option<String>,
    /// Where it is: the URL of a service or an app, the program and its
    /// arguments for a program. `None` for a connector claude.ai provides.
    #[serde(default)]
    pub location: Option<String>,
    /// The tools it offered the last time it connected, in its order.
    #[serde(default)]
    pub tools: Vec<ConnectorTool>,
    /// The default for every Task, before any Project, Automation or Task
    /// says otherwise.
    #[serde(with = "wire::connector_setting")]
    pub default: ConnectorSetting,
    /// What a Task in the scope would get if the scope said nothing about
    /// this Connector: the first opinion below the scope, down to the
    /// defaults, else Allowed. What "Default" means in a scope's list. For
    /// [`ConnectorScope::Defaults`] it is Allowed.
    #[serde(with = "wire::connector_setting")]
    pub inherited: ConnectorSetting,
    /// What a Task in the scope gets: the first layer with an opinion,
    /// from the scope down to the defaults. For
    /// [`ConnectorScope::Defaults`] it equals `default`.
    #[serde(with = "wire::connector_setting")]
    pub effective: ConnectorSetting,
    /// When a `claude` last reported it, in milliseconds since the Unix
    /// epoch.
    pub seen: u64,
}

/// Whether a Connector worked the last time a `claude` loaded it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorStatus {
    /// It connected and offered its tools.
    Connected,
    /// It needs the user to sign in to it first: `claude mcp login`, or
    /// `/mcp` in Claude Code.
    NeedsSignIn,
    /// It didn't start or didn't answer; `error` says why.
    Failed,
    /// It was still starting when Claude Code was asked.
    Starting,
    /// The user turned it off in Claude Code itself.
    Disabled,
}

/// A tool a Connector offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectorTool {
    /// Its name, without Claude Code's `mcp__<server>__` prefix.
    pub name: String,
    /// What it does, in the server's words.
    #[serde(default)]
    pub description: Option<String>,
    /// Whether the server says it only reads.
    #[serde(default)]
    pub read_only: bool,
    /// Whether the server says it may destroy something.
    #[serde(default)]
    pub destructive: bool,
}

/// A setting a scope gives one Connector by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedConnectorSetting {
    /// The Connector's name.
    pub name: String,
    /// Its setting.
    #[serde(with = "wire::connector_setting")]
    pub setting: ConnectorSetting,
}

/// One change to what a scope says about Connectors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectorChangeSpec {
    /// The Connector's name, or `None` for every Connector the scope
    /// doesn't name.
    #[serde(default)]
    pub connector: Option<String>,
    /// Its setting from now on, or `None` to follow the layer below.
    #[serde(default, with = "wire::optional_connector_setting")]
    pub setting: Option<ConnectorSetting>,
}

/// Changes what `scope` says about Connectors (ADR 0056). With
/// `replace`, everything it said before goes first, so `changes` is all
/// it says afterwards. A change for a Task stops its `claude`, winding
/// down a turn in progress, and the next message starts it again with
/// the new Connectors, as a Grant change does; a change to the
/// defaults, a Project or an Automation applies from the next time a
/// Task's `claude` starts. A name that can't be a Connector's fails
/// with [`FailureKind::InvalidRequest`](crate::FailureKind::InvalidRequest),
/// and a Project, Automation or Task the daemon doesn't know with
/// `UnknownProject`, `UnknownAutomation` or `UnknownTask`.
/// Answered with [`Response::Done`](crate::Response::Done).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectorChanges {
    /// Whose say to change.
    pub scope: ConnectorScope,
    /// Whether to forget what it said before.
    #[serde(default)]
    pub replace: bool,
    /// The changes, made in order.
    pub changes: Vec<ConnectorChangeSpec>,
}

#[cfg(test)]
mod tests {
    use concierge_core::{ConnectorKind, ConnectorSetting, ProjectId};
    use serde_json::json;

    use super::{
        ConnectorChangeSpec, ConnectorInfo, ConnectorScope, ConnectorStatus, ConnectorsReport,
    };

    #[test]
    fn a_scope_names_what_it_belongs_to() {
        let project: ProjectId = "00000000-0000-0000-0000-000000000007".parse().unwrap();
        let value = serde_json::to_value(ConnectorScope::Project { project }).unwrap();
        assert_eq!(
            value,
            json!({"kind": "project", "project": project.to_string()})
        );
        let back: ConnectorScope = serde_json::from_value(value).unwrap();
        assert_eq!(back, ConnectorScope::Project { project });
        assert_eq!(
            serde_json::to_value(ConnectorScope::Defaults).unwrap(),
            json!({"kind": "defaults"})
        );
    }

    #[test]
    fn settings_and_kinds_travel_as_words() {
        let info = ConnectorInfo {
            name: "plugin:hm:mailspring".to_owned(),
            kind: ConnectorKind::AppOnThisComputer,
            status: ConnectorStatus::NeedsSignIn,
            error: None,
            location: Some("http://127.0.0.1:2587/mcp".to_owned()),
            tools: Vec::new(),
            default: ConnectorSetting::Allowed,
            inherited: ConnectorSetting::Allowed,
            effective: ConnectorSetting::AskFirst,
            seen: 1,
        };
        let value = serde_json::to_value(&info).unwrap();
        assert_eq!(value["kind"], "app_on_this_computer");
        assert_eq!(value["status"], "needs_sign_in");
        assert_eq!(value["default"], "allowed");
        assert_eq!(value["effective"], "ask");
        assert_eq!(
            serde_json::from_value::<ConnectorInfo>(value).unwrap(),
            info
        );
    }

    #[test]
    fn a_change_without_a_connector_or_a_setting_reads_as_none() {
        let change: ConnectorChangeSpec = serde_json::from_value(json!({})).unwrap();
        assert_eq!(
            change,
            ConnectorChangeSpec {
                connector: None,
                setting: None
            }
        );
        let report: ConnectorsReport = serde_json::from_value(json!({"connectors": []})).unwrap();
        assert_eq!(report, ConnectorsReport::default());
    }
}
