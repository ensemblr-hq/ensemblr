//! The sidebar grouped by Account (ADR 0097), and the things of one
//! Account, counted for signing out or listed for moving them first.

use concierge_client::{AutomationInfo, ConciergeSkill, ProjectInfo, TaskInfo};
use concierge_core::{AccountChoice, TaskId};

use super::{Accounts, Leaving};
use crate::model::projects::{ProjectGroup, Sidebar};
use crate::model::tasks::TaskList;

/// One Account's part of the sidebar: its Projects with their Tasks, its
/// Tasks that stand alone and its Automations. Pinned Tasks stay together
/// above every group.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct AccountGroup<'a> {
    pub(crate) account: AccountChoice,
    pub(crate) projects: Vec<&'a ProjectGroup<'a>>,
    pub(crate) standalone: Vec<&'a TaskInfo>,
    pub(crate) automations: Vec<&'a AutomationInfo>,
}

impl AccountGroup<'_> {
    pub(crate) fn is_empty(&self) -> bool {
        self.projects.is_empty() && self.standalone.is_empty() && self.automations.is_empty()
    }

    /// Whether the open Task is in the group.
    pub(crate) fn holds(&self, selected: Option<TaskId>) -> bool {
        self.projects.iter().any(|project| project.holds(selected))
            || self.standalone.iter().any(|task| Some(task.id) == selected)
    }
}

/// `sidebar` and `automations` split by where each thing lives: a group per
/// Account, empty ones too, in the order the Machine signed in to them;
/// then any Account the Machine has left that still has things here; then
/// This Machine only, when something lives there or it is one of `also`,
/// the places something is being made in.
pub(crate) fn by_account<'a>(
    sidebar: &'a Sidebar<'a>,
    automations: impl IntoIterator<Item = &'a AutomationInfo>,
    accounts: &Accounts,
    also: &[AccountChoice],
) -> Vec<AccountGroup<'a>> {
    let mut groups: Vec<AccountGroup<'a>> = accounts
        .known()
        .iter()
        .map(|known| AccountGroup::empty(AccountChoice::Account(known.id)))
        .collect();
    let mut place = |account: AccountChoice| -> usize {
        if let Some(at) = groups.iter().position(|group| group.account == account) {
            return at;
        }
        groups.push(AccountGroup::empty(account));
        groups.len() - 1
    };
    for &account in also {
        place(account);
    }
    let mut slots = Vec::new();
    for project in &sidebar.projects {
        slots.push((place(project.project.account), Item::Project(project)));
    }
    for task in &sidebar.standalone {
        slots.push((place(task.account), Item::Task(task)));
    }
    for automation in automations {
        slots.push((place(automation.account), Item::Automation(automation)));
    }
    for (at, item) in slots {
        let Some(group) = groups.get_mut(at) else {
            continue;
        };
        match item {
            Item::Project(project) => group.projects.push(project),
            Item::Task(task) => group.standalone.push(task),
            Item::Automation(automation) => group.automations.push(automation),
        }
    }
    // This Machine only last, whatever came first.
    groups.sort_by_key(|group| group.account == AccountChoice::ThisMachineOnly);
    groups
}

enum Item<'a> {
    Project(&'a ProjectGroup<'a>),
    Task(&'a TaskInfo),
    Automation(&'a AutomationInfo),
}

impl AccountGroup<'_> {
    const fn empty(account: AccountChoice) -> Self {
        Self {
            account,
            projects: Vec::new(),
            standalone: Vec::new(),
            automations: Vec::new(),
        }
    }
}

/// One top-level thing of an Account: what moving everything out of it
/// moves, one by one. A Project takes its Tasks and Automations along.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TopLevel {
    Project(concierge_core::ProjectId),
    Task(TaskId),
    Automation(concierge_core::AutomationId),
    Skill(String, AccountChoice),
}

/// The things that live in `account`, top level only: its Projects, its
/// Tasks and Automations outside a Project, and its Skills. Archived Tasks
/// count, since signing out removes them too.
pub(crate) fn top_level<'a>(
    account: AccountChoice,
    tasks: &'a TaskList,
    projects: impl IntoIterator<Item = &'a ProjectInfo>,
    automations: impl IntoIterator<Item = &'a AutomationInfo>,
    skills: impl IntoIterator<Item = &'a ConciergeSkill>,
) -> Vec<TopLevel> {
    let projects = projects
        .into_iter()
        .filter(|project| project.account == account)
        .map(|project| TopLevel::Project(project.id));
    let tasks = tasks
        .all()
        .filter(|task| task.project.is_none() && task.account == account)
        .map(|task| TopLevel::Task(task.id));
    let automations = automations
        .into_iter()
        .filter(|automation| automation.spec.project.is_none() && automation.account == account)
        .map(|automation| TopLevel::Automation(automation.id));
    let skills = skills
        .into_iter()
        .filter(|skill| skill.account == account)
        .map(|skill| TopLevel::Skill(skill.name.clone(), skill.account));
    projects
        .chain(tasks)
        .chain(automations)
        .chain(skills)
        .collect()
}

/// `things`, counted by kind.
pub(crate) fn count(things: &[TopLevel]) -> Leaving {
    things
        .iter()
        .fold(Leaving::default(), |leaving, thing| match thing {
            TopLevel::Project(_) => Leaving {
                projects: leaving.projects + 1,
                ..leaving
            },
            TopLevel::Task(_) => Leaving {
                tasks: leaving.tasks + 1,
                ..leaving
            },
            TopLevel::Automation(_) => Leaving {
                automations: leaving.automations + 1,
                ..leaving
            },
            TopLevel::Skill(..) => Leaving {
                skills: leaving.skills + 1,
                ..leaving
            },
        })
}
