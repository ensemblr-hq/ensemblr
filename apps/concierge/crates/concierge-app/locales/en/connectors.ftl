## Connectors: Settings' section, the Task's popover, a Project's and an Automation's list, and the Ensemblr Bridge.

# Settings' Connectors section, the line under its title.
connectors-intro = Connectors give Tasks their tools. An allowed Connector works at every Access level.

# Settings, under the defaults' title: what the three settings do.
connectors-defaults-line = What every Task gets, unless its Project, its Automation or the Task itself chooses otherwise.

# Settings, before any Claude Code session has reported its servers.
connectors-empty = Your Connectors show here once a Task has started and its agent has listed them.

# Settings, on a computer without Claude Code.
connectors-no-claude-code = Claude Code's own Connectors and its claude.ai ones are off here: Claude Code isn't installed on this computer. Install it to use them.

# Under a Program on this computer that isn't Off.
connectors-program-warning = Runs on this computer with your permissions. Tasks at any Access level can use it to reach your files.

# Under a Connector that needs signing in. The command stays as it is.
connectors-sign-in = Sign in to it with `/mcp` in Claude Code.

# Under a Codex app that needs signing in. The command stays as it is.
connectors-codex-sign-in = Sign in to Codex with `codex login`.

# Shown when Concierge's background service is older than the app.
connectors-unsupported = Concierge's background service is older than this app. Restart it to see your Connectors here.

# The row for every Connector a scope doesn't name.
connectors-others = Other Connectors

# The Task's Connectors popover, under the list. $agent is Claude Code or Codex.
connectors-task-note = Opening Connectors up waits for the turn to end; any other change stops { $agent } in this Task at once. Your next message starts it again.

# The Automation editor's Connectors section.
connectors-automation-line = What each Run gets. Turn Other Connectors off to limit a Run to the ones it needs.

# A Project's Connectors list, under its title.
connectors-project-line = What every Task in this Project gets, unless the Task chooses otherwise. Each Task picks a change up the next time its agent starts.

# Tooltip on the Allowed choice.
connectors-hint-allowed = The agent uses it, and the Task's Approval mode applies

# Tooltip on the Ask first choice.
connectors-hint-ask-first = Every call asks first, even in Auto

# Tooltip on the Off choice.
connectors-hint-off = The agent doesn't get it

# Where a Connector comes from, quiet text on its row. $plugin is the plugin's name.
connectors-origin-plugin = { $plugin } plugin

# Under a Connector that didn't start.
connectors-couldnt-connect = Couldn't connect. Concierge tries again with the next Task.

# A Connector's status, next to a dot.
connectors-status-connected = Connected

# A Connector's status, next to a dot.
connectors-status-needs-sign-in = Needs sign-in

# A Connector's status, next to a dot.
connectors-status-didnt-start = Didn't start

# A Connector's status, next to a dot.
connectors-status-starting = Starting

# A Connector's status when the Codex app turned it off.
connectors-status-off-in-codex = Turned off in Codex

# A Connector's status when Claude Code turned it off.
connectors-status-off-in-claude-code = Turned off in Claude Code

# How many tools a Connector offers, on its row. $count is a number.
connectors-tools = { $count ->
    [0] No tools
    [one] 1 tool
   *[other] { $count } tools
}

# Where a Program runs, on its row. $location is a command, shown in code.
connectors-location-runs = Runs `{ $location }`

# Where an online service or app is, on its row. $location is a URL, shown in code.
connectors-location-at = At `{ $location }`

# Tag on a tool that only reads.
connectors-hint-read-only = Read-only

# Tag on a tool that can delete things.
connectors-hint-can-delete = Can delete

# How many Connectors a Task gets, in the Task's header button. $count is a number.
connectors-count = { $count ->
    [0] No Connectors
    [one] 1 Connector
   *[other] { $count } Connectors
}

# The first choice of a Connector's setting picker.
connectors-default = Default

# A Connector's picker button while it follows the default. $setting is Allowed, Ask first or Off.
connectors-default-shown = Default · { $setting }

# Under the Default choice. $setting is Allowed, Ask first or Off.
connectors-default-detail = Follow the default, { $setting } now

# The Other Connectors row, under its title.
connectors-others-line = Every Connector not set above, and any added later.

# Other Connectors' first choice.
connectors-follow-default = Follow the default

# Under the first choice of Other Connectors.
connectors-follow-default-detail = Each follows the default, as it would without this list

# Under the Off choice of Other Connectors.
connectors-off-others-detail = Only the Connectors set above, and none added later

# Title of a Project's Connectors dialog. $name is the Project's name.
connectors-project-title = Connectors for “{ $name }”

# Title of the Task header's Connectors popover.
connectors-task-title = Connectors for this Task

# Button in that popover; opens Settings. Keep it short.
connectors-defaults-button = Defaults…

# Tooltip on that button.
connectors-defaults-tip = Open Settings' Connectors section

# Button that restarts Concierge's background service.
connectors-restart-service = Restart service

# Tooltip on that button.
connectors-restart-service-tip = Restarts Concierge's background service, after any running Task

## The Ensemblr Bridge Connector.

# The Bridge row, while it is Off.
connectors-ensemblr-off-unless = Off unless you turn it on.

# The Bridge row, while it isn't Off.
connectors-ensemblr-warning = Starts and steers Ensemblr agents on this computer, which run without a sandbox. A Task at any Access level can use it to change your repositories.

# Label of the Bridge Task picker.
connectors-ensemblr-bridge-label = Messages from Ensemblr go to

# Under the picker while a Task takes the messages.
connectors-ensemblr-bridge-hint = Messages from Ensemblr's agents go to the Task that started or last steered the agent's Session tree. The Bridge Task takes only the rest, when it is free, and starts its next turn.

# Under the Bridge Task picker while that Task's Ensemblr Connector is Off.
connectors-ensemblr-bridge-off = The Ensemblr Connector is Off for this Task, so it gets no messages. Until you turn it on, they become notifications in Ensemblr.

# Above the Composer while Ensemblr waits for the user to confirm a write.
connectors-ensemblr-confirming = Ensemblr is asking for confirmation. Open Ensemblr to answer.

# Under the picker while no Task takes the messages.
connectors-ensemblr-no-bridge-hint = Messages from Ensemblr's agents go to the Task that started or last steered the agent's Session tree. With no Bridge Task, a message nobody takes is saved in Ensemblr as a notification.

# The picker's choice of no Task.
connectors-ensemblr-none = None

# Under that choice.
connectors-ensemblr-none-detail = Turns off only the fallback for messages no Task takes

# The picker's button for a Task this computer doesn't list.
connectors-ensemblr-unknown-task = A Task not listed here

# Starts the notice when a pick is refused.
connectors-ensemblr-bridge-refused = Couldn't change where Ensemblr's messages go

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-running = Ensemblr is running

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-running = Ensemblr isn't running

# Status of the Ensemblr Bridge in Settings. $ensemblr and $concierge are version numbers.
connectors-ensemblr-version-mismatch = Ensemblr { $ensemblr } and Concierge { $concierge } must match. Update both.

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-answering = Ensemblr didn't answer

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-untrusted = Ensemblr is blocked to keep it safe

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-running = Running

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-not-running = Isn't running

## The composer's Ensemblr Bridge button and its menu.

# The menu's text under its title.
connectors-bridge-about = Claude in this Task can start and steer Ensemblr's agents in the Ensemblr Projects you link here, and in no others.

# The menu's setting label.
connectors-bridge-setting-label = For this Task

# The menu, while the Task links Projects and the Bridge is Off.
connectors-bridge-off-with-links = The Ensemblr Bridge is Off for this Task, so Claude can't reach these yet.

# The button's text beside the e: the first Project and how many more. $first is a name, $count a number.
connectors-bridge-label-more = { $first } +{ $count }

# The button's text while the Bridge is Off. $label is a name, or a name and a count.
connectors-bridge-label-off = { $label } · Off

# Tooltip on the button when the Task links nothing. $no_links is the sentence about linking a Project.
connectors-bridge-tip-no-links = Ensemblr Bridge. { $no_links }

# Tooltip while the Bridge is Off. $names lists Projects.
connectors-bridge-tip-off = The Ensemblr Bridge is Off for this Task. Turn it on to reach { $names }.

# Tooltip before the daemon has said whether the Bridge is on for the Task. $names lists Projects.
connectors-bridge-tip-pending = Linked to { $names }.

# Tooltip while Ensemblr isn't running. $word says how Ensemblr is; $names lists Projects.
connectors-bridge-tip-not-running = { $word }. This Task reaches { $names } once it runs.

# Tooltip while every call asks first. $names lists Projects.
connectors-bridge-tip-ask-first = Claude in this Task can work in { $names } through Ensemblr, asking you first.

# Tooltip while the Bridge is on. $names lists Projects.
connectors-bridge-tip-on = Claude in this Task can work in { $names } through Ensemblr.

# Two or three Project names. $first is a comma-separated list, $last the final name.
connectors-bridge-names-few = { $first } and { $last }

# More than three Project names. $shown is a comma-separated list, $count the rest.
connectors-bridge-names-more = { $shown } and { $count } more

## Linking Ensemblr Projects to a Concierge Project or Task.

# Title of the Project screen's section.
connectors-links-section-title = Ensemblr Projects

# Under that title.
connectors-links-project-line = Every Task in this Project can reach these Ensemblr Projects through the Ensemblr Bridge, besides any the Task links itself.

# Tag on a linked Project this computer doesn't have.
connectors-links-not-here = Not on this computer

# Tooltip on a Project linked by the Task's own Project.
connectors-links-from-project = Linked by this Task's Project. Change it there.

# Quiet tag on such a row. Keep it short.
connectors-links-from-project-note = From the Project

# What a Task's row both it and its Project link says after its name.
connectors-links-both-note = Task and Project

# Shown when nothing is linked.
connectors-links-no-links = Link an Ensemblr Project to use it.

# Shown when Ensemblr has no Projects.
connectors-links-no-projects = Ensemblr has no Projects yet.

# Shown while the list loads.
connectors-links-loading = Reading Ensemblr's Projects…

# Starts the notice when reading the list failed.
connectors-links-couldnt-read = Couldn't read Ensemblr's Projects

# Retry button after a failed read. Keep it short.
connectors-links-try-again = Try again

# The tip of the button that reads Ensemblr's Projects again, to find one added since.
connectors-links-refresh = Refresh Ensemblr's Projects

# Starts the notice when a change was refused.
connectors-links-refused = Couldn't change the linked Ensemblr Projects

# Placeholder of the search field.
connectors-links-search = Link an Ensemblr Project…

# Shown when a search finds nothing.
connectors-links-no-match = No other Ensemblr Project matches.

# Tooltip on a linked Project's remove button.
connectors-links-unlink = Unlink

# Screen reader label of that button. $name is the Project's name.
connectors-links-unlink-named = Unlink { $name }

# The tip of the remove button on such a row.
connectors-links-unlink-own = Remove the Task’s link. The Project’s link will stay.

# The accessible name of that button.
connectors-links-unlink-own-named = Remove this Task’s link to { $name }

# Under the offered Projects when more match. $count is a number.
connectors-links-more = { $count ->
    [one] 1 more. Type to find it.
   *[other] { $count } more. Type to find them.
}

# Why no new link can be picked while Ensemblr and Concierge versions differ. $word says how Ensemblr is.
connectors-links-unavailable-mismatch = { $word }. Then you can link another of its Projects.

# Why no new link can be picked while Ensemblr is blocked. $word says how Ensemblr is.
connectors-links-unavailable-untrusted = { $word }. Settings says why.

# Why no new link can be picked while Ensemblr is closed or silent. $word says how Ensemblr is.
connectors-links-unavailable-open-it = { $word }. Open it to link another of its Projects.

# A Connector's kind: a service reached over the internet. Keep it short.
connectors-kind-online-service = Online service

# A Connector's kind: an app installed on this computer. Keep it short.
connectors-kind-app-on-this-computer = App on this computer

# A Connector's kind: a program that runs on this computer. Keep it short.
connectors-kind-program-on-this-computer = Program on this computer
