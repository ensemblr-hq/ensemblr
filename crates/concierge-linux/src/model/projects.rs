//! The Projects the sidebar shows, and how it groups the Task list under
//! them.

use concierge_client::{ProjectInfo, TaskInfo};
use concierge_core::ProjectId;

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

/// What the sidebar lists: the Projects with their Tasks, then the Tasks
/// that stand alone.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Sidebar<'a> {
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
    for task in tasks.unarchived() {
        let group = task
            .project
            .and_then(|id| groups.iter_mut().find(|group| group.project.id == id));
        match group {
            Some(group) => group.tasks.push(task),
            None => standalone.push(task),
        }
    }
    Sidebar {
        projects: groups,
        standalone,
    }
}

#[cfg(test)]
mod tests {
    use concierge_client::{ProjectInfo, TaskInfo, TaskStatus};
    use concierge_core::{AccessLevel, ApprovalMode, ProjectId, TaskId};

    use super::{ProjectGroup, ProjectList, sidebar};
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
