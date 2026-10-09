//! The Projects the sidebar shows, and how it groups the Task list: the
//! pinned Tasks first, then each Project's, then the rest. Also where a
//! row dropped on another one goes.

use std::cmp::Reverse;

use concierge_client::{ProjectInfo, TaskInfo};
use concierge_core::{ProjectId, TaskId};

use crate::model::tasks::TaskList;

/// Every Project the daemon reported, in the order it listed them: those
/// the user placed, then the rest by name.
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
    /// Its unarchived, unpinned Tasks, by place: the highest first.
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
    /// doesn't know yet, so no Task goes missing, by place.
    pub(crate) standalone: Vec<&'a TaskInfo>,
}

impl Sidebar<'_> {
    /// The unpinned Tasks of the list `task` shows in, in order: its
    /// Project's, or the ones that stand alone. Empty for a pinned Task or
    /// one the sidebar doesn't show.
    pub(crate) fn list_of(&self, task: TaskId) -> Vec<TaskId> {
        let holds = |tasks: &[&TaskInfo]| tasks.iter().any(|shown| shown.id == task);
        let list = self
            .projects
            .iter()
            .map(|group| group.tasks.as_slice())
            .chain([self.standalone.as_slice()])
            .find(|tasks| holds(tasks))
            .unwrap_or_default();
        list.iter().map(|shown| shown.id).collect()
    }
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
    // As the daemon orders a list when it places a Task in it.
    let by_place = |task: &&TaskInfo| (Reverse(task.place), task.id);
    for group in &mut groups {
        group.tasks.sort_by_key(by_place);
    }
    standalone.sort_by_key(by_place);
    Sidebar {
        pinned,
        projects: groups,
        standalone,
    }
}

/// Where a row dropped on another row of the same kind goes in that row's
/// list: pinned Tasks, a list of unpinned Tasks, or the Projects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DropPlace<Id> {
    /// Just above this one.
    Above(Id),
    /// Below them all.
    Last,
}

/// Where `dragged` goes when it is dropped on `target`, given `target`'s
/// list in order. A row of that list dragged down it lands just below
/// `target`; any other lands just above it. `None` when the drop changes
/// nothing.
pub(crate) fn drop_place<Id: Copy + PartialEq>(
    list: &[Id],
    dragged: Id,
    target: Id,
) -> Option<DropPlace<Id>> {
    if dragged == target {
        return None;
    }
    let at = |id| list.iter().position(|listed| *listed == id);
    let target_at = at(target)?;
    Some(match at(dragged) {
        Some(dragged_at) if dragged_at < target_at => list
            .get(target_at + 1)
            .map_or(DropPlace::Last, |below| DropPlace::Above(*below)),
        _ => DropPlace::Above(target),
    })
}

#[cfg(test)]
mod tests {
    use concierge_client::{ProjectInfo, TaskInfo, TaskStatus};
    use concierge_core::{AccessLevel, ApprovalMode, ProjectId, TaskId};

    use super::{DropPlace, ProjectGroup, ProjectList, drop_place, sidebar};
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
            place: i64::try_from(last_activity).unwrap_or(i64::MAX),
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
    fn a_row_dragged_down_lands_below_its_target_and_up_above_it() {
        let [a, b, c, d] = [1, 2, 3, 4].map(|n| task(n, None, 0).id);
        let list = [a, b, c];

        // Down: below the target, so the last place can be reached.
        assert_eq!(drop_place(&list, a, b), Some(DropPlace::Above(c)));
        assert_eq!(drop_place(&list, b, c), Some(DropPlace::Last));
        // Up, or in from outside: above the target.
        assert_eq!(drop_place(&list, c, a), Some(DropPlace::Above(a)));
        assert_eq!(drop_place(&list, d, c), Some(DropPlace::Above(c)));
        // On itself, or on a row that isn't in the list: nothing.
        assert_eq!(drop_place(&list, b, b), None);
        assert_eq!(drop_place(&list, a, d), None);
    }

    #[test]
    fn unpinned_tasks_go_by_place_not_by_activity() {
        let mut projects = ProjectList::default();
        projects.reset(vec![project(1, "Taxes")]);
        let mut tasks = TaskList::default();
        tasks.reset(vec![
            TaskInfo {
                place: 5,
                ..task(1, None, 30)
            },
            TaskInfo {
                place: 50,
                ..task(2, None, 10)
            },
            TaskInfo {
                place: 7,
                ..task(3, Some(1), 30)
            },
            TaskInfo {
                place: 9,
                ..task(4, Some(1), 20)
            },
        ]);

        let sidebar = sidebar(&tasks, &projects);

        assert_eq!(titles(&sidebar.standalone), ["Task 2", "Task 1"]);
        assert_eq!(titles(&sidebar.projects[0].tasks), ["Task 4", "Task 3"]);
        let [one, two, three, four] = [1, 2, 3, 4].map(|n| task(n, None, 0).id);
        assert_eq!(sidebar.list_of(one), [two, one]);
        assert_eq!(sidebar.list_of(three), [four, three]);
        assert_eq!(sidebar.list_of(task(9, None, 0).id), Vec::<TaskId>::new());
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
