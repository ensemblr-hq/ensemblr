## The main window: its sidebar, title bar, welcome screen, confirmations, notices, and the words the composer's meter and Harness-specific lines use.

# The composer's context meter, to a screen reader and in its tooltip. $percent is a whole number.
main-window-context-window-full = Context window { $percent }% full
# The context panel once the window is mostly full. $harness is the Harness's name.
main-window-context-window-compacts = { $harness } compacts the conversation when the window fills up.

# Above the composer when this Machine lacks the Task's Harness: the history reads, nothing can be sent. $harness is the Harness's name.
main-window-harness-missing = This Task runs on { $harness }, which isn't installed on this computer. Install { $harness } to continue it here.
# Under a Harness in a picker. $program is the command's name.
main-window-harness-pick-detail = Runs the { $program } command on this computer.
# How the history names a Harness's own pick of a model or thinking level. $harness is the Harness's name.
main-window-harness-default = { $harness }'s default
# The composer's placeholder. $agent is the agent's name.
main-window-harness-ask-anything = Ask { $agent } anything…
# The question card's note field. $agent is the agent's name.
main-window-harness-note-placeholder = Add a note for { $agent }
# The welcome line. $agent is the agent's name.
main-window-harness-welcome-question = What should { $agent } work on?
# The Connectors button's tooltip. $count is already worded, such as "2 Connectors"; $agent is the agent's name.
main-window-harness-connectors-tooltip = { $count } this Task's { $agent } can use
# The Outputs panel's Work files heading tooltip. $agent is the agent's name.
main-window-harness-work-files-tooltip = Files { $agent } kept for itself, such as snapshots and logs
# The tooltip of "Send without it" in the composer's strip. $agent is the agent's name.
main-window-harness-wont-reach-folder = { $agent } won't reach the Folder in this message
# The tooltip of "Send without it" under a message the daemon refused. $agent is the agent's name.
main-window-harness-wont-reach-unmapped = { $agent } won't reach the Folders this Machine hasn't mapped

## Notices about the daemon, Claude Code, the tray icon and the keyboard shortcut.

# The reason shown when nothing answers on the daemon's socket. $socket is its path.
main-window-status-nothing-answers = Nothing answers at { $socket }
# A notice's headline when the Mac has no menu-bar icon.
main-window-status-menu-bar-missing = Concierge couldn't add its menu-bar icon.
# A notice's headline when the desktop has no tray icon.
main-window-status-tray-missing = Concierge couldn't add its tray icon.
# What a missing menu-bar icon means for closing the window, when the Dock icon brings the app back.
main-window-status-tray-mac-returns = Closing this window leaves Concierge running. Click its Dock icon to open this window, and quit it from the Dock icon's menu.
# What a missing menu-bar icon means for closing the window, when nothing brings the app back.
main-window-status-tray-mac-quits = Closing this window quits Concierge.
# What a missing tray icon means for closing the window on Linux, when the app can be started again.
main-window-status-tray-linux-returns = Closing this window leaves Concierge running. Start Concierge again to open this window, and quit it with Ctrl+Q. On GNOME, install and turn on the AppIndicator extension to get a tray icon.
# What a missing tray icon means for closing the window on Linux, when nothing brings the app back.
main-window-status-tray-linux-quits = Closing this window quits Concierge. On GNOME, install and turn on the AppIndicator extension, then start Concierge again.
# What to do when the global shortcut couldn't be bound, on the Mac.
main-window-status-hotkey-mac = The Quick panel still opens from the menu-bar icon.
# What to do when the global shortcut couldn't be bound, on Linux. Keep the quoted command as it is.
main-window-status-hotkey-linux = Bind "concierge-app --quick-panel" to a key in your desktop's keyboard settings.
# A notice's headline when the global keyboard shortcut couldn't be set up.
main-window-status-hotkey-failed = Concierge couldn't set up its keyboard shortcut.
# A notice's headline while the UI reaches the daemon for the first time.
main-window-status-connecting = Connecting…
# A notice's headline while the connection to the daemon is coming back.
main-window-status-reconnecting = Reconnecting…
# A notice's headline when the daemon isn't running.
main-window-status-not-running = Concierge isn't running in the background.
# The notice's detail when the daemon isn't running. $reason says why.
main-window-status-not-running-detail = Choose Try again, or wait: Concierge keeps trying. ({ $reason })
# A notice's headline when the daemon doesn't answer.
main-window-status-not-responding = Concierge isn't responding.
# The notice's detail when the daemon doesn't answer. $reason says why.
main-window-status-not-responding-detail = Restart the service to fix it. Working Tasks stop and continue with your next message. ({ $reason })
# A notice's headline when the daemon can't be reached for another reason.
main-window-status-cant-reach = Can't reach Concierge in the background.
# A notice's headline when the check couldn't tell whether Claude Code is signed in.
main-window-status-claude-unknown = Concierge couldn't tell whether Claude Code is signed in.
# A notice's headline when the installed Claude Code is too old and its version is unknown. $oldest is a version number.
main-window-status-claude-old = This Claude Code is older than { $oldest }, the oldest version Concierge supports.
# A notice's headline when the installed Claude Code is too old. $version and $oldest are version numbers.
main-window-status-claude-old-version = Claude Code { $version } is older than { $oldest }, the oldest version Concierge supports.
# The notice's detail for an old Claude Code. Keep the quoted command as it is.
main-window-status-claude-update = Update it with "claude update", or the way you installed it, then check again.
# A notice's headline when a Harness's check couldn't tell whether it is ready. $harness is its name.
main-window-status-harness-unknown = Concierge couldn't tell whether { $harness } is ready.
# A notice's headline when the daemon couldn't be asked about Claude Code.
main-window-status-claude-check-failed = Couldn't check Claude Code.

## The line under the Task header while changes wait for the turn at work to end.

# A waiting change, the first or a later one of the line below. $first is "yes" for the line's start, which takes a capital in English. $project is the Project's name.
main-window-waiting-moves = { $first ->
        [yes] Moves into { $project }
       *[no] moves into { $project }
    }
# A waiting change when the Project's name isn't known yet. $first is "yes" for the line's start.
main-window-waiting-moves-unnamed = { $first ->
        [yes] Moves into its new Project
       *[no] moves into its new Project
    }
# A waiting change. $first is "yes" for the line's start. $level is an Access level's name.
main-window-waiting-access-level = { $first ->
        [yes] Switches to { $level }
       *[no] switches to { $level }
    }
# A waiting change. $first is "yes" for the line's start. $grant is a Grant's name.
main-window-waiting-grant = { $first ->
        [yes] Switches on { $grant }
       *[no] switches on { $grant }
    }
# A waiting change. $first is "yes" for the line's start.
main-window-waiting-connectors = { $first ->
        [yes] Takes its new Connector settings
       *[no] takes its new Connector settings
    }
# A waiting change. $first is "yes" for the line's start.
main-window-waiting-writable = { $first ->
        [yes] Makes a Folder read and write
       *[no] makes a Folder read and write
    }
# Adds one more waiting change to the earlier ones of the line. $rest is what came before, $next the change.
main-window-waiting-comma = { $rest }, { $next }
# Joins the waiting changes. $rest is the earlier ones, already joined, $last the final one.
main-window-waiting-and = { $rest } and { $last }
# The line under the Task header. $changes lists what waits, as "Moves into Taxes and switches to Full access".
main-window-waiting-line = { $changes } when this turn ends.

# What the sidebar calls a Task that has no title yet.
main-window-untitled-task = New Task

## The Task rows: what a turn did and what the Task is doing now.

# What a turn did to its files, when it only changed some. $count is how many.
main-window-tally-changed = { $count ->
    [one] { $count } file changed
   *[other] { $count } files changed
}
# What a turn did to its files, when it only created some. $count is how many.
main-window-tally-created = { $count ->
    [one] { $count } file created
   *[other] { $count } files created
}
# What a turn did to its files, when it created some and changed others.
main-window-tally-created-changed = { $created ->
    [one] { $created } file created, { $changed } changed
   *[other] { $created } files created, { $changed } changed
}
# What the Task is doing, in a word: its message is on its way.
main-window-activity-sending = Sending
# What the Task is doing, in a phrase: it asked a question.
main-window-activity-waiting = Waiting for your answer
# What the Task is doing, in a word: the agent is writing its answer.
main-window-activity-writing = Writing
# What the Task is doing when several tools run at once. $count is how many.
main-window-activity-running-tools = { $count ->
    [one] Running { $count } tool
   *[other] Running { $count } tools
}
# What the Task is doing, in a word: the agent is thinking.
main-window-activity-thinking = Thinking
# The name a failure gives a tool call whose tool has no name.
main-window-failed-last-tool = The last tool call
# What a failed turn says. $name is the tool's name.
main-window-tool-failed = { $name } failed
# What a failed turn says, with the reason. $name is the tool's name, $why the first line of its output.
main-window-tool-failed-why = { $name } failed: { $why }

## The settings list's groups and sections.

# A heading over a group of settings sections.
main-window-group-app = App
# A heading over a group of settings sections.
main-window-group-tasks = Tasks
# A heading over a group of settings sections.
main-window-group-you = You
# A heading over a group of settings sections.
main-window-group-help = Help
# A settings section's name in the list; keep it short.
main-window-section-general = General
# A settings section's name in the list; keep it short.
main-window-section-hotkeys = Hotkeys
# A settings section's name in the list; keep it short.
main-window-section-defaults = Defaults for new Tasks
# A settings section's name in the list; keep it short.
main-window-section-account = Account
# A settings section's name in the list; keep it short.
main-window-section-connectors = Connectors
# A settings section's name in the list; keep it short.
main-window-section-ensemblr = Ensemblr Bridge
# A settings section's name in the list; keep it short.
main-window-section-skills = Skills
# A settings section's name in the list; keep it short.
main-window-section-network = Network
# A settings section's name in the list; keep it short.
main-window-section-storage = Tasks and storage
# A settings section's name in the list; keep it short.
main-window-section-diagnostics = Diagnostics
# A settings section's name in the list; keep it short.
main-window-section-about = About

## The sidebar's foot and the notice banner.

# A Task mark's tooltip while it works.
main-window-mark-working = Working
# A Task mark's tooltip while it waits for the user.
main-window-mark-needs-you = Needs you
# A Task mark's tooltip when its last turn failed.
main-window-mark-failed = Failed
# At the foot of the sidebar while the connection to the daemon comes back; keep it short.
main-window-problem-reconnecting = Reconnecting…
# At the foot of the sidebar when the daemon isn't running; keep it short.
main-window-problem-not-running = Concierge isn't running
# At the foot of the sidebar when the daemon doesn't answer; keep it short.
main-window-problem-not-responding = Concierge isn't responding
# At the foot of the sidebar when the daemon can't be reached; keep it short.
main-window-problem-cant-reach = Can't reach Concierge
# The Settings button's tooltip. $keys is its keyboard shortcut.
main-window-settings-tip = Settings ({ $keys })
# The tooltip of a notice's close button.
main-window-dismiss = Dismiss
# A notice's button; keep it short.
main-window-remedy-try-again = Try again
# A notice's button; keep it short.
main-window-remedy-check-again = Check again
# A notice's button; keep it short.
main-window-remedy-got-it = Got it
# A notice's button; keep it short.
main-window-remedy-restart-when-idle = Restart when idle
# A notice's button; keep it short.
main-window-remedy-restart-now = Restart now
# A notice's button; keep it short.
main-window-remedy-cancel = Cancel
# A notice's button; keep it short.
main-window-remedy-restart-service = Restart service

# A Task mark's label while it waits for the user's answer to a question.
main-window-mark-needs-your-answer = Needs your answer
# What a Task says while another Machine is at work on a message from another Account. $by is that Account, $machine the Machine.
main-window-elsewhere-working-on = Working on { $by }'s message on { $machine }
# What a Task says while another Machine is at work on it. $machine is the Machine's name.
main-window-elsewhere-at-work = At work on { $machine }
# The note under a long tool text that was cut. $count is how many characters are not shown.
main-window-more-characters = { $count ->
    [one] … { $count } more character
   *[other] … { $count } more characters
}

## The sidebar's Automations and the row menus shared by Automations, Projects and Tasks.

# The question when the user leaves the Automation editor with unsaved edits.
main-window-automation-discard-question = Save the changes to this Automation?
# A button in that question; keep it short.
main-window-automation-keep-editing = Keep editing
# A button in that question; keep it short.
main-window-automation-discard = Discard
# A button in that question; keep it short.
main-window-automation-save = Save
# The sidebar's placeholder when there are no Automations.
main-window-automations-none = No Automations yet
# The sidebar section's heading over the Automations.
main-window-automations-heading = Automations
# The sidebar row that starts a new Automation.
main-window-new-automation = New Automation
# A row menu's item that renames the row.
main-window-rename = Rename
# A row menu's item that turns an Automation's Trigger off.
main-window-automation-disable = Disable
# A row menu's item that turns an Automation's Trigger on.
main-window-automation-enable = Enable
# A row menu's item that opens the dialog moving a thing to another Account.
main-window-move-to-account = Move to Account…
# A row menu's item that deletes the row; the question follows.
main-window-delete = Delete…
# A row menu's submenu that moves a thing into a Project.
main-window-move-to-project = Move to Project
# The submenu's item that takes a thing out of any Project.
main-window-no-project = No Project

## The title bar's buttons.

# The tooltip of the title bar's button while the sidebar is shown.
main-window-title-hide-sidebar = Hide sidebar
# The tooltip of the title bar's button while the sidebar is hidden.
main-window-title-show-sidebar = Show sidebar
# The tooltip of the window's minimize button.
main-window-title-minimize = Minimize
# The tooltip of the window's restore button.
main-window-title-restore = Restore
# The tooltip of the window's maximize button.
main-window-title-maximize = Maximize
# The tooltip of the window's close button.
main-window-title-close = Close

## The sidebar's Projects.

# The label of the dialog button that confirms a deletion; keep it short.
main-window-confirm-delete = Delete
# The placeholder of the box a new Project is named in.
main-window-project-name-placeholder = Name the Project
# The sidebar's placeholder when there are no Projects.
main-window-projects-none = No Projects yet
# The sidebar section's heading over the Projects.
main-window-projects-heading = Projects
# The tooltip of the button that starts a new Project.
main-window-project-new-tip = New Project
# The tooltip of the line under the naming box, which moves the new Project to the next Account. $account is that Account's name.
main-window-project-account-tip = Click for { $account }
# The tooltip of a Project row's button that starts a Task in it.
main-window-project-new-task-tip = New Task in this Project
# The tooltip of a Project row's menu button.
main-window-project-actions = Project actions
# The tooltip of a folded Project's chevron.
main-window-project-show-tasks = Show its Tasks
# The tooltip of an open Project's chevron.
main-window-project-fold-tasks = Fold its Tasks away
# A Project menu's item that opens the Project.
main-window-project-open = Open Project
# A Project menu's item that opens the Project's Connectors.
main-window-project-connectors = Connectors…
# A Project menu's item that opens the Project's Instructions.
main-window-project-instructions = Instructions
# A Project menu's item that attaches a Folder.
main-window-project-attach-folder = Attach Folder
# A Project menu's item that attaches a Folder the agent can only read.
main-window-project-attach-folder-read-only = Attach Folder Read Only
# A Project menu's item that asks where the Project goes.
main-window-project-move-to = Move to…
# A Project row's tooltip when it has no Folders. $name is the Project's name; the name goes on the first line.
main-window-project-tooltip-no-folders = { $name }
    No Folders yet
# The tooltip of the arrow beside New Chat.
main-window-new-menu-tip = More ways to start
# An item of the menu beside New Chat.
main-window-new-cowork-task = New Cowork Task
# An item of the menu beside New Chat.
main-window-new-project = New Project

## The sidebar's Tasks.

# The sidebar section's heading over the pinned Tasks.
main-window-tasks-pinned = Pinned
# The sidebar's placeholder when there are no Tasks.
main-window-tasks-none = Your Tasks show up here
# The sidebar section's heading over the Tasks.
main-window-tasks-heading = Tasks
# A Task menu's item that unpins the Task.
main-window-task-unpin = Unpin
# A Task menu's item that pins the Task.
main-window-task-pin = Pin
# A Task menu's item that opens its Project's directory in the file manager.
main-window-task-open-project-directory = Open Project Directory
# The Move to Project submenu's disabled item when there are no Projects.
main-window-task-no-projects = No Projects Yet
# The Move to Project submenu's item that takes the Task out of its Project.
main-window-task-remove-from-project = Remove from Project
# The question before deleting a Task. $title is the Task's title.
main-window-task-delete-question = Delete “{ $title }”?

## The Setup screen and the welcome screen.

# The Setup screen's title.
main-window-setup-title = Set up Concierge
# The Setup screen's first paragraph.
main-window-setup-intro = Concierge needs one of Claude Code, Codex or Pi installed on this computer and signed in. Set up Claude Code or Codex below.
# What the Setup screen says while the daemon restarts to use a Harness it found. $harness is the Harness's name.
main-window-setup-restarting = Found { $harness }. Concierge is restarting its background service to use it…
# The line beside the Pi documentation button.
main-window-setup-pi-works = Pi works too. Set it up from its documentation.
# The button that opens Pi's documentation.
main-window-setup-pi-docs = Pi's documentation
# The Setup screen's button that checks the Harnesses again; keep it short.
main-window-setup-check-again = Check again
# The welcome screen's hint under the question.
main-window-welcome-hint = Start a Chat, work in one of your Folders, or pick up a Task from the sidebar.
# The welcome screen's button that starts a Chat; keep it short.
main-window-welcome-new-chat = New Chat
# The welcome screen's button that starts a Cowork task; keep it short.
main-window-welcome-new-cowork = New Cowork task
# The title of the pane shown while nothing answers for the daemon.
main-window-offline-title = Concierge can't connect to its background service
# The line under that title.
main-window-offline-detail = Your Chats, Tasks and Automations come back as soon as it answers. Concierge keeps trying.
# The pane's button that reaches for the daemon again; keep it short.
main-window-offline-try-again = Try again

## The sidebar's search.

# The placeholder of the sidebar's search box.
main-window-search-placeholder = Search every Task
# The sidebar section's heading over the search hits.
main-window-search-results = Search results
# The sidebar's placeholder when a search matches nothing.
main-window-search-no-match = Nothing matches
# The sidebar's placeholder in an Account group with nothing in it.
main-window-nothing-here = Nothing here yet
# The tooltip over an Account's heading when the Account syncs. $name is the Account's name, $host the server it syncs through.
main-window-account-syncs-through = { $name }
    Syncs through { $host }

# The line under the new Project's naming box. $account is the Account it will go in.
main-window-project-in-account = In { $account }

## Notices about an app and a background service of different versions.

# The notice's title when the background service is newer than the app.
main-window-skew-newer-title = Quit and open Concierge to update it.
# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-newer-detail = This app is { $app } and its background service { $daemon }.
# The notice's title when the app was updated under a running background service.
main-window-skew-older-title = Concierge was updated. Restart its background service to finish.
# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-older-detail = This app is { $app } and the service still runs { $daemon }. Restarting when idle waits for working Tasks. Restarting now stops them; they continue with your next message.
# The notice's title while the app asks the service to restart.
main-window-skew-asking = Asking the background service to restart…
# Under the waiting title: when the restart happens.
main-window-skew-waiting-detail = It restarts as soon as they are done.
# The notice's title while the service restarts.
main-window-skew-restarting = Restarting the background service…
# The notice's title when the service couldn't be asked to restart.
main-window-skew-failed = Concierge couldn't ask its background service to restart.
# The notice's title while the restart waits for working Tasks. $busy is how many.
main-window-skew-waiting-title = { $busy ->
        [one] Restarting once 1 Task finishes…
       *[other] Restarting once { $busy } Tasks finish…
    }
# The notice's title when the app is older than a service that speaks another protocol.
main-window-skew-incompatible-newer-title = Update Concierge to keep working.
# Under that title. $app and $daemon are the two protocol versions.
main-window-skew-incompatible-newer-detail = Then open it again. This app is older than its background service ({ $app } and { $daemon }).
# The notice's title when the service speaks an older protocol than the app.
main-window-skew-incompatible-older-title = Restart the service to finish updating.
# Under that title.
main-window-skew-incompatible-older-detail = Working Tasks stop and continue with your next message.
# The notice's title when the protocol versions are equal but the service refuses.
main-window-skew-incompatible-equal-title = Restart Concierge to match versions.

# The header's menu entry for the Task's own scratch folder.
main-window-place-scratch = Scratch
# The header's menu entry for the Project's own folder.
main-window-place-project-directory = Project Directory
