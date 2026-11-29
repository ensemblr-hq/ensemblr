//! The Task list the sidebar shows, kept current from the daemon's Task
//! list subscription.

use concierge_client::TaskInfo;
use concierge_core::TaskId;

use crate::words::msg;
use ensemblr_lang::Msg;

/// What the sidebar calls a Task that has no title yet.
pub(crate) const UNTITLED: Msg = msg("main-window-untitled-task");

/// Every Task the daemon reported, the most recently active first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TaskList {
    tasks: Vec<TaskInfo>,
}

impl TaskList {
    /// Replaces the list, after subscribing or resubscribing.
    pub(crate) fn reset(&mut self, tasks: Vec<TaskInfo>) {
        self.tasks = tasks;
        self.sort();
    }

    /// Takes in a Task that was created or changed.
    pub(crate) fn changed(&mut self, task: TaskInfo) {
        match self.tasks.iter_mut().find(|known| known.id == task.id) {
            Some(known) => *known = task,
            None => self.tasks.push(task),
        }
        self.sort();
    }

    /// Lets go of a Task that was deleted.
    pub(crate) fn deleted(&mut self, id: TaskId) {
        self.tasks.retain(|task| task.id != id);
    }

    /// The Tasks the sidebar lists: everything not archived.
    pub(crate) fn unarchived(&self) -> impl Iterator<Item = &TaskInfo> {
        self.tasks.iter().filter(|task| !task.archived)
    }

    /// Every Task, archived ones included.
    pub(crate) fn all(&self) -> impl Iterator<Item = &TaskInfo> {
        self.tasks.iter()
    }

    /// How many Tasks wait for the user: to allow something, or to answer
    /// Claude's Questions. Archived ones count; a Run waits all the same.
    pub(crate) fn waiting_for_user(&self) -> usize {
        self.tasks
            .iter()
            .filter(|task| task.status.awaits_user())
            .count()
    }

    /// The Task with `id`, archived or not.
    pub(crate) fn get(&self, id: TaskId) -> Option<&TaskInfo> {
        self.tasks.iter().find(|task| task.id == id)
    }

    fn sort(&mut self) {
        self.tasks.sort_by(|a, b| {
            b.last_activity
                .cmp(&a.last_activity)
                .then(b.created.cmp(&a.created))
        });
    }
}

/// The title the UI shows for `task`.
pub(crate) fn title(task: &TaskInfo) -> &str {
    task.title.as_deref().unwrap_or(UNTITLED.get())
}

#[cfg(test)]
mod tests {
    use concierge_client::{TaskInfo, TaskStatus};
    use concierge_core::{AccessLevel, ApprovalMode, TaskId};

    use super::{TaskList, title};

    fn task(n: u8, last_activity: u64) -> TaskInfo {
        TaskInfo {
            id: format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
                .parse::<TaskId>()
                .unwrap(),
            title: None,
            archived: false,
            pinned: None,
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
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
            last_activity,
            place: i64::try_from(last_activity).unwrap_or(i64::MAX),
            places: Vec::new(),
            account: concierge_core::AccountChoice::ThisMachineOnly,
            can_change_account: false,
            ensemblr_projects: Vec::new(),
        }
    }

    fn ids(list: &TaskList) -> Vec<TaskId> {
        list.unarchived().map(|task| task.id).collect()
    }

    #[test]
    fn the_most_recently_active_task_comes_first() {
        let mut list = TaskList::default();
        list.reset(vec![task(1, 10), task(2, 30), task(3, 20)]);

        assert_eq!(ids(&list), [task(2, 0).id, task(3, 0).id, task(1, 0).id]);
    }

    #[test]
    fn a_changed_task_moves_to_where_its_activity_puts_it() {
        let mut list = TaskList::default();
        list.reset(vec![task(1, 10), task(2, 20)]);

        list.changed(task(1, 30));
        list.changed(task(3, 5));

        assert_eq!(ids(&list), [task(1, 0).id, task(2, 0).id, task(3, 0).id]);
    }

    #[test]
    fn an_archived_task_leaves_the_sidebar_but_stays_known() {
        let mut list = TaskList::default();
        list.reset(vec![task(1, 10)]);

        list.changed(TaskInfo {
            archived: true,
            ..task(1, 10)
        });

        assert_eq!(ids(&list), []);
        assert!(list.get(task(1, 0).id).is_some());
    }

    #[test]
    fn tasks_waiting_for_an_approval_or_an_answer_are_counted() {
        let mut list = TaskList::default();
        list.reset(vec![
            TaskInfo {
                status: TaskStatus::AwaitingAnswer,
                archived: true,
                ..task(1, 1)
            },
            TaskInfo {
                status: TaskStatus::AwaitingApproval,
                ..task(2, 2)
            },
            TaskInfo {
                status: TaskStatus::Working,
                ..task(3, 3)
            },
        ]);

        assert_eq!(list.waiting_for_user(), 2);
    }

    #[test]
    fn a_task_without_a_title_is_called_new_task() {
        assert_eq!(title(&task(1, 0)), "New Task");
        assert_eq!(
            title(&TaskInfo {
                title: Some("Trip".to_owned()),
                ..task(1, 0)
            }),
            "Trip"
        );
    }
}
