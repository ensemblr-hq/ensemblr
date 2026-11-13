//! The Ensemblr Connector's link to Ensemblr on this Machine (ADR 0112,
//! ADR 0124): whether Ensemblr's control server can be reached, and the
//! Bridge Task, which receives the messages Ensemblr's agents send
//! Concierge. A report for [`ConnectorScope::Defaults`] carries it; a
//! change to either publishes [`Update::ConnectorsChanged`].
//!
//! [`ConnectorScope::Defaults`]: crate::ConnectorScope::Defaults
//! [`Update::ConnectorsChanged`]: crate::Update::ConnectorsChanged

use concierge_core::TaskId;
use serde::{Deserialize, Serialize};

use crate::wire;

/// What Settings shows under the Ensemblr Connector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnsemblrBridge {
    /// Whether Ensemblr can be reached.
    pub state: EnsemblrState,
    /// The Bridge Task, or `None`: then Concierge takes no messages, and
    /// an agent that writes to it is told nobody is listening. This
    /// Machine's alone; it never syncs.
    #[serde(default, with = "wire::optional_id")]
    pub task: Option<TaskId>,
}

/// Whether Ensemblr's control server can be reached on this Machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EnsemblrState {
    /// Its control file passed every check and `/health` answered. A Task
    /// with the Connector on gets its server.
    Running,
    /// There is no control file: Ensemblr isn't running here.
    NotRunning,
    /// There is neither a control file nor Release Ensemblr's data
    /// directory: Ensemblr was never run on this computer. The apps show no
    /// part of the Bridge.
    NotInstalled,
    /// The file is Ensemblr's, but another version of it wrote it: both
    /// apps ship together, so nothing is attached and nothing is taken until
    /// both are updated.
    VersionMismatch {
        /// The version Ensemblr's file names.
        ensemblr: String,
        /// This Concierge's version.
        concierge: String,
    },
    /// The file is there, but Ensemblr didn't answer, or refused the
    /// file's token.
    NotAnswering {
        /// Why, in words a person can act on.
        reason: String,
    },
    /// The file failed a check: it isn't private to the user, isn't a
    /// regular file, or isn't what Ensemblr writes. Nothing is attached.
    Untrusted {
        /// Which check, never what the file holds.
        reason: String,
    },
}

#[cfg(test)]
mod tests {
    use concierge_core::TaskId;
    use serde_json::json;

    use super::{EnsemblrBridge, EnsemblrState};
    use crate::{ConnectorsReport, Request};

    #[test]
    fn the_bridge_names_its_state_and_its_task() {
        let task: TaskId = "00000000-0000-0000-0000-000000000007".parse().unwrap();
        let bridge = EnsemblrBridge {
            state: EnsemblrState::Untrusted {
                reason: "It isn't private to you.".to_owned(),
            },
            task: Some(task),
        };
        let value = serde_json::to_value(&bridge).unwrap();
        assert_eq!(
            value,
            json!({
                "state": {"kind": "untrusted", "reason": "It isn't private to you."},
                "task": task.to_string()
            })
        );
        assert_eq!(
            serde_json::from_value::<EnsemblrBridge>(value).unwrap(),
            bridge
        );
        let idle: EnsemblrBridge =
            serde_json::from_value(json!({"state": {"kind": "not_running"}})).unwrap();
        assert_eq!(idle.state, EnsemblrState::NotRunning);
        assert_eq!(idle.task, None);
        assert_eq!(
            serde_json::to_value(EnsemblrState::Running).unwrap(),
            json!({"kind": "running"})
        );
    }

    #[test]
    fn not_installed_and_a_version_mismatch_have_their_own_kinds() {
        assert_eq!(
            serde_json::to_value(EnsemblrState::NotInstalled).unwrap(),
            json!({"kind": "not_installed"})
        );
        let mismatch = EnsemblrState::VersionMismatch {
            ensemblr: "0.3.1".to_owned(),
            concierge: "0.3.0".to_owned(),
        };
        let value = serde_json::to_value(&mismatch).unwrap();
        assert_eq!(
            value,
            json!({"kind": "version_mismatch", "ensemblr": "0.3.1", "concierge": "0.3.0"})
        );
        assert_eq!(
            serde_json::from_value::<EnsemblrState>(value).unwrap(),
            mismatch
        );
    }

    #[test]
    fn a_report_without_the_bridge_reads_as_none() {
        let report: ConnectorsReport = serde_json::from_value(json!({"connectors": []})).unwrap();
        assert_eq!(report.ensemblr, None);
    }

    #[test]
    fn the_bridge_task_is_set_or_cleared() {
        let task: TaskId = "00000000-0000-0000-0000-000000000007".parse().unwrap();
        let set = Request::SetEnsemblrTask { task: Some(task) };
        let value = serde_json::to_value(&set).unwrap();
        assert_eq!(
            value,
            json!({"type": "set_ensemblr_task", "task": task.to_string()})
        );
        assert_eq!(serde_json::from_value::<Request>(value).unwrap(), set);
        let cleared: Request =
            serde_json::from_value(json!({"type": "set_ensemblr_task"})).unwrap();
        assert_eq!(cleared, Request::SetEnsemblrTask { task: None });
    }
}
