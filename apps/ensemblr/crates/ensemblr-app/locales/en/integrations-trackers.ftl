## Builder C's words (ADR 0115): the Backlog's and the Workspaces from issues' codes, the Board's issue cards and toolbar, and the new Workspace dialog's Issues tab.

# What `failure` says. Case: no-linked-issue.
integrations-trackers-failure-no-linked-issue = This Workspace wasn't created from an issue.
# What `failure` says. Case: issue-not-taken.
integrations-trackers-failure-issue-not-taken = This issue doesn't belong to that repository. Pick another repository, or add the issue's team or project in Settings › { settings-rows-repository } › { settings-pane-issues }.
integrations-trackers-failure-issue-links-unreadable = What was chosen for this repository in Settings › { settings-rows-repository } › { settings-pane-issues } can't be read. It takes no issues and can't be changed on this Machine.
# A change under Repository → Issues was refused, because it would have copied a list the settings file has a mistake in. $key is where, such as linear.projects.
integrations-trackers-failure-issue-links-file-unread = Nothing was changed: Ensemblr can't read { $key } in .ensemblr/settings.toml. Correct it there, then try again.
# The same for a settings file that doesn't parse at all.
integrations-trackers-failure-issue-links-file-unparseable = Nothing was changed: Ensemblr can't read .ensemblr/settings.toml. Correct the file, then try again.
# What `notice` says.
integrations-trackers-notice-team-key-ambiguous = The team key { $key } is used in { $organizations }. Pick the team you mean in Settings › { settings-rows-repository } › { settings-pane-issues }.
# The toast after a dismissal.
integrations-trackers-dismissed = Issue hidden from this computer's Backlog.
# The source facet's choices. Case: all.
integrations-trackers-source-all = All issues
# The source facet's choices. Case: linear.
integrations-trackers-source-linear = Linear
# The source facet's choices. Case: github.
integrations-trackers-source-github = GitHub
# The source facet's choices. Case: gitlab.
integrations-trackers-source-gitlab = GitLab
# The sort's choices. Case: priority.
integrations-trackers-sort-priority = Priority
# The sort's choices. Case: updated.
integrations-trackers-sort-updated = Last updated
# The Assignee filter with nobody chosen.
integrations-trackers-anyone = Anyone
# The Assignee filter's signed-in user.
integrations-trackers-me = Me
# The Assignee filter's nobody.
integrations-trackers-unassigned = Unassigned
# The Assignee menu's heading over the people.
integrations-trackers-assignee = Assignee
# The issue view menu's heading over its sources.
integrations-trackers-source = Source
# The issue view menu's heading over its sorts.
integrations-trackers-sort-by = Sort by
# Refresh, the toolbar's.
integrations-trackers-refresh = Refresh issues
# The toolbar's Refresh tooltip with when the issues were last refreshed. $stamp says it.
integrations-trackers-refresh-stamped = Refresh issues · { $stamp }
# The stamp before the sources answered once.
integrations-trackers-never-updated = Not updated yet
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-stale = Last fetched { $ago }
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-fresh = Updated { $ago }
# One banner: the sources folded, and why they couldn't be read.
integrations-trackers-banner-sources = { $count } sources
# One banner: the sources folded, and why they couldn't be read. Case: forge-missing. $forge is github or gitlab; gh and glab are the forges' command-line tools and stay as written.
integrations-trackers-banner-forge-missing = { $forge ->
    [gitlab] { $what } couldn't be read: glab isn't installed. Showing the last issues fetched.
   *[other] { $what } couldn't be read: gh isn't installed. Showing the last issues fetched.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-not-authenticated. $forge is github or gitlab.
integrations-trackers-banner-forge-not-authenticated = { $forge ->
    [gitlab] { $what } couldn't be read: glab isn't signed in. Showing the last issues fetched.
   *[other] { $what } couldn't be read: gh isn't signed in. Showing the last issues fetched.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-rate-limited. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-banner-forge-rate-limited = { $forge ->
    [gitlab] { $what } couldn't be read: GitLab is limiting requests. Try again later. Showing the last issues fetched.
   *[other] { $what } couldn't be read: GitHub is limiting requests. Try again later. Showing the last issues fetched.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-failed. $forge is github or gitlab.
integrations-trackers-banner-forge-failed = { $forge ->
    [gitlab] { $what } couldn't be read: glab failed. Its log says why. Showing the last issues fetched.
   *[other] { $what } couldn't be read: gh failed. Its log says why. Showing the last issues fetched.
}
# One banner: the sources folded, and why they couldn't be read. Case: linear.
integrations-trackers-banner-linear = { $what } couldn't be read: Linear didn't answer. Showing the last issues fetched.
# A priority's name, Linear's scale.
integrations-trackers-priority-urgent = Urgent
# A priority's name, Linear's scale.
integrations-trackers-priority-high = High
# A priority's name, Linear's scale.
integrations-trackers-priority-medium = Medium
# A priority's name, Linear's scale.
integrations-trackers-priority-low = Low
# A priority's name, Linear's scale.
integrations-trackers-priority-no-priority = No priority
# The empty Backlog when no tracker is connected.
integrations-trackers-no-trackers = No issues yet. Connect a Linear or Kaneo account in Settings, or add a GitHub or GitLab repository.
# Where a card's issue comes from: its tracker, then its Linear project, else its team's key, or its GitHub or GitLab repository's name, short enough to stay whole on a narrow card.
integrations-trackers-origin = { $tracker } · { $place }
# The card menu's.
integrations-trackers-open-in-linear = Open in Linear
# The card menu's. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-open-in-forge = { $forge ->
    [gitlab] Open in GitLab
   *[other] Open in GitHub
}
# The card menu's.
integrations-trackers-create-workspace = Create Workspace from Issue…
# The card menu's.
integrations-trackers-dismiss = Dismiss from Backlog
# How to start work on a Board issue.
integrations-trackers-issue-card-tip = Double-click or drag to { board-column-in-progress } to create a Workspace.
# A card waiting for its Workspace.
integrations-trackers-creating = Creating Workspace…
# The repository choice's title.
integrations-trackers-choose-repository = Which repository is this for?
# The Issues dialog's title.
integrations-trackers-picker-title = New Workspace from issue
# Its repository picker's label.
# Its button.
integrations-trackers-picker-create = Create Workspace
# Its cancel button.
integrations-trackers-picker-cancel = Cancel
# Its list with nothing in it.
integrations-trackers-picker-empty = No issues are waiting to start for this repository.
# Its list when the search matches nothing.
integrations-trackers-picker-no-match = No matching issues are waiting to start for this repository.
# Its list with no Project yet.
integrations-trackers-picker-no-project = Open a Project first.
# Why no Workspace was made on another Machine. $machine is its name.
integrations-trackers-issue-not-signed-in = { $machine } isn't signed in to this issue's account, so no Workspace was made there. Sign in there and try again.
# How many issues the picker lists.
integrations-trackers-picker-count = { $count ->
        [one] { $count } issue
       *[other] { $count } issues
    }

# The chip of a linked issue from a tracker the app has no name for; keep it short.
integrations-trackers-linked-issue-label = Issue
# Same as English.
integrations-trackers-source-kaneo = Kaneo
integrations-trackers-open-in-kaneo = Open in Kaneo
integrations-trackers-kaneo-column = Column
integrations-trackers-kaneo-labels = Labels

integrations-trackers-kaneo-due = Due date
integrations-trackers-kaneo-no-due = No due date
