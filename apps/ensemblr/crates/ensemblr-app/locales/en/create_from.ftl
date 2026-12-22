## Create from…'s words, and the Project header menu's that open it and its neighbours.

# A tab's name. Case: pull-requests. $forge is github, gitlab or other; GitLab calls them merge requests.
create_from-tab-pull-requests = { $forge ->
    [gitlab] Merge requests
   *[other] Pull requests
}
# A tab's name. Case: branches.
create_from-tab-branches = Branches
# A tab's name. Case: issues.
create_from-tab-issues = Issues
# What the search field says it searches, on `tab`. Case: pull-requests.
create_from-search-pull-requests = Search by title, number, or author
# What the search field says it searches, on `tab`. Case: branches.
create_from-search-branches = Search by name
# What the search field says it searches, on `tab`. Case: issues.
create_from-search-issues = Search by issue ID or title
# The list while the daemon is asked.
create_from-loading = Loading…
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests = { $forge ->
    [gitlab] No merge requests match your search.
   *[other] No pull requests match your search.
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests-2 = { $forge ->
    [gitlab] No open merge requests.
   *[other] No open pull requests.
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches = No branches match your search.
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches-2 = No branches.
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues = No matching issues are waiting to start for this repository.
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues-2 = No issues are waiting to start for this repository.
# The Pull requests tab of a Project with no GitHub or GitLab remote.
create_from-not-on-forge = This Project has no GitHub or GitLab remote, so it has no pull or merge requests here.
# The default choice in the Issues tab's Linear and Kaneo project filter.
create_from-all-projects = All Linear and Kaneo projects
create_from-issues-loading = Loading issues from { $machine }…
# The Issues list with nothing in it because the repository's Machine can't be reached. $machine is its name.
create_from-issues-offline = Can't reach { $machine }, so its issues can't be loaded. They'll load when it reconnects.
# The Issues list with nothing in it because $machine's issues couldn't be read.
create_from-issues-failed = Couldn't load issues from { $machine }.
# The button from an empty Issues list to the Issues view.
create_from-open-issues = Open Issues
# The destination Machine picker's tooltip; the picker shows the Machine's name.
create_from-machine-tip = Computer that makes the Workspace
# The destination Project button's tooltip.
create_from-workspace-destination = Workspace destination
# The button that cuts a new branch.
create_from-create = Create
# The button that takes a branch over, its pull request with it.
create_from-continue = Continue
# See [`CONTINUE`].
create_from-continue-tip = Work on this branch itself. Its pull or merge request stays with the Workspace.
# The button that opens the Workspace that has the branch.
create_from-open = Open
# The button that cuts a new branch from the row's tip.
create_from-new-branch = New branch
# See [`NEW_BRANCH`].
create_from-new-branch-tip = Start a new branch from this one's latest commit. It merges back into this branch.
# Why a fork's pull or merge request has no button.
create_from-from-a-fork = From a fork
# The chosen row's button while its Workspace is made.
create_from-creating = Creating…
# The chosen row's button after its Workspace couldn't be made.
create_from-try-again = Try again
# Why nothing was made: the Project makes one Workspace at a time.
create_from-one-at-a-time = Another Workspace is being made in this Project. Try again in a moment.
# A draft pull or merge request's tag: its author and that it is a draft. $author is the author's login.
create_from-author-draft = { $author } · Draft
# A branch only the remote has.
create_from-remote = Remote
# The Project header menu's items, in Title Case as every menu is.
create_from-new-workspace = New Workspace
# See [`NEW_WORKSPACE`].
create_from-create-from = Create Workspace from…
# See [`NEW_WORKSPACE`].
create_from-workspace-archive = Workspace Archive
# See [`NEW_WORKSPACE`].
create_from-repository-settings = Repository Settings
# See [`NEW_WORKSPACE`].
create_from-delete-repository = Delete Repository…
# The delete dialog's title.
create_from-delete-title = Delete { $project }?
# What deleting a Project with no live Workspace does.
create_from-delete-body = { $archived ->
        [0] Ensemblr forgets the repository. The folder { $path } and everything in it stay on disk.
        [one] Ensemblr forgets the repository and its archived Workspace. The folder { $path } and everything in it stay on disk.
       *[other] Ensemblr forgets the repository and its { $archived } archived Workspaces. The folder { $path } and everything in it stay on disk.
    }
# The delete dialog's title while live Workspaces block it: it says what holds instead of asking what it can't do.
create_from-delete-blocked-title = Can't delete { $project } yet
# Why a Project with live Workspaces can't be deleted yet.
create_from-delete-blocked = { $live ->
        [one] Archive its Workspace first. Ensemblr deletes a repository only when no Workspace is left in it.
       *[other] Archive its { $live } Workspaces first. Ensemblr deletes a repository only when no Workspace is left in it.
    }
# Why a Project with locked archived Workspaces can't be deleted yet.
create_from-delete-locked = { $locked ->
        [one] { $locked } archived Workspace in it is locked. Unlock it or delete it in History first.
       *[other] { $locked } archived Workspaces in it are locked. Unlock or delete them in History first.
    }
# The delete dialog's red button.
create_from-delete = Delete repository
# The delete dialog's button when nothing can be done yet.
create_from-close = Close
