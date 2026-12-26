//! Naming a Task on the command line: its id, or enough of the start of it.

use std::convert::Infallible;
use std::str::FromStr;

use concierge_client::{Client, TaskInfo};
use concierge_core::TaskId;

use crate::CliError;

/// Whether two names are the same in any case, letters outside ASCII
/// included (`Ärger` and `ärger`).
///
/// `left` and `right` are the names to compare. Returns whether they match.
pub(crate) fn same_name(left: &str, right: &str) -> bool {
    left.to_lowercase() == right.to_lowercase()
}

/// A Task as the user typed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TaskRef(String);

impl FromStr for TaskRef {
    type Err = Infallible;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Ok(Self(text.trim().to_ascii_lowercase()))
    }
}

impl TaskRef {
    /// The Task this names when it is a whole id.
    pub(crate) fn id(&self) -> Option<TaskId> {
        self.0.parse().ok()
    }

    /// The Task this names, asking the daemon when it's only the start of
    /// an id.
    pub(crate) async fn resolve(&self, client: &Client) -> Result<TaskId, CliError> {
        if let Ok(id) = self.0.parse() {
            return Ok(id);
        }
        let tasks = client.list_tasks(true).await?;
        self.pick(&tasks)
    }

    fn pick(&self, tasks: &[TaskInfo]) -> Result<TaskId, CliError> {
        if self.0.is_empty() {
            return Err(CliError::Usage("name a Task by its id".to_owned()));
        }
        let matching: Vec<TaskId> = tasks
            .iter()
            .map(|task| task.id)
            .filter(|id| id.to_string().starts_with(&self.0))
            .collect();
        match matching.as_slice() {
            [id] => Ok(*id),
            [] => Err(CliError::Usage(format!(
                "no Task's id starts with {}; `concierge tasks --all` lists them",
                self.0
            ))),
            several => Err(CliError::Usage(format!(
                "{} Tasks' ids start with {}; type more of it",
                several.len(),
                self.0
            ))),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use concierge_client::{TaskInfo, TaskStatus};
    use concierge_core::{AccessLevel, ApprovalMode};

    use super::TaskRef;

    /// An idle Task with the id `id` and nothing else set.
    pub(crate) fn task(id: &str) -> TaskInfo {
        TaskInfo {
            id: id.parse().unwrap(),
            title: None,
            archived: false,
            pinned: None,
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            places: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Ask,
            model: None,
            thinking_level: None,
            harness: concierge_core::Harness::ClaudeCode,
            harness_missing: false,
            can_change_harness: false,
            status: TaskStatus::Idle,
            created: 0,
            last_activity: 0,
            place: 0,
            account: concierge_core::AccountChoice::ThisMachineOnly,
            can_change_account: false,
            ensemblr_projects: Vec::new(),
        }
    }

    #[test]
    fn a_unique_start_of_an_id_names_its_task() {
        let tasks = [
            task("0190f0e2-6c1e-7b1a-9f00-000000000001"),
            task("0190f0e2-6c1e-7b1a-9f00-000000000002"),
            task("0290f0e2-6c1e-7b1a-9f00-000000000003"),
        ];

        let picked = "0290".parse::<TaskRef>().unwrap().pick(&tasks).unwrap();

        assert_eq!(picked, tasks[2].id);
    }

    #[test]
    fn an_ambiguous_or_unknown_start_is_refused() {
        let tasks = [
            task("0190f0e2-6c1e-7b1a-9f00-000000000001"),
            task("0190f0e2-6c1e-7b1a-9f00-000000000002"),
        ];

        for typed in ["0190", "ffff", ""] {
            assert!(
                typed.parse::<TaskRef>().unwrap().pick(&tasks).is_err(),
                "{typed}"
            );
        }
    }
}
