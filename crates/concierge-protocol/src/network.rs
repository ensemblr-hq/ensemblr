//! The hosts a sandbox may reach below Home access, as Settings shows and
//! edits them (ADR 0017, ADR 0048).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// What the sandbox settings say about the network, read from
/// `sandbox.json` each time they are asked for. They apply to every Task
/// and every Run from the next time its `claude` starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkSettings {
    /// The settings file, or `None` when the daemon runs without one and
    /// every Task gets the built-in hosts only.
    pub file: Option<PathBuf>,
    /// Where `file` leads when it is a link, such as into the Nix store
    /// when home-manager writes it.
    #[serde(default)]
    pub link: Option<PathBuf>,
    /// Why the daemon can't change the file, or `None` when it can.
    #[serde(default)]
    pub read_only: Option<String>,
    /// Why the file couldn't be read, or `None` when it could. Every Task
    /// below Full access fails to start until it is fixed, and `allow` and
    /// `servers` are empty.
    #[serde(default)]
    pub problem: Option<String>,
    /// The hosts every level below Full access reaches: Claude Code's own.
    #[serde(default)]
    pub claude_hosts: Vec<String>,
    /// The hosts Folder access adds: package registries and GitHub.
    #[serde(default)]
    pub folder_access_hosts: Vec<String>,
    /// The hosts the user added, under `network.allow`. Folder access
    /// reaches them; Sandboxed doesn't.
    #[serde(default)]
    pub allow: Vec<String>,
    /// The exceptions MCP servers have, by name. Their hosts apply at
    /// every level below Full access.
    #[serde(default)]
    pub servers: Vec<ServerException>,
}

/// What one MCP server's exception adds to every sandbox below Full access.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerException {
    /// The server's name, as Claude Code knows it.
    pub name: String,
    /// Paths it may read, with `~` expanded.
    #[serde(default)]
    pub read: Vec<PathBuf>,
    /// Paths it may read and write, with `~` expanded.
    #[serde(default)]
    pub write: Vec<PathBuf>,
    /// Hosts it may reach.
    #[serde(default)]
    pub hosts: Vec<String>,
}

/// The hosts one MCP server's exception gets from now on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerHosts {
    /// The server's name, as `sandbox.json` has it.
    pub name: String,
    /// Its hosts, in the order Settings lists them.
    pub hosts: Vec<String>,
}

/// Where a Task's notice sends the user to deal with what it says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NoticeRemedy {
    /// Settings' Network section.
    NetworkSettings {
        /// The hosts the Task's proxy refused by then, for the section to
        /// offer to add.
        #[serde(default)]
        refused: Vec<String>,
    },
    /// Settings' Connectors section (ADR 0056).
    Connectors {
        /// The Connectors the notice is about, for the section to point
        /// out.
        #[serde(default)]
        connectors: Vec<String>,
    },
    /// A message that picks the turn up again where a change to the Task
    /// stopped it, in what the Task can do now.
    Continue,
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::{NetworkSettings, NoticeRemedy, ServerException, ServerHosts};
    use crate::message::{ClientFrame, RequestId};
    use crate::request::Request;
    use crate::response::Response;
    use crate::task::EntryKind;

    fn settings() -> NetworkSettings {
        NetworkSettings {
            file: Some(PathBuf::from("/home/ada/.config/concierge/sandbox.json")),
            link: None,
            read_only: None,
            problem: None,
            claude_hosts: vec!["anthropic.com".to_owned()],
            folder_access_hosts: vec!["github.com".to_owned()],
            allow: vec!["mcp.linear.app".to_owned()],
            servers: vec![ServerException {
                name: "notes".to_owned(),
                read: vec![PathBuf::from("/home/ada/Notes")],
                write: Vec::new(),
                hosts: vec!["api.notes.app".to_owned()],
            }],
        }
    }

    #[test]
    fn the_requests_and_answer_about_the_network_survive_the_wire() {
        for request in [
            Request::NetworkSettings,
            Request::SetNetworkSettings {
                allow: vec!["mcp.linear.app".to_owned(), "*.example.com".to_owned()],
                servers: vec![ServerHosts {
                    name: "notes".to_owned(),
                    hosts: Vec::new(),
                }],
            },
        ] {
            let frame = ClientFrame {
                id: RequestId(4),
                request,
            };
            let json = serde_json::to_value(&frame).unwrap();
            let back: ClientFrame = serde_json::from_value(json).unwrap();
            assert_eq!(back, frame);
        }
        let answer = Response::NetworkSettings {
            settings: Box::new(settings()),
        };
        let json = serde_json::to_value(&answer).unwrap();
        assert_eq!(json["type"], "network_settings");
        assert_eq!(json["settings"]["allow"], json!(["mcp.linear.app"]));
        assert_eq!(serde_json::from_value::<Response>(json).unwrap(), answer);
    }

    #[test]
    fn settings_with_only_a_problem_read_with_empty_lists() {
        let read: NetworkSettings = serde_json::from_value(json!({
            "file": "/cfg/sandbox.json",
            "problem": "/cfg/sandbox.json isn't valid",
        }))
        .unwrap();

        assert_eq!(
            read.problem.as_deref(),
            Some("/cfg/sandbox.json isn't valid")
        );
        assert!(read.allow.is_empty() && read.servers.is_empty());
        assert_eq!((read.link, read.read_only), (None, None));
    }

    #[test]
    fn a_notice_carries_its_remedy_and_one_from_before_carries_none() {
        let notice = EntryKind::Notice {
            text: "The MCP server \"linear\" didn't start.".to_owned(),
            remedy: Some(NoticeRemedy::NetworkSettings {
                refused: vec!["mcp.linear.app".to_owned()],
            }),
        };
        let json = serde_json::to_value(&notice).unwrap();
        assert_eq!(
            json["remedy"],
            json!({"type": "network_settings", "refused": ["mcp.linear.app"]})
        );
        assert_eq!(serde_json::from_value::<EntryKind>(json).unwrap(), notice);

        let old: EntryKind =
            serde_json::from_value(json!({"type": "notice", "text": "Stopped."})).unwrap();
        assert_eq!(
            old,
            EntryKind::Notice {
                text: "Stopped.".to_owned(),
                remedy: None
            }
        );
    }
}
