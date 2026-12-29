## Linear's view, account and failure words.

# What `failure` says. Case: linear-client-id-missing.
integrations-linear-failure-linear-client-id-missing = This build has no Linear app configured.
# What `failure` says. Case: linear-not-connected.
integrations-linear-failure-linear-not-connected = Connect Linear to see its issues.
# What `failure` says. Case: linear-reconnect-required.
integrations-linear-failure-linear-reconnect-required = Sign in to this Linear account again.
# What `failure` says. Case: linear-ambiguous-account.
integrations-linear-failure-linear-ambiguous-account = More than one organization has that issue. Choose an organization.
# What `failure` says.
integrations-linear-failure-linear-not-found = Linear has no issue { $issue }.
# What `failure` says. Case: linear-rate-limited.
integrations-linear-failure-linear-rate-limited = Linear is limiting requests. Try again shortly.
# What `failure` says. Case: linear-permission-denied.
integrations-linear-failure-linear-permission-denied = Linear did not allow that change.
# What `failure` says. Case: linear-unreachable.
integrations-linear-failure-linear-unreachable = Linear could not be reached.
# What `failure` says. Case: linear-sign-in-timed-out.
integrations-linear-failure-linear-sign-in-timed-out = Linear sign-in timed out.
# What `failure` says. Case: linear-sign-in-denied.
integrations-linear-failure-linear-sign-in-denied = Linear sign-in was denied.
# What `failure` says. Case: linear-sign-in-canceled.
integrations-linear-failure-linear-sign-in-canceled = Linear sign-in was canceled.
# What `failure` says. Case: linear-sign-in-ports-busy.
integrations-linear-failure-linear-sign-in-ports-busy = No local callback port is free for Linear sign-in.
# What `failure` says. Case: linear-asset-host-refused.
integrations-linear-failure-linear-asset-host-refused = That image did not come from Linear's upload host.
# Why an organization's issues didn't load, as the clause after its name. Case: reconnect-required.
integrations-linear-why-reconnect-required = sign in again in Settings
# Why an organization's issues didn't load, as the clause after its name. Case: rate-limited.
integrations-linear-why-rate-limited = Linear is limiting requests
# Why an organization's issues didn't load, as the clause after its name. Case: permission-denied.
integrations-linear-why-permission-denied = Linear refused access
# Why an organization's issues didn't load, as the clause after its name. Case: unreachable.
integrations-linear-why-unreachable = Linear couldn't be reached
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
integrations-linear-narrowed-account = { $organization } ({ $why })
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
integrations-linear-narrowed = Couldn't load new issues from { $who }. Showing the issues loaded before.
# Loads the list again after some organizations failed.
integrations-linear-retry = Retry
# What `notice` says. Case: linear-narrowed.
integrations-linear-notice-linear-narrowed = Couldn't load new issues from every organization. Showing the issues loaded before.
# What `notice` says. Case: linear-revoke-failed.
integrations-linear-notice-linear-revoke-failed = The account was removed here, but Linear did not confirm revocation.
# What `notice` says. Case: linear-close-out-skipped.
integrations-linear-notice-linear-close-out-skipped = The linked issue was not moved because its organization is not connected here.
# Issues.
integrations-linear-issues = Issues
# Reset filters.
integrations-linear-reset-filters = Reset filters
# Refresh's tooltip: what it reloads.
integrations-linear-refresh = Reload issues
# The search box's placeholder: what it searches.
integrations-linear-search = Search title or number
# While Linear's search answers and the loaded issues hold no match.
integrations-linear-searching = Searching issues…
# The empty search's way out.
integrations-linear-clear-search = Clear search
# The list's words when `query` matches no issue.
integrations-linear-no-match = No issues match “{ $query }”.
# Connect.
integrations-linear-connect = Connect Linear
# Disconnect.
integrations-linear-disconnect = Disconnect
# The question before a Linear organization is disconnected.
integrations-linear-disconnect-title = Disconnect this Linear organization?
# What disconnecting removes.
integrations-linear-disconnect-body = Its token and cached issues are removed from this computer.
# Reconnect.
integrations-linear-reconnect = Reconnect
# The open issue's Edit, beside its title.
integrations-linear-edit-issue = Edit issue
# The open issue's way to its page on Linear, beside Edit.
integrations-linear-open-in-linear = Open in Linear
# Loading.
integrations-linear-loading = Loading issues…
# Empty.
integrations-linear-empty = No issues match these filters.
# Above the open issue when it replaces the list in a narrow window.
integrations-linear-back = Back to issues
# Pick.
integrations-linear-pick = Choose an issue to read its details.
# Comments.
integrations-linear-comments = Comments
# Description.
integrations-linear-description = Description
# Priority.
integrations-linear-priority = Priority
# Accounts.
integrations-linear-accounts = Linear
# Accounts line.
integrations-linear-accounts-line = Connected organizations. Choose which of their issues belong to a repository in { settings-rows-repository } › { settings-pane-issues }.
# The connect row's name while no account is listed.
integrations-linear-not-connected = No Linear account is connected
# All organizations.
integrations-linear-all-organizations = All organizations
# Organization.
# All teams.
integrations-linear-all-teams = All teams
# Team.
integrations-linear-team = Team
# Any assignee.
integrations-linear-any-assignee = Any assignee
# Assigned to me.
integrations-linear-assigned-to-me = Assigned to me
# Unassigned.
integrations-linear-unassigned = Unassigned
# State.
integrations-linear-state = State
# The state filter with none chosen.
integrations-linear-all-states = All states
# A workflow type's name, where Linear's own state name isn't known. Case: triage.
integrations-linear-state-triage = Triage
# A workflow type's name, where Linear's own state name isn't known. Case: backlog.
integrations-linear-state-backlog = Backlog
# A workflow type's name, where Linear's own state name isn't known. Case: unstarted.
integrations-linear-state-unstarted = Unstarted
# A workflow type's name, where Linear's own state name isn't known. Case: started.
integrations-linear-state-started = Started
# A workflow type's name, where Linear's own state name isn't known. Case: completed.
integrations-linear-state-completed = Completed
# A workflow type's name, where Linear's own state name isn't known. Case: canceled.
integrations-linear-state-canceled = Canceled
# A workflow type's name, where Linear's own state name isn't known. Case: open.
integrations-linear-state-open = Open
# Assignee.
integrations-linear-assignee = Assignee
# No states.
integrations-linear-no-states = No states known
# Title.
integrations-linear-title = Title
# Writes the title and the description, then leaves editing.
integrations-linear-save = Save
# Leaves editing, dropping what wasn't saved.
integrations-linear-cancel = Cancel
# The issue window's label. Case: window.
integrations-linear-scope-window = Recent
# The issue window's label. Case: started.
integrations-linear-scope-started = Started
# The issue window's label. Case: unstarted.
integrations-linear-scope-unstarted = Unstarted
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-urgent = Urgent
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-high = High
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-medium = Medium
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-low = Low
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-no-priority = No priority
# An issue with no description.
integrations-linear-no-description = No description.
# No comments.
integrations-linear-no-comments = No comments yet.
# An issue in no Linear project.
integrations-linear-no-project = No Linear project
# Why Connect Linear is off with no OAuth app.
integrations-linear-no-client-id = This build has no Linear app to sign in with. Add your Linear OAuth app's client ID as app.linear.clientId in config.json.
# The Connect button while the sign-in starts.
integrations-linear-starting = Starting…
# Why Connect Linear is off with no secret store.
integrations-linear-store-first = Choose a secret store above first.
# An organization whose token lapsed.
integrations-linear-reconnect-required = Reconnect required
# An account that signs in fine.
integrations-linear-connected = Connected
# Stops a sign-in under way.
integrations-linear-cancel-sign-in = Cancel sign-in
# An organization's line: who is signed in, and its state.
integrations-linear-signed-in-as = Signed in as { $viewer } · { $state }
# An account row's line: who signed in, its state, and why Reconnect is off when it is.
integrations-linear-account-line-blocked = Signed in as { $viewer } · { $state }. { $why }
# The Settings row's title: Linear's Work on issue → Custom script opening an issue here.
integrations-linear-script-title = Work on issue from Linear
# The row's words while Linear's coding tools file is read.
integrations-linear-script-checking = Reading Linear's coding tools file…
# The row's words when Linear's file has no Work on issue command.
integrations-linear-script-missing = Set up Linear's Work on issue → Custom script to open an issue here, in a new Workspace with the issue in a draft.
# The row's words when Linear's file runs this install.
integrations-linear-script-ensemblr = Script installed.
# The row's words when Linear's file runs an Ensemblr at another path.
integrations-linear-script-other-ensemblr = Linear's Custom script runs an Ensemblr at { $path }. Update it to run this one.
# The row's words when Linear's file runs another program's command.
integrations-linear-script-other = Linear's Custom script runs { $path }. Replace it to open issues here.
# The row's words when Linear's file can't be read as JSON.
integrations-linear-script-unreadable = Linear's coding tools file at { $path } can't be read as JSON, so Ensemblr leaves it as it is. Fix or remove it, then open Settings again.
# The note that Custom script is also a switch in Linear's settings.
integrations-linear-script-turn-on = Enable Custom script in Linear’s settings.
# The link to Linear's coding tools settings.
integrations-linear-script-open-linear = Open Linear's settings
# The row's button when Linear's file has no entry.
integrations-linear-script-set-up = Set up
# The row's button when the entry runs an Ensemblr at another path.
integrations-linear-script-update = Update
# The row's button when the entry runs another command, and the confirmation's button.
integrations-linear-script-replace = Replace
# The row's button while the file is written.
integrations-linear-script-working = Writing…
# The question before another command is replaced.
integrations-linear-script-replace-title = Replace Linear's custom script?
# What replacing copies first and what it keeps.
integrations-linear-script-replace-body = Linear's Custom script runs { $path }. Ensemblr copies Linear's file to coding-tools.json.bak first, then replaces only the Work on issue command; everything else in the file stays.
# A toast: no connected organization has the issue Linear passed.
integrations-linear-script-refused-not-found = No connected Linear organization has { $identifier }.
# A toast: the issue is in more than one connected organization.
integrations-linear-script-refused-ambiguous = More than one connected Linear organization has { $identifier }. Choose the issue’s organization in the Issues view, then choose { integrations-linear-new-workspace }.
# A toast: no Project fits the issue.
integrations-linear-script-refused-no-project = No Project fits { $identifier }. In Linear, choose a folder in a Project that takes the issue, or add its team or project in Settings › { settings-rows-repository } › { settings-pane-issues }.
# A toast: several Projects fit the issue, named.
integrations-linear-script-refused-several-projects = { $identifier } fits several Projects: { $projects }. Choose a folder in one of them in Linear.
# A toast: several Projects fit the issue.
integrations-linear-script-refused-several-projects-unnamed = { $identifier } fits several Projects. Choose a folder in one of them in Linear.
# A toast: Linear's coding tools file can't be read and was left alone.
integrations-linear-script-refused-unreadable = Ensemblr can't read Linear's coding tools file at { $path } and left it as it is.
# A toast: another program's command is in Linear's file and was left alone.
integrations-linear-script-refused-other-command = Linear's Custom script runs { $path }, so Ensemblr left it as it is. Replace it from Settings › Integrations › Linear.

integrations-linear-open-integrations = Open integrations
integrations-linear-new-workspace = New Workspace
# The Issues view's button when a live Workspace already holds the issue.
integrations-linear-open-workspace = Open Workspace
integrations-linear-apply-immediately = Changes apply immediately
integrations-linear-open-in-view = Open in Issues view
integrations-linear-open-in-browser = Open in browser
integrations-linear-another-organization = Another organization
integrations-linear-waiting-for-organization = Choose { $organization } in your browser to reconnect.
integrations-issues-view-refused-project = Select a Workspace in a Project that takes { $identifier }, then try again here. You choose which issues a Project takes in Settings › { settings-rows-repository } › { settings-pane-issues }.
integrations-issues-view-refused-several-projects = { $identifier } fits several Projects: { $projects }. Select a Workspace in one of them, then try again here.

# A Linear account's state while another Machine may hold a newer sign-in.
integrations-linear-waiting = Waiting for the Fleet

# Why that account waits, under its row.
integrations-linear-waiting-line = Linear refused this sign-in, and a Machine in your Fleet that may have a newer one hasn't answered.

# Button on a waiting account: starts the normal sign-in.
integrations-linear-connect-again = Connect again

# Why an organization's issues didn't load, after its name.
integrations-linear-why-waiting = it is waiting for the Fleet

# What disconnecting removes, inside a Fleet.
integrations-linear-disconnect-body-fleet = Its token and cached issues are removed from every Machine in your Fleet.
# A GitHub or GitLab issue that is closed, as a state.
integrations-linear-state-closed = Closed
# The Issues view's second filter with no repository picked.
integrations-issues-all-repositories = All repositories
# The Issues view's second filter with neither a team nor a repository picked.
integrations-issues-all-containers = All teams and repositories
# Under the Issues list: a repository has more open issues than are listed.
integrations-issues-capped-one = { $repository } shows its 100 most recently updated open issues. Search finds the rest.
# Under the Issues list: several repositories have more open issues than are listed.
integrations-issues-capped-many = { $count ->
    [one] { $count } repository shows only its 100 most recently updated open issues. Search finds the rest.
   *[other] { $count } repositories show only their 100 most recently updated open issues. Search finds the rest.
}
# Under an issue the signed-in user may not change.
integrations-issues-read-only = You can’t change this issue.
# The card of a picture that can't be fetched, when the picture has no name.
integrations-issues-picture = Picture
# What couldn't be read, inside "{ $what } couldn't be read": several repositories.
integrations-issues-repositories = { $count ->
    [one] { $count } repository
   *[other] { $count } repositories
}
# While an edit of an issue is on its way.
integrations-issues-saving = Saving…
# Over an issue whose Machine dropped, or whose last edit was lost or refused.
integrations-issues-stale = The connection dropped, so this issue can’t be changed until it’s read again. What you typed is kept.
# Over or instead of an issue whose address another issue answers at now.
integrations-issues-replaced = Another issue has this one’s address now, so it can’t be opened or changed here.
# Over a GitHub or GitLab issue after its forge sign-in changed.
integrations-issues-switched = You’ve switched accounts since you opened this issue. Switch back to change it, or open it again.
# The same while the issue is being edited. Cancel is the editor’s button.
integrations-issues-switched-editing = You’ve switched accounts since you opened this issue. Switch back to save your draft, or press Cancel to start over.
# Under the Issues list: a repository’s search found more than it sent.
integrations-issues-search-capped-one = { $repository } has more matches than are shown. Add words to narrow the search.
# Under the Issues list: several repositories’ searches found more than they sent.
integrations-issues-search-capped-many = { $count ->
    [one] { $count } repository has more matches than are shown. Add words to narrow the search.
   *[other] { $count } repositories have more matches than are shown. Add words to narrow the search.
}
# Over the editor's Save after a save that wrote nothing.
integrations-issues-conflict-title = Someone else changed the title. Your draft is kept, and saving again replaces theirs.
# Over the editor's Save after a save that wrote nothing.
integrations-issues-conflict-description = Someone else changed the description. Your draft is kept, and saving again replaces theirs.
# Over the editor's Save after a save that wrote nothing.
integrations-issues-conflict-both = Someone else changed the title and the description. Your draft is kept, and saving again replaces theirs.
# Heading over the title as the forge has it now. $forge is github or gitlab.
integrations-issues-current-title = { $forge ->
    [gitlab] Title on GitLab now
   *[other] Title on GitHub now
}
# Heading over the description as the forge has it now. $forge is github or gitlab.
integrations-issues-current-description = { $forge ->
    [gitlab] Description on GitLab now
   *[other] Description on GitHub now
}
# The forge left a change out. $field is title, description, state or assignee.
integrations-issues-dropped = { $field ->
    [title] The new title wasn’t accepted.
    [description] The new description wasn’t accepted.
    [state] The change of state wasn’t accepted.
   *[assignee] The change of assignees wasn’t accepted.
}
# Why a GitHub or GitLab issue request was refused.
integrations-issues-failure-unknown-repository = That issue isn’t in a repository of any project here.
# Why a GitHub or GitLab issue request was refused.
integrations-issues-failure-not-found = The issue isn’t there any more.
# Why a GitHub or GitLab issue request was refused.
integrations-issues-failure-not-an-issue = That isn’t an issue.
# Why a GitHub or GitLab issue request was refused.
integrations-issues-failure-denied = You aren’t allowed to change that issue.
integrations-issues-failure-sign-in-changed = You’ve switched accounts since you opened that issue.
# gh or glab is missing. $forge is github or gitlab.
integrations-issues-failure-unread-missing = { $forge ->
    [gitlab] glab isn’t installed.
   *[other] gh isn’t installed.
}
# gh or glab is signed out. $forge is github or gitlab.
integrations-issues-failure-unread-signed-out = { $forge ->
    [gitlab] glab isn’t signed in.
   *[other] gh isn’t signed in.
}
# The forge limits requests. $forge is github or gitlab.
integrations-issues-failure-unread-limited = { $forge ->
    [gitlab] GitLab is limiting requests. Try again later.
   *[other] GitHub is limiting requests. Try again later.
}
# gh or glab failed. $forge is github or gitlab.
integrations-issues-failure-unread-failed = { $forge ->
    [gitlab] glab failed. Its log says why.
   *[other] gh failed. Its log says why.
}
