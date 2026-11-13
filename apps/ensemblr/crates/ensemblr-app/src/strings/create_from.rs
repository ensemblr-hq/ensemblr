//! Create from…'s words, and the Project header menu's that open it and
//! its neighbours.

use crate::model::create_from::Tab;

/// A tab's name.
pub(crate) const fn tab(tab: Tab) -> &'static str {
    match tab {
        Tab::PullRequests => "Pull requests",
        Tab::Branches => "Branches",
        Tab::Issues => "Issues",
    }
}

/// What the search field says it searches, on `tab`.
pub(crate) const fn search(tab: Tab) -> &'static str {
    match tab {
        Tab::PullRequests => "Search by title, number, or author",
        Tab::Branches => "Search by name",
        Tab::Issues => "Search by issue number, title, or description",
    }
}

/// The list while the daemon is asked.
pub(crate) const LOADING: &str = "Loading…";

/// The list with nothing in it, on `tab`, with `typed` or not.
pub(crate) const fn nothing(tab: Tab, typed: bool) -> &'static str {
    match (tab, typed) {
        (Tab::PullRequests, true) => "No pull requests match your search.",
        (Tab::PullRequests, false) => "No open pull requests.",
        (Tab::Branches, true) => "No branches match your search.",
        (Tab::Branches, false) => "No branches.",
        (Tab::Issues, true) => "No issues match your search.",
        (Tab::Issues, false) => "No issues to start from.",
    }
}

/// The Pull requests tab of a Project with no GitHub remote.
pub(crate) const NOT_ON_GITHUB: &str =
    "This Project has no GitHub remote, so it has no pull requests here.";

/// The Issues tab of a Project with no GitHub remote, with no Linear issue
/// either: Linear's are the only ones it can take.
pub(crate) const NO_ISSUES_OFF_GITHUB: &str =
    "This Project has no GitHub remote, so only its Linear issues can show here.";

/// The button that cuts a new branch.
pub(crate) const CREATE: &str = "Create";

/// The button that takes a branch over, its pull request with it.
pub(crate) const CONTINUE: &str = "Continue";
/// See [`CONTINUE`].
pub(crate) const CONTINUE_TIP: &str =
    "Work on this branch itself. Its pull request stays with the Workspace.";

/// The button that opens the Workspace that has the branch.
pub(crate) const OPEN: &str = "Open";

/// The button that cuts a new branch from the row's tip.
pub(crate) const NEW_BRANCH: &str = "New branch";
/// See [`NEW_BRANCH`].
pub(crate) const NEW_BRANCH_TIP: &str =
    "Start a new branch from this one's latest commit. It merges back into this branch.";

/// Why a fork's pull request has no button.
pub(crate) const FROM_A_FORK: &str = "From a fork";
/// The chosen row's button while its Workspace is made.
pub(crate) const CREATING: &str = "Creating…";
/// The chosen row's button after its Workspace couldn't be made.
pub(crate) const TRY_AGAIN: &str = "Try again";
/// Why nothing was made: the Project makes one Workspace at a time.
pub(crate) const ONE_AT_A_TIME: &str =
    "Another Workspace is being made in this Project. Try again in a moment.";

/// A draft pull request's pill.
pub(crate) const DRAFT: &str = "Draft";

/// A branch only the remote has.
pub(crate) const REMOTE: &str = "Remote";

/// The Project header menu's items, in Title Case as every menu is.
pub(crate) const NEW_WORKSPACE: &str = "New Workspace";
/// See [`NEW_WORKSPACE`].
pub(crate) const CREATE_FROM: &str = "Create Workspace from…";
/// See [`NEW_WORKSPACE`].
pub(crate) const WORKSPACE_ARCHIVE: &str = "Workspace Archive";
/// See [`NEW_WORKSPACE`].
pub(crate) const REPOSITORY_SETTINGS: &str = "Repository Settings";
/// See [`NEW_WORKSPACE`].
pub(crate) const DELETE_REPOSITORY: &str = "Delete Repository…";

/// The delete dialog's title.
pub(crate) fn delete_title(project: &str) -> String {
    format!("Delete {project}?")
}

/// What deleting a Project with no live Workspace does.
pub(crate) fn delete_body(path: &str, archived: usize) -> String {
    let archived = match archived {
        0 => String::new(),
        1 => " and its archived Workspace".to_owned(),
        n => format!(" and its {n} archived Workspaces"),
    };
    format!(
        "Ensemblr forgets the repository{archived}. The folder {path} and everything in it stay on disk."
    )
}

/// The delete dialog's title while live Workspaces block it: it says
/// what holds instead of asking what it can't do.
pub(crate) fn delete_blocked_title(project: &str) -> String {
    format!("Can't delete {project} yet")
}

/// Why a Project with live Workspaces can't be deleted yet.
pub(crate) fn delete_blocked(live: usize) -> String {
    match live {
        1 => "Archive its Workspace first. Ensemblr deletes a repository only when no Workspace is left in it.".to_owned(),
        n => format!("Archive its {n} Workspaces first. Ensemblr deletes a repository only when no Workspace is left in it."),
    }
}

/// The delete dialog's red button.
pub(crate) const DELETE: &str = "Delete repository";

/// The delete dialog's button when nothing can be done yet.
pub(crate) const CLOSE: &str = "Close";
