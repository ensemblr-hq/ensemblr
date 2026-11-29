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
integrations-linear-refresh = Reload issues from Linear
# The search box's placeholder: what it searches.
integrations-linear-search = Search title or number
# While Linear's search answers and the loaded issues hold no match.
integrations-linear-searching = Searching Linear…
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
integrations-linear-disconnect-body = Its token and cached issues are removed from this machine.
# Confirm disconnect.
integrations-linear-confirm-disconnect = Confirm disconnect
# Reconnect.
integrations-linear-reconnect = Reconnect
# The open issue's Edit, beside its title.
integrations-linear-edit-issue = Edit issue
# The open issue's way to its page on Linear, beside Edit.
integrations-linear-open-in-linear = Open in Linear
# Loading.
integrations-linear-loading = Loading Linear issues…
# Empty.
integrations-linear-empty = No Linear issues match these filters.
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
integrations-linear-accounts-line = Organizations connected on this machine.
# Not connected.
integrations-linear-not-connected = No Linear account is connected.
# All organizations.
integrations-linear-all-organizations = All organizations
# Organization.
integrations-linear-organization = Organization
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
# The sign-in row's name.
integrations-linear-sign-in = Linear sign-in
# Stops a sign-in under way.
integrations-linear-cancel-sign-in = Cancel sign-in
# An organization's line: who is signed in, and its state.
integrations-linear-signed-in-as = Signed in as { $viewer } · { $state }
# An account row's line: who signed in, its state, and why Reconnect is off when it is.
integrations-linear-account-line-blocked = Signed in as { $viewer } · { $state }. { $why }
