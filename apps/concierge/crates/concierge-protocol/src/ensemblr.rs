//! The Ensemblr Connector's link to Ensemblr on this Machine (ADR 0112,
//! ADR 0124): whether Ensemblr's control server can be reached, and the
//! Bridge Task, which receives the messages Ensemblr's agents send
//! Concierge. A report for [`ConnectorScope::Defaults`] carries it; a
//! change to either publishes [`Update::ConnectorsChanged`]. Also the
//! Ensemblr Projects a Concierge Project or Task links: its Tasks reach
//! those and no other through the Bridge.
//!
//! [`ConnectorScope::Defaults`]: crate::ConnectorScope::Defaults
//! [`Update::ConnectorsChanged`]: crate::Update::ConnectorsChanged

use concierge_core::{ProjectId, TaskId};
use serde::{Deserialize, Serialize};

use crate::wire;

/// What Settings shows under the Ensemblr Connector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnsemblrBridge {
    /// Whether Ensemblr can be reached.
    pub state: EnsemblrState,
    /// The Bridge Task, or `None`. A message from an Ensemblr agent goes to
    /// the Task that started or last steered the agent's Session tree
    /// (ADR 0256); the Bridge Task only takes the messages no such Task
    /// takes. With `None` that fallback is off, and a message nobody takes
    /// is saved in Ensemblr as a notification (ADR 0252). This Machine's
    /// alone; it never syncs.
    #[serde(default, with = "wire::optional_id")]
    pub task: Option<TaskId>,
    /// Whether the Bridge Task's Ensemblr Connector is off.
    #[serde(default)]
    pub task_off: bool,
    /// The Tasks Ensemblr is asking the user about.
    #[serde(default, with = "wire::ids")]
    pub confirming_tasks: Vec<TaskId>,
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

/// An Ensemblr Project: its Machine-local id, optional repository origin and name. A
/// Concierge Project or Task keeps the name it had when it was linked, so
/// a Machine without that Project can still show it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EnsemblrProjectInfo {
    /// Normalised repository origin, without credentials.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
}

/// Replaces the Ensemblr Projects a Concierge Project links for every Task
/// in it, or a Task links itself: a Task reaches its Project's and its own,
/// each id once, and a Task that reaches none gets no Ensemblr server.
/// An empty list unlinks every one.
///
/// Each id and name is 1 to
/// [`MAX_ENSEMBLR_PROJECT_ID`](concierge_core::MAX_ENSEMBLR_PROJECT_ID)
/// bytes and 1 to
/// [`MAX_ENSEMBLR_PROJECT_NAME`](concierge_core::MAX_ENSEMBLR_PROJECT_NAME)
/// characters, without control characters, and a list holds at most
/// [`MAX_LINKED_ENSEMBLR_PROJECTS`](concierge_core::MAX_LINKED_ENSEMBLR_PROJECTS);
/// anything else fails with
/// [`FailureKind::InvalidRequest`](crate::FailureKind::InvalidRequest).
/// An id given twice is kept once. A Project or Task the daemon doesn't
/// know fails with `UnknownProject` or `UnknownTask`. Answered with
/// [`Response::Done`](crate::Response::Done).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnsemblrLinks {
    /// Whose links they are.
    pub owner: EnsemblrLinkOwner,
    /// The Ensemblr Projects, in the order to show them.
    pub projects: Vec<EnsemblrProjectInfo>,
}

/// Whose links an [`EnsemblrLinks`] replaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EnsemblrLinkOwner {
    /// A Concierge Project's, for every Task in it.
    Project {
        /// The Project.
        #[serde(with = "wire::id")]
        id: ProjectId,
    },
    /// A Task's own, beside its Project's.
    Task {
        /// The Task.
        #[serde(with = "wire::id")]
        id: TaskId,
    },
}

#[cfg(test)]
mod tests {
    use concierge_core::TaskId;
    use serde_json::json;

    use concierge_core::ProjectId;

    use super::{
        EnsemblrBridge, EnsemblrLinkOwner, EnsemblrLinks, EnsemblrProjectInfo, EnsemblrState,
    };
    use crate::{Request, Response};

    #[test]
    fn the_bridge_names_its_state_and_its_task() {
        let task: TaskId = "00000000-0000-0000-0000-000000000007".parse().unwrap();
        let bridge = EnsemblrBridge {
            state: EnsemblrState::Untrusted {
                reason: "It isn't private to you.".to_owned(),
            },
            task: Some(task),
            task_off: false,
            confirming_tasks: Vec::new(),
        };
        let value = serde_json::to_value(&bridge).unwrap();
        assert_eq!(
            value,
            json!({
                "state": {"kind": "untrusted", "reason": "It isn't private to you."},
                "task": task.to_string(),
                "task_off": false,
                "confirming_tasks": []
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
    fn task_off_reads_back_and_may_be_absent() {
        let wire = json!({"state": {"kind": "running"}, "task_off": true});
        let bridge: EnsemblrBridge = serde_json::from_value(wire).unwrap();
        assert!(bridge.task_off);
        assert_eq!(
            serde_json::to_value(&bridge).unwrap()["task_off"],
            json!(true)
        );
        let older: EnsemblrBridge =
            serde_json::from_value(json!({"state": {"kind": "running"}})).unwrap();
        assert!(!older.task_off);
    }

    #[test]
    fn confirming_tasks_read_back_and_may_be_absent() {
        let task = "00000000-0000-0000-0000-000000000007";
        let wire = json!({"state": {"kind": "running"}, "confirming_tasks": [task]});
        let bridge: EnsemblrBridge = serde_json::from_value(wire).unwrap();
        assert_eq!(
            bridge.confirming_tasks,
            vec![task.parse::<TaskId>().unwrap()]
        );
        assert_eq!(
            serde_json::to_value(&bridge).unwrap()["confirming_tasks"],
            json!([task])
        );
        let older: EnsemblrBridge =
            serde_json::from_value(json!({"state": {"kind": "running"}})).unwrap();
        assert_eq!(older.confirming_tasks, Vec::<TaskId>::new());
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
    /// Returns an Ensemblr Project fixture for the supplied identifiers.
    fn website() -> EnsemblrProjectInfo {
        EnsemblrProjectInfo {
            origin: None,
            id: "4f1c2b7e".to_owned(),
            name: "Website".to_owned(),
        }
    }

    #[test]
    fn a_project_or_a_task_is_linked_to_ensemblr_projects_by_id_and_name() {
        let project: ProjectId = "00000000-0000-0000-0000-000000000003".parse().unwrap();
        let task: TaskId = "00000000-0000-0000-0000-000000000007".parse().unwrap();
        for (owner, owner_json) in [
            (
                EnsemblrLinkOwner::Project { id: project },
                json!({"type": "project", "id": project.to_string()}),
            ),
            (
                EnsemblrLinkOwner::Task { id: task },
                json!({"type": "task", "id": task.to_string()}),
            ),
        ] {
            let set = Request::SetEnsemblrProjects(EnsemblrLinks {
                owner,
                projects: vec![website()],
            });
            let value = serde_json::to_value(&set).unwrap();
            assert_eq!(
                value,
                json!({
                    "type": "set_ensemblr_projects",
                    "owner": owner_json,
                    "projects": [{"id": "4f1c2b7e", "name": "Website"}]
                })
            );
            assert_eq!(serde_json::from_value::<Request>(value).unwrap(), set);
        }
    }

    #[test]
    fn ensemblrs_projects_are_listed_by_id_and_name() {
        assert_eq!(
            serde_json::to_value(Request::ListEnsemblrProjects).unwrap(),
            json!({"type": "list_ensemblr_projects"})
        );
        let answer = Response::EnsemblrProjects {
            projects: vec![website()],
        };
        let value = serde_json::to_value(&answer).unwrap();
        assert_eq!(
            value["projects"],
            json!([{"id": "4f1c2b7e", "name": "Website"}])
        );
        assert_eq!(serde_json::from_value::<Response>(value).unwrap(), answer);
    }
}
