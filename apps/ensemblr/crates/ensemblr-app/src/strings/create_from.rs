//! Create from…'s words, and the Project header menu's that open it and
//! its neighbours.

use ensemblr_core::forge::Forge;

use crate::model::create_from::Tab;
use crate::strings::forge::forge_arg;
use crate::strings::{msg, tr, tr_with};
use ensemblr_lang::Msg;

/// A tab's name: Pull requests on GitHub, Merge requests on GitLab.
pub(crate) fn tab(tab: Tab, forge: Option<Forge>) -> String {
    match tab {
        Tab::PullRequests => tr_with("create_from-tab-pull-requests", &[forge_arg(forge)]),
        Tab::Branches => tr("create_from-tab-branches").to_owned(),
        Tab::Issues => tr("create_from-tab-issues").to_owned(),
    }
}

/// What the search field says it searches, on `tab`.
pub(crate) fn search(tab: Tab) -> &'static str {
    match tab {
        Tab::PullRequests => tr("create_from-search-pull-requests"),
        Tab::Branches => tr("create_from-search-branches"),
        Tab::Issues => tr("create_from-search-issues"),
    }
}

/// The list while the daemon is asked.
pub(crate) const LOADING: Msg = msg("create_from-loading");

/// The list with nothing in it, on `tab`, with `typed` or not; the
/// pull-request tab names the Project's `forge`.
pub(crate) fn nothing(tab: Tab, typed: bool, forge: Option<Forge>) -> String {
    match (tab, typed) {
        (Tab::PullRequests, true) => {
            tr_with("create_from-nothing-pull-requests", &[forge_arg(forge)])
        }
        (Tab::PullRequests, false) => {
            tr_with("create_from-nothing-pull-requests-2", &[forge_arg(forge)])
        }
        (Tab::Branches, true) => tr("create_from-nothing-branches").to_owned(),
        (Tab::Branches, false) => tr("create_from-nothing-branches-2").to_owned(),
        (Tab::Issues, true) => tr("create_from-nothing-issues").to_owned(),
        (Tab::Issues, false) => tr("create_from-nothing-issues-2").to_owned(),
    }
}

/// The Pull requests tab of a Project with no GitHub or GitLab remote.
pub(crate) const NOT_ON_FORGE: Msg = msg("create_from-not-on-forge");

/// The default choice in the Issues tab's project filter.
pub(crate) const ALL_PROJECTS: Msg = msg("create_from-all-projects");

/// Why an Issues list is still empty, naming the Machine `machine` it is
/// read from.
pub(crate) fn issues_loading(machine: &str) -> String {
    tr_with("create_from-issues-loading", &[("machine", machine.into())])
}
/// The Issues list with nothing in it because `machine`, which holds the
/// repository, can't be reached.
pub(crate) fn issues_offline(machine: &str) -> String {
    tr_with("create_from-issues-offline", &[("machine", machine.into())])
}

/// The Issues list with nothing in it because `machine`'s issues couldn't be
/// read.
pub(crate) fn issues_failed(machine: &str) -> String {
    tr_with("create_from-issues-failed", &[("machine", machine.into())])
}

/// The button from an empty Issues list to the Issues view.
pub(crate) const OPEN_ISSUES: Msg = msg("create_from-open-issues");

/// The tip on the repository picker.
pub(crate) const REPOSITORY_TIP: Msg = msg("create_from-repository-tip");

/// The button that cuts a new branch.
pub(crate) const CREATE: Msg = msg("create_from-create");

/// The button that takes a branch over, its pull request with it.
pub(crate) const CONTINUE: Msg = msg("create_from-continue");
/// See [`CONTINUE`].
pub(crate) const CONTINUE_TIP: Msg = msg("create_from-continue-tip");

/// The button that opens the Workspace that has the branch.
pub(crate) const OPEN: Msg = msg("create_from-open");

/// The button that cuts a new branch from the row's tip.
pub(crate) const NEW_BRANCH: Msg = msg("create_from-new-branch");
/// See [`NEW_BRANCH`].
pub(crate) const NEW_BRANCH_TIP: Msg = msg("create_from-new-branch-tip");

/// The Create button of another repository's pull request.
pub(crate) const FORK_TIP: Msg = msg("create_from-fork-tip");
/// The button that agrees to run another repository's code.
pub(crate) const FORK_ASK_OK: Msg = msg("create_from-fork-ask-ok");
/// The chosen row's button while its Workspace is made.
pub(crate) const CREATING: Msg = msg("create_from-creating");
/// The chosen row's button after its Workspace couldn't be made.
pub(crate) const TRY_AGAIN: Msg = msg("create_from-try-again");
/// Why nothing was made: the Project makes one Workspace at a time.
pub(crate) const ONE_AT_A_TIME: Msg = msg("create_from-one-at-a-time");

/// A draft pull request's tag: its `author` and that it is a draft.
pub(crate) fn author_draft(author: &str) -> String {
    tr_with("create_from-author-draft", &[("author", author.into())])
}

/// The tag of another repository's pull request: its `author` and the
/// `repository` its head is in, `None` when that can't be named.
pub(crate) fn author_from(author: &str, repository: Option<&str>) -> String {
    let repository = repository.unwrap_or_else(|| tr("create_from-from-a-fork"));
    tr_with(
        "create_from-author-from",
        &[("author", author.into()), ("repository", repository.into())],
    )
}

/// The question before running code from `repository`, `None` when it can't
/// be named.
pub(crate) fn fork_ask_title(repository: Option<&str>) -> String {
    match repository {
        Some(repository) => tr_with(
            "create_from-fork-ask-title",
            &[("repository", repository.into())],
        ),
        None => tr("create_from-fork-ask-title-gone").to_owned(),
    }
}

/// What running the code of `request`, such as `#12`, by `author` at `commit`
/// means.
pub(crate) fn fork_ask_body(request: &str, author: &str, commit: &str) -> String {
    tr_with(
        "create_from-fork-ask-body",
        &[
            ("request", request.into()),
            ("author", author.into()),
            ("commit", commit.into()),
        ],
    )
}

/// A branch only the remote has.
pub(crate) const REMOTE: Msg = msg("create_from-remote");

/// The Project header menu's items, in Title Case as every menu is.
pub(crate) const NEW_WORKSPACE: Msg = msg("create_from-new-workspace");
/// See [`NEW_WORKSPACE`].
pub(crate) const CREATE_FROM: Msg = msg("create_from-create-from");
/// See [`NEW_WORKSPACE`].
pub(crate) const WORKSPACE_ARCHIVE: Msg = msg("create_from-workspace-archive");
/// See [`NEW_WORKSPACE`].
pub(crate) const REPOSITORY_SETTINGS: Msg = msg("create_from-repository-settings");
/// See [`NEW_WORKSPACE`].
pub(crate) const DELETE_REPOSITORY: Msg = msg("create_from-delete-repository");

/// The delete dialog's title.
pub(crate) fn delete_title(project: &str) -> String {
    tr_with("create_from-delete-title", &[("project", project.into())])
}

/// What deleting a Project with no live Workspace does.
pub(crate) fn delete_body(path: &str, archived: usize) -> String {
    let args = [("path", path.into()), ("archived", archived.into())];
    tr_with("create_from-delete-body", &args)
}

/// The delete dialog's title while live Workspaces block it: it says
/// what holds instead of asking what it can't do.
pub(crate) fn delete_blocked_title(project: &str) -> String {
    tr_with(
        "create_from-delete-blocked-title",
        &[("project", project.into())],
    )
}

/// Why a Project with live Workspaces can't be deleted yet.
pub(crate) fn delete_blocked(live: usize) -> String {
    tr_with("create_from-delete-blocked", &[("live", live.into())])
}

/// Why a Project with locked archived Workspaces can't be deleted yet.
pub(crate) fn delete_locked(locked: usize) -> String {
    tr_with("create_from-delete-locked", &[("locked", locked.into())])
}

/// What deleting a Project with several clones does.
pub(crate) fn delete_body_machines(machines: &[String], archived: usize) -> String {
    let args = [
        ("machines", machines.join(", ").into()),
        ("archived", archived.into()),
    ];
    tr_with("create_from-delete-body-machines", &args)
}

/// What stays on the computers that can't be reached now.
pub(crate) fn delete_unreachable(machines: &[String]) -> String {
    let args = [
        ("machines", machines.join(", ").into()),
        ("count", machines.len().into()),
    ];
    tr_with("create_from-delete-unreachable", &args)
}

/// That removing the repository on `machine` failed, and why (`reason`).
pub(crate) fn delete_failed(machine: &str, reason: &str) -> String {
    let args = [("machine", machine.into()), ("reason", reason.into())];
    tr_with("create_from-delete-failed", &args)
}

/// Why a Project with live Workspaces on `machines` can't be deleted yet.
pub(crate) fn delete_blocked_machines(live: usize, machines: &[String]) -> String {
    let args = [
        ("live", live.into()),
        ("machines", machines.join(", ").into()),
    ];
    tr_with("create_from-delete-blocked-machines", &args)
}

/// Why a Project with locked Workspaces on `machines` can't be deleted yet.
pub(crate) fn delete_locked_machines(locked: usize, machines: &[String]) -> String {
    let args = [
        ("locked", locked.into()),
        ("machines", machines.join(", ").into()),
    ];
    tr_with("create_from-delete-locked-machines", &args)
}

/// The delete dialog's red button.
pub(crate) const DELETE: Msg = msg("create_from-delete");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pull_request_tab_follows_the_projects_forge() {
        assert_eq!(tab(Tab::PullRequests, Some(Forge::Github)), "Pull requests");
        assert_eq!(
            tab(Tab::PullRequests, Some(Forge::Gitlab)),
            "Merge requests"
        );
        assert_eq!(tab(Tab::PullRequests, None), "Pull requests");
        assert_eq!(tab(Tab::Branches, Some(Forge::Gitlab)), "Branches");
    }
}
