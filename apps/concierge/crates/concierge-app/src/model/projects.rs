//! The Projects the sidebar shows, and how it groups the Task list: the
//! pinned Tasks first, then each Project's, then the rest. Also where a
//! row dropped on another one goes.

pub(crate) mod screen;

use std::cmp::Reverse;
use std::collections::HashMap;

use concierge_client::{ProjectInfo, TaskInfo};
use concierge_core::{ProjectId, TaskId};

use crate::model::tasks::TaskList;
use crate::words::{msg, tr_with};
use ensemblr_lang::Msg;

/// What the question before deleting a Project says goes with it.
pub(crate) const DELETION_NOTE: Msg = msg("projects-delete-note");

/// The question before deleting the Project called `name`.
pub(crate) fn deletion_question(name: &str) -> String {
    tr_with("projects-delete-question", &[("name", name.into())])
}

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

    /// Replaces the Project the daemon changed, keeping its place. A Project
    /// the list doesn't hold is left for the next read to bring.
    pub(crate) fn changed(&mut self, changed: ProjectInfo) {
        if let Some(known) = self
            .projects
            .iter_mut()
            .find(|project| project.id == changed.id)
        {
            *known = changed;
        }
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

impl<'a> ProjectGroup<'a> {
    /// Whether the open Task is one of its Tasks.
    pub(crate) fn holds(&self, selected: Option<TaskId>) -> bool {
        self.tasks.iter().any(|task| Some(task.id) == selected)
    }

    /// The Tasks the sidebar shows under it: all of them, or only the open
    /// one while the user has it collapsed.
    pub(crate) fn shown(
        &self,
        collapsed: bool,
        selected: Option<TaskId>,
    ) -> impl Iterator<Item = &'a TaskInfo> + '_ {
        self.tasks
            .iter()
            .copied()
            .filter(move |task| !collapsed || Some(task.id) == selected)
    }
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
    /// The unpinned Tasks of `task`'s list, in order: those of its
    /// Project, or those in none, as the daemon places them. Empty for a
    /// pinned Task or one the sidebar doesn't show.
    ///
    /// The Tasks that stand alone include those of a Project the list
    /// doesn't know yet, which belong to another list.
    pub(crate) fn list_of(&self, task: TaskId) -> Vec<TaskId> {
        let lists = self
            .projects
            .iter()
            .map(|group| group.tasks.as_slice())
            .chain([self.standalone.as_slice()]);
        for tasks in lists {
            if let Some(target) = tasks.iter().find(|shown| shown.id == task) {
                return tasks
                    .iter()
                    .filter(|shown| shown.project == target.project)
                    .map(|shown| shown.id)
                    .collect();
            }
        }
        Vec::new()
    }
}

impl Sidebar<'_> {
    /// The Tasks top to bottom, as the sidebar shows them while `selected`
    /// is open: the pinned ones, each Project's, then those that stand
    /// alone. Under a Project `collapsed` says is collapsed, only the open
    /// Task shows.
    pub(crate) fn shown_order(
        &self,
        collapsed: impl Fn(ProjectId) -> bool,
        selected: Option<TaskId>,
    ) -> Vec<TaskId> {
        let projects = self
            .projects
            .iter()
            .flat_map(|group| group.shown(collapsed(group.project.id), selected));
        self.pinned
            .iter()
            .copied()
            .chain(projects)
            .chain(self.standalone.iter().copied())
            .map(|task| task.id)
            .collect()
    }
}

/// The Task one row below `current` in `order`, or above it when not
/// `down`. With no Task of `order` open, the first, or the last going up.
/// `None` past either end.
pub(crate) fn step(order: &[TaskId], current: Option<TaskId>, down: bool) -> Option<TaskId> {
    let at = current.and_then(|current| order.iter().position(|task| *task == current));
    let next = match (at, down) {
        (None, true) => Some(0),
        (None, false) => order.len().checked_sub(1),
        (Some(at), true) => Some(at + 1),
        (Some(at), false) => at.checked_sub(1),
    };
    next.and_then(|index| order.get(index)).copied()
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
    let at: HashMap<ProjectId, usize> = groups
        .iter()
        .enumerate()
        .map(|(index, group)| (group.project.id, index))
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
            .and_then(|id| at.get(&id))
            .and_then(|index| groups.get_mut(*index));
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

    use super::{DropPlace, ProjectGroup, ProjectList, drop_place, sidebar, step};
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
            read_only: Vec::new(),
            conflicts: Vec::new(),
            places: Vec::new(),
            account: concierge_core::AccountChoice::ThisMachineOnly,
            ensemblr_projects: Vec::new(),
        }
    }

    #[test]
    fn a_changed_project_replaces_the_one_with_its_id_and_keeps_its_place() {
        let mut list = ProjectList::default();
        list.reset(vec![project(1, "Taxes"), project(2, "Travel")]);

        list.changed(project(1, "Taxes 2026"));
        list.changed(project(9, "Unknown"));

        let names: Vec<_> = list.iter().map(|project| project.name.as_str()).collect();
        assert_eq!(names, ["Taxes 2026", "Travel"]);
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
    fn a_task_of_a_project_not_loaded_yet_is_in_its_own_list() {
        let projects = ProjectList::default();
        let mut tasks = TaskList::default();
        tasks.reset(vec![
            task(1, None, 30),
            task(2, Some(7), 20),
            task(3, None, 10),
        ]);

        let sidebar = sidebar(&tasks, &projects);

        assert_eq!(titles(&sidebar.standalone), ["Task 1", "Task 2", "Task 3"]);
        let [one, two, three] = [1, 2, 3].map(|n| task(n, None, 0).id);
        assert_eq!(sidebar.list_of(one), [one, three]);
        assert_eq!(sidebar.list_of(two), [two]);
    }

    #[test]
    fn a_collapsed_project_shows_only_the_open_task() {
        let mut projects = ProjectList::default();
        projects.reset(vec![project(1, "Taxes")]);
        let mut tasks = TaskList::default();
        tasks.reset(vec![task(1, Some(1), 20), task(2, Some(1), 10)]);
        let sidebar = sidebar(&tasks, &projects);
        let group = &sidebar.projects[0];
        let [one, two] = [1, 2].map(|n| task(n, None, 0).id);
        let shown = |collapsed, selected| {
            let shown: Vec<&TaskInfo> = group.shown(collapsed, selected).collect();
            titles(&shown)
        };

        assert_eq!(shown(false, Some(two)), ["Task 1", "Task 2"]);
        assert_eq!(shown(true, Some(two)), ["Task 2"]);
        assert_eq!(shown(true, None), Vec::<String>::new());
        assert!(group.holds(Some(one)));
        assert!(!group.holds(None));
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

    #[test]
    fn the_shown_order_runs_pinned_projects_then_standalone_and_skips_collapsed_tasks() {
        let mut projects = ProjectList::default();
        projects.reset(vec![project(1, "Taxes"), project(2, "Garden")]);
        let mut pinned = task(5, Some(2), 1);
        pinned.pinned = Some(1);
        let mut tasks = TaskList::default();
        tasks.reset(vec![
            task(1, Some(1), 30),
            task(2, Some(2), 20),
            task(3, Some(2), 10),
            task(4, None, 40),
            pinned,
        ]);
        let shown = sidebar(&tasks, &projects);
        let id = |n: u8| task(n, None, 0).id;

        assert_eq!(
            shown.shown_order(|_| false, None),
            [id(5), id(1), id(2), id(3), id(4)]
        );
        // A collapsed Project shows only its open Task.
        let garden = project_id(2);
        assert_eq!(
            shown.shown_order(|project| project == garden, Some(id(3))),
            [id(5), id(1), id(3), id(4)]
        );
    }

    #[test]
    fn stepping_moves_one_row_and_stops_at_either_end() {
        let id = |n: u8| task(n, None, 0).id;
        let order = [id(1), id(2), id(3)];

        assert_eq!(step(&order, Some(id(2)), true), Some(id(3)));
        assert_eq!(step(&order, Some(id(2)), false), Some(id(1)));
        assert_eq!(step(&order, Some(id(3)), true), None);
        assert_eq!(step(&order, Some(id(1)), false), None);
        // From nothing open, or a Task the sidebar doesn't show, it starts
        // at an end.
        assert_eq!(step(&order, None, true), Some(id(1)));
        assert_eq!(step(&order, Some(id(9)), false), Some(id(3)));
        assert_eq!(step(&[], None, true), None);
    }
}
