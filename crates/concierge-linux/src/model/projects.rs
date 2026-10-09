//! The Projects the sidebar shows, and how it groups the Task list: the
//! pinned Tasks first, then each Project's, then the rest.

use concierge_client::{ProjectInfo, TaskInfo};
use concierge_core::{ProjectId, TaskId};

use crate::model::tasks::TaskList;

/// Every Project the daemon reported, in the order it listed them: by name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ProjectList {
    projects: Vec<ProjectInfo>,
}

impl ProjectList {
    /// Replaces the list with what the daemon answered, keeping its order.
    pub(crate) fn reset(&mut self, projects: Vec<ProjectInfo>) {
        self.projects = projects;
    }

    /// Every Project, in the daemon's order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &ProjectInfo> {
        self.projects.iter()
    }

    /// The Project with `id`.
    pub(crate) fn get(&self, id: ProjectId) -> Option<&ProjectInfo> {
        self.projects.iter().find(|project| project.id == id)
    }

    /// Whether the list knows the Project `id`.
    pub(crate) fn contains(&self, id: ProjectId) -> bool {
        self.get(id).is_some()
    }
}

/// One Project in the sidebar, with its Tasks under it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ProjectGroup<'a> {
    pub(crate) project: &'a ProjectInfo,
    /// Its unarchived Tasks, the most recently active first.
    pub(crate) tasks: Vec<&'a TaskInfo>,
}

/// What the sidebar lists: the pinned Tasks, the Projects with their
/// Tasks, then the Tasks that stand alone. A pinned Task shows only among
/// the pinned ones.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Sidebar<'a> {
    /// Unarchived pinned Tasks, in the order the user gave them, wherever
    /// they belong.
    pub(crate) pinned: Vec<&'a TaskInfo>,
    pub(crate) projects: Vec<ProjectGroup<'a>>,
    /// Unarchived Tasks without a Project, and those whose Project the list
    /// doesn't know yet, so no Task goes missing.
    pub(crate) standalone: Vec<&'a TaskInfo>,
}

/// Groups the unarchived Tasks under their Projects.
pub(crate) fn sidebar<'a>(tasks: &'a TaskList, projects: &'a ProjectList) -> Sidebar<'a> {
    let mut groups: Vec<ProjectGroup<'a>> = projects
        .iter()
        .map(|project| ProjectGroup {
            project,
            tasks: Vec::new(),
        })
        .collect();
    let mut standalone = Vec::new();
    let mut pinned = Vec::new();
    for task in tasks.unarchived() {
        if task.pinned.is_some() {
            pinned.push(task);
            continue;
        }
        let group = task
            .project
            .and_then(|id| groups.iter_mut().find(|group| group.project.id == id));
        match group {
            Some(group) => group.tasks.push(task),
            None => standalone.push(task),
        }
    }
    // Stable, so pinned Tasks with the same rank keep the activity order.
    pinned.sort_by_key(|task| task.pinned);
    Sidebar {
        pinned,
        projects: groups,
        standalone,
    }
}

/// Where a Task dropped on a pinned Task goes among the pinned Tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PinPlace {
    /// Just above this pinned Task.
    Above(TaskId),
    /// Below them all.
    Last,
}

/// Where `dragged` goes when it is dropped on the pinned Task `target`,
/// given the pinned Tasks in order. A pinned Task dragged down the list
/// lands just below `target`; any other lands just above it. `None` when
/// the drop changes nothing.
pub(crate) fn pin_drop(pinned: &[TaskId], dragged: TaskId, target: TaskId) -> Option<PinPlace> {
    if dragged == target {
        return None;
    }
    let at = |task| pinned.iter().position(|pinned| *pinned == task);
    let target_at = at(target)?;
    Some(match at(dragged) {
        Some(dragged_at) if dragged_at < target_at => pinned
            .get(target_at + 1)
            .map_or(PinPlace::Last, |below| PinPlace::Above(*below)),
        _ => PinPlace::Above(target),
    })
}

#[cfg(test)]
mod tests {
    use concierge_client::{ProjectInfo, TaskInfo, TaskStatus};
    use concierge_core::{AccessLevel, ApprovalMode, ProjectId, TaskId};

    use super::{PinPlace, ProjectGroup, ProjectList, pin_drop, sidebar};
    use crate::model::tasks::TaskList;

    fn project_id(n: u8) -> ProjectId {
        format!("0190f0e2-6c1e-7b1a-9f00-0000000001{n:02}")
            .parse()
            .unwrap()
    }

    fn project(n: u8, name: &str) -> ProjectInfo {
        ProjectInfo {
            id: project_id(n),
            name: name.to_owned(),
            folders: Vec::new(),
        }
    }

    fn task(n: u8, project: Option<u8>, last_activity: u64) -> TaskInfo {
        TaskInfo {
            id: format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
                .parse::<TaskId>()
                .unwrap(),
            title: Some(format!("Task {n}")),
            archived: false,
            pinned: None,
            project: project.map(project_id),
            folders: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Ask,
            model: None,
            status: TaskStatus::Idle,
            created: 0,
            last_activity,
        }
    }

    fn titles(tasks: &[&TaskInfo]) -> Vec<String> {
        tasks.iter().filter_map(|task| task.title.clone()).collect()
    }

    #[test]
    fn projects_keep_the_order_the_daemon_listed_them_in() {
        let mut list = ProjectList::default();
        list.reset(vec![
            project(2, "Garden"),
            project(1, "taxes"),
            project(3, "Trip"),
        ]);

        let names: Vec<&str> = list.iter().map(|project| project.name.as_str()).collect();
        assert_eq!(names, ["Garden", "taxes", "Trip"]);
    }

    #[test]
    fn a_list_the_daemon_sends_again_replaces_the_old_one() {
        let mut list = ProjectList::default();
        list.reset(vec![project(1, "Alpha"), project(2, "Beta")]);

        list.reset(vec![project(2, "Beta")]);

        assert!(!list.contains(project_id(1)));
        assert_eq!(
            list.get(project_id(2)).map(|p| p.name.as_str()),
            Some("Beta")
        );
    }

    #[test]
    fn tasks_sit_under_their_project_and_the_rest_stand_alone() {
        let mut projects = ProjectList::default();
        projects.reset(vec![project(2, "Garden"), project(1, "Taxes")]);
        let mut tasks = TaskList::default();
        tasks.reset(vec![
            task(1, Some(1), 10),
            task(2, None, 20),
            task(3, Some(1), 30),
            task(4, None, 5),
        ]);

        let sidebar = sidebar(&tasks, &projects);

        assert_eq!(sidebar.projects[0].project.name, "Garden");
        assert_eq!(titles(&sidebar.projects[0].tasks), Vec::<String>::new());
        assert_eq!(sidebar.projects[1].project.name, "Taxes");
        assert_eq!(titles(&sidebar.projects[1].tasks), ["Task 3", "Task 1"]);
        assert_eq!(titles(&sidebar.standalone), ["Task 2", "Task 4"]);
    }

    #[test]
    fn pinned_tasks_come_first_in_their_order_and_leave_their_groups() {
        let mut projects = ProjectList::default();
        projects.reset(vec![project(1, "Taxes")]);
        let mut tasks = TaskList::default();
        tasks.reset(vec![
            TaskInfo {
                pinned: Some(20),
                ..task(1, Some(1), 10)
            },
            task(2, None, 20),
            TaskInfo {
                pinned: Some(-5),
                ..task(3, None, 30)
            },
            task(4, Some(1), 5),
            TaskInfo {
                pinned: Some(0),
                archived: true,
                ..task(5, None, 40)
            },
        ]);

        let sidebar = sidebar(&tasks, &projects);

        assert_eq!(titles(&sidebar.pinned), ["Task 3", "Task 1"]);
        assert_eq!(titles(&sidebar.projects[0].tasks), ["Task 4"]);
        assert_eq!(titles(&sidebar.standalone), ["Task 2"]);
    }

    #[test]
    fn a_pinned_task_dragged_down_lands_below_its_target_and_up_above_it() {
        let [a, b, c, d] = [1, 2, 3, 4].map(|n| task(n, None, 0).id);
        let pinned = [a, b, c];

        // Down: below the target, so the last place can be reached.
        assert_eq!(pin_drop(&pinned, a, b), Some(PinPlace::Above(c)));
        assert_eq!(pin_drop(&pinned, b, c), Some(PinPlace::Last));
        // Up, or in from outside: above the target.
        assert_eq!(pin_drop(&pinned, c, a), Some(PinPlace::Above(a)));
        assert_eq!(pin_drop(&pinned, d, c), Some(PinPlace::Above(c)));
        // On itself, or on a Task that isn't pinned: nothing.
        assert_eq!(pin_drop(&pinned, b, b), None);
        assert_eq!(pin_drop(&pinned, a, d), None);
    }

    #[test]
    fn a_task_whose_project_isnt_known_yet_stands_alone() {
        let projects = ProjectList::default();
        let mut tasks = TaskList::default();
        tasks.reset(vec![task(1, Some(7), 10)]);

        let sidebar = sidebar(&tasks, &projects);

        assert_eq!(sidebar.projects, Vec::<ProjectGroup<'_>>::new());
        assert_eq!(titles(&sidebar.standalone), ["Task 1"]);
    }

    #[test]
    fn an_archived_task_leaves_its_project() {
        let mut projects = ProjectList::default();
        projects.reset(vec![project(1, "Taxes")]);
        let mut tasks = TaskList::default();
        tasks.reset(vec![TaskInfo {
            archived: true,
            ..task(1, Some(1), 10)
        }]);

        assert_eq!(
            sidebar(&tasks, &projects).projects[0].tasks,
            Vec::<&TaskInfo>::new()
        );
    }
}
