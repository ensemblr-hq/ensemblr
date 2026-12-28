## The composer: its buttons, popups, strips, the model picker's words, and the dialogs that move things between Accounts.

# The composer button that opens the file chooser. Tooltip.
composer-attach-files = Attach files
# The Remove button on an Attachment chip. Tooltip.
composer-attachment-remove = Remove this Attachment
# The composer's Stop button, while a turn runs. Tooltip and accessibility label.
composer-stop = Stop
# The composer's Send button. Accessibility label; the tooltip is the send key.
composer-send = Send

# What the empty field says: $agent is the Harness's agent name, such as Claude. Keep it on one line.
composer-placeholder = Ask { $agent } anything. Type / for commands or @ for files.

# Shown when a directory is dropped on the composer.
composer-attachments-no-folders = A Folder can't go with a message. Attach it to the Task with the + under the composer instead.

# Shown when a directory is dropped on the Quick panel, which has no button that attaches a Folder.
composer-attachments-no-folders-quick = A Folder can't go with a message. Open a Task in the Main window and attach it there.

# Shown when more files are added than a message takes. $max is the limit.
composer-attachments-too-many = A message takes at most { $max } Attachments.

## The "/" and "@" popups.

# The tag on a slash command that only works in Claude Code's terminal; keep it short.
composer-popup-terminal-only = Terminal only
# The file popup, while the first search runs.
composer-popup-searching = Looking for files…
# The file popup, when nothing matched.
composer-popup-no-files = No files
# What the "@" popup calls where a file was found; keep it short.
composer-place-folder = Folder
composer-place-project = Project
composer-place-scratch = Scratch
composer-place-output = Output
composer-place-home = Home

## The model picker.

# What the model picker says for a model or thinking level left to the Harness when it can't name it.
composer-model-default = Default
# The model button's tooltip before the Harness has started and listed its models. $agent is the Harness's agent name.
composer-model-tip-empty = The models show up once { $agent } has started
# The model button's tooltip once models are listed.
composer-model-tip = The model and thinking level this Task runs on, from its next message
# The picker's empty state. $agent is the Harness's agent name.
composer-model-empty = The models show up once { $agent } has started.
# Why another Harness's models can't be picked once the Task has sent. $harness is the Harness's name.
composer-model-held = Start a new Task to use { $harness }
# The picker's footer menu heading for the Task's Access level.
composer-footer-access = Access level
# The picker's footer menu heading for the Task's Approval mode.
composer-footer-approval = Approval mode

## The context window meter.

# The meter popover's title.
composer-context-title = Context window
# How much of the context window is used. $percent is a whole number.
composer-context-used = { $percent }% used

## The Folders this Machine hasn't mapped, above the composer.

# What the strip says when the daemon refused a message for Folders it can't name here.
composer-unmapped-refused = A Folder isn't on this Machine.
# The strip's button that sends the message anyway, when one Folder is unmapped.
composer-unmapped-send-without-one = Send without it
# The same button when several Folders are unmapped.
composer-unmapped-send-without-many = Send without them
# The button that asks for the directory a Folder is in here, when several Folders are listed. $name is the Folder's name.
composer-unmapped-map-named = Map { $name }…
# The same button when one Folder is listed.
composer-unmapped-map = Map…
# That button's tooltip for a Folder attached on another Machine. $machine is that Machine's name, $path where it sits.
composer-unmapped-attached-on = Attached on { $machine } as { $path }

## The voice button's status line.

# A failed dictation's button that tries again.
composer-voice-retry = Try again
# A failed dictation's button that downloads the speech model again.
composer-voice-redownload = Download again

## The Ensemblr Bridge strip.

# The button that opens Settings' Ensemblr Bridge section; keep it short.
composer-bridge-defaults = Defaults…
# That button's tooltip.
composer-bridge-defaults-tip = Open Settings' Ensemblr Bridge section

## Where a Task syncs: the Account chip and its menu, and the sign-out and move dialogs.

# The line under This Machine only in a picker.
composer-placement-this-machine-detail = Stays on this Machine. No Sync server gets it.
# What a group, a picker or a mark calls a thing whose Account this Machine has left.
composer-placement-unknown-account = Another Account
# The composer's Account chip tooltip, after the Account's name and detail.
composer-placement-chip-tooltip = Where this Task syncs. Set before sending.
# The name of the place for things that never sync.
composer-placement-this-machine-only = This Machine only
# The line under an Account this Machine has left, in a picker.
composer-placement-account-gone = This Machine isn't signed in to it any more.
# The line under an Account that has an Alias. $email is its address, $host its server.
composer-placement-detail-alias = { $email } on { $host }
# The line under an Account in a picker. $host is its server.
composer-placement-detail-syncs = Syncs through { $host }

# A count in the sign-out line.
composer-placement-count-project = { $count ->
    [one] 1 Project
   *[other] { $count } Projects
}
composer-placement-count-task = { $count ->
    [one] 1 Task
   *[other] { $count } Tasks
}
composer-placement-count-automation = { $count ->
    [one] 1 Automation
   *[other] { $count } Automations
}
composer-placement-count-skill = { $count ->
    [one] 1 Skill
   *[other] { $count } Skills
}
# Joins the counts in the sign-out line. $rest is the earlier counts, already separated by commas.
composer-placement-list-end = { $rest } and { $last }

# The sign-out dialog's line when nothing of the Account is here.
composer-placement-leaving-none = Nothing of this Account is on this Machine.
# What signing out removes. $list is the counts, such as "2 Projects and 1 Task". The Sync server keeps them.
composer-placement-leaving-kept = { $list } leave this Machine. The Sync server keeps them, and signing in again with the Recovery key brings them back.
# The same when a Project is among them.
composer-placement-leaving-kept-projects = { $list } leave this Machine. The Sync server keeps them, and signing in again with the Recovery key brings them back. A Project's Tasks, Memory and Automations go with it.
# What signing out removes when this is the Account's last Machine, so the server keeps nothing.
composer-placement-leaving-last = { $list } leave this Machine.
# The same when a Project is among them.
composer-placement-leaving-last-projects = { $list } leave this Machine. A Project's Tasks, Memory and Automations go with it.

# The warning when this Machine is the Account's last.
composer-placement-last-machine = This is the Account's last Machine. Signing it out deletes the Account and everything in it from the Sync server. This can't be undone.
# The warning when the server's list of Machines hasn't been read.
composer-placement-last-machine-maybe = This Machine may be the Account's last: the Sync server hasn't said which Machines it has. If it is, signing it out deletes the Account and everything in it from the Sync server. This can't be undone.
# The sign-out dialog's title. $account is the Account's address.
composer-placement-sign-out-question = Sign out of { $account }?
# The sign-out dialog's title once the sign-out failed.
composer-placement-sign-out-failed = Couldn't sign out of { $account }
# The sign-out dialog's checkbox, followed by a picker of where to move things.
composer-placement-move-first = Move them first to
# The sign-out dialog's body while it counts what leaves.
composer-placement-counting = Counting what leaves this Machine…
# The sign-out dialog's button while things move. $done is the one being moved, $total how many.
composer-placement-signing-progress = Moving { $done } of { $total }…
# The sign-out dialog's button while it signs out.
composer-placement-signing-out = Signing out…
# The sign-out dialog's button when this is the Account's last Machine.
composer-placement-sign-out-delete = Sign out and delete Account
# The sign-out dialog's button.
composer-placement-sign-out = Sign out

# The move dialog's line for a Project: what moves with it. Nothing is removed from a server.
composer-placement-move-project = Its Tasks, Instructions, Memory and Automations move with it.
# The same for a Project that syncs through $host, whose first copy is removed.
composer-placement-move-project-removed = Its Tasks, Instructions, Memory and Automations move with it. It is removed from { $host } for good.
# The move dialog's line for an Automation.
composer-placement-move-automation = Its Runs move with it.
# The same for an Automation that syncs through $host.
composer-placement-move-automation-removed = Its Runs move with it. It is removed from { $host } for good.
# The move dialog's line for a Task or a Skill that syncs through $host.
composer-placement-move-removed = It is removed from { $host } for good.
# The move dialog's title. $name is the thing's name.
composer-placement-move-question = Move “{ $name }”
# The move dialog's title once the move failed.
composer-placement-move-failed = Couldn't move “{ $name }”
# The move dialog's label before the picker of where to move to.
composer-placement-move-to = Move to
# The move dialog's button while it moves.
composer-placement-moving = Moving…
# The move dialog's button after a refusal.
composer-placement-move-retry = Try again
# The move dialog's button.
composer-placement-move = Move

# The strip above the composer for a message that takes files from another Account's things to the Task's server. $count is the number of files, $from picks the source (machine, others or account), $name is the Account's name, $host the server.
composer-placement-reach = This message takes { $count ->
    [one] a file
   *[other] { $count } files
} { $from ->
    [machine] kept on This Machine only
    [others] from other Accounts
   *[account] from { $name }
} to { $host }.

## The Quick panel, the file right-click menu and the daemon start notices.

# Quick panel, Account picker button tooltip. $account is the Account the next click moves to.
composer-quick-account-tip = Where this Chat syncs. Click for { $account }.

# Quick panel, line under the box while no Harness is set up.
composer-quick-setup-missing = Concierge isn't set up yet.

# Quick panel, button beside that line; opens Concierge's Setup screen. Keep it short.
composer-quick-setup-open = Open Concierge

# Quick panel, button that moves the Chat to the Main window. Keep it short.
composer-quick-pop-out = Pop out

# Quick panel, the agent's name before the daemon names a Harness; the subject of the sentences below.
composer-quick-agent-generic = The agent

# Quick panel, working line while the agent has not answered yet. $agent is its name.
composer-quick-thinking = { $agent } is thinking…

# Quick panel, card title when the Chat waits for a permission. $agent is its name.
composer-quick-permission-title = { $agent } needs permission to go on

# Quick panel, the card's explanation.
composer-quick-permission-why = Answer it in the Main window.

# Quick panel, the card's button; opens the permission in the Main window.
composer-quick-permission-review = Review permission

# File menu, item that opens the file.
composer-menu-open = Open

# File menu, item that shows the file in the file manager.
composer-menu-show-in-folder = Show in Folder

# File menu, item that asks which app opens the file.
composer-menu-open-with = Open With…

# File menu, item that puts the file's path on the clipboard.
composer-menu-copy-path = Copy Path

# File menu, item that puts the picture on the clipboard.
composer-menu-copy-image = Copy Image

# File menu, item that makes a SKILL.md a new Skill.
composer-menu-add-to-skills = Add to Skills…

# File menu, greyed-out line when the file is gone.
composer-menu-missing = This file is no longer on disk

# Error notice when copying a picture fails. $reason is the system's reason.
composer-menu-copy-image-failed = Couldn't copy the picture. Try again. ({ $reason })

# Settings note under Restart on macOS: what restarting goes through.
composer-parts-service-restarts-launchd = Restarts the daemon's launchd agent.

# Settings note under Restart on Linux: what restarting goes through.
composer-parts-service-restarts-systemd = Restarts the daemon's systemd user unit.

# Notice title when the app could not start the daemon.
composer-parts-service-failed-title = Couldn't start Concierge in the background.

# Notice detail. $reason is why it failed.
composer-parts-service-failed-detail = Choose Try again, or wait: Concierge keeps trying. ({ $reason })

# Notice title when the daemon starts but keeps stopping.
composer-parts-service-stopping-title = Concierge keeps stopping in the background.

# Notice detail. $log says where to look: a file path on macOS, a command on Linux.
composer-parts-service-stopping-detail = Choose Try again. If it keeps stopping, its log may say why: { $log }.

# Notice title while the app starts the daemon.
composer-parts-service-starting = Starting Concierge…

# Shown in the history when Edit can't put a message back. $held is how many Attachments the message box holds, $most how many a message takes.
composer-too-many-attachments = The message box holds { $held } Attachments, and a message takes at most { $most }. Take some off, then choose Edit again.
