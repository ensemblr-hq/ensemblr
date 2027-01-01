## A Task's timeline: its status words, tool lines, Subagents, outputs and the Task view's header and controls.

# What a Subagent's card says when Claude gave it no description.
timeline-subagent-undescribed = Subagent
# How many Subagents are running, in words.
timeline-subagents-running = { $count ->
    [one] { $count } Subagent running
   *[other] { $count } Subagents running
}

# The line under a file's name: what the Task did to it.
timeline-file-created = Created
# The line under a file's name: what the Task did to it.
timeline-file-changed = Changed
# The line under a file's name when the file isn't there any more.
timeline-file-missing = Missing

# The heading of the Work files section. $count is how many files there are.
timeline-work-files-heading = Work files ({ $count })

## The screen of a deleted Task.

# What the screen of a deleted Task says.
timeline-task-deleted = This Task was deleted
# The button on that screen, which closes the Task; keep it short.
timeline-deleted-back = Back

## The Outputs panel and its toggle.

# The tooltip of the header icon that shows the Outputs panel.
timeline-outputs-show = Show Outputs
# The tooltip of the header icon that hides the Outputs panel.
timeline-outputs-hide = Hide Outputs
# The header icon's label while the panel is hidden. $count is how many Outputs there are.
timeline-outputs-toggle-count = Outputs { $count }
# The tooltip of an Output that lives on another Machine. $machine is its name, $path the file's path there.
timeline-output-on-machine-path = On { $machine }: { $path }
# The line under the name of an Output that lives on another Machine. $machine is its name.
timeline-output-on-machine = On { $machine }

## The Task view's timeline lines.

# The label of a printed command's output when the command has no name.
timeline-command-output = Command output
# A notice's link; keep it short.
timeline-open-network-settings = Open network settings
# A notice's link; keep it short.
timeline-open-connectors = Open Connectors
# A notice's link that picks a stopped turn up again; keep it short.
timeline-continue = Continue
# The heading when the user declined to answer questions. $agent is the agent's name, $count how many questions it asked.
timeline-declined-questions = { $count ->
    [one] You declined to answer { $agent }'s question
   *[other] You declined to answer { $agent }'s questions
}
# The word on an approval line the user allowed.
timeline-approval-allowed = Allowed
# The word on an approval line the user denied.
timeline-approval-denied = Denied
# The word on an approval line that was withdrawn before the user answered.
timeline-approval-withdrawn = Withdrawn

## A Subagent's card, and a message that waits or was refused.

# What a Subagent's card says when it was stopped before it reported.
timeline-subagent-stopped = Stopped before it reported anything.
# What a Subagent's card says while it has no result.
timeline-subagent-no-result = No result yet.
# What the card of a Subagent that Concierge started says until it writes or does anything.
timeline-subagent-starting = Starting…
# What a held message says it waits for. $machine is the Machine's name.
timeline-held-for-machine = Waits for { $machine } to finish
# What a held message says when it waits for a Machine the Task didn't name.
timeline-held-other-machine = Waits for the other Machine to finish
# What a message held for this Task's own turn says.
timeline-held-here = Waits until this Task is free
# What a refused message says. $reason is why the daemon refused it.
timeline-not-sent = Not sent: { $reason }
# A refused message's button; keep it short.
timeline-retry = Retry
# A refused message's button that sends it without the Folders this Machine hasn't mapped; keep it short.
timeline-send-without-it = Send without it
# A refused message's button that puts it back in the message box; keep it short.
timeline-edit = Edit
# The tooltip of that button.
timeline-edit-tip = Put it back in the message box

## A failed turn.

# Under a failed turn: what to do next. Case: signing in helps.
timeline-failure-next-sign-in = Sign in, then send your message again.
# Case: Pi, which is signed in from its own program. Keep pi and /login as they are.
timeline-failure-next-pi = Run pi in a terminal and type /login, then send your message again.
# Case: it failed on another Machine, where signing in has to happen. $agent is the agent's name.
timeline-failure-next-elsewhere = Sign in to { $agent } on the Machine this ran on.
# Case: a rate limit or billing.
timeline-failure-next-plan = Check the plan and billing, then continue.
# Case: the message itself was declined.
timeline-failure-next-change = Change your message and send it again.
# Case: sending the message again may work.
timeline-failure-next-again = Send your message again.
# Case: the provider blocked the account. Details is the toggle under this line.
timeline-failure-next-blocked = The provider says why under Details. Send your message again once it's cleared.
# Case: the provider is down.
timeline-failure-next-wait = Send your message again in a moment.
# Case: the account may not use the model.
timeline-failure-next-model = Pick another model, then send your message again.
# Case: the conversation is too long.
timeline-failure-next-context = Shorten your message, or start a new Chat.
# Case: a limit, or the agent cancelled. Continue is the button under this line.
timeline-failure-next-continue = Continue picks up where it stopped.

## The permission card's buttons.

# The permission card's note while the Task is held back. $held is the reason without its final full stop.
timeline-permission-held = { $held }. Answer it once the session ends.
# The permission card's button that denies the call; keep it short.
timeline-permission-deny = Deny
# The permission card's button that allows this one call, beside a lasting allow; keep it short.
timeline-permission-allow-once = Allow once
# The permission card's button that allows the call; keep it short.
timeline-permission-allow = Allow

## The Task view's menus, header and footer.

# A right-click menu's item that copies the selected text; keep it short.
timeline-menu-copy = Copy
# A right-click menu's item that selects all the text; keep it short.
timeline-menu-select-all = Select All
# The tooltip of the button in the Task header that opens its Access level, Approval mode and Grants.
timeline-reach-tip = Access level, Approval mode and Grants
# When an Approval mode stops to ask, in a few words; starts lowercase and follows the Access level's name.
timeline-approval-ask = asks before acting
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-auto = asks before deleting for good
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-never-ask = asks only for Connectors
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-ask-line = Asks before acting
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-auto-line = Asks before deleting for good
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-never-ask-line = Asks only for Connectors
# The error above the composer when the agent stopped. $agent is its name, $reason says why without a final full stop.
timeline-agent-stopped = { $agent } stopped: { $reason }. Your next message starts it again.
# Who a Task was shared by when the name isn't known.
timeline-the-owner = The owner
# The empty Task's invitation. $agent is the agent's name.
timeline-say-what-you-need = Say what you need. { $agent } starts with your first message.

# The history's line when the Task's Approval mode changed. $mode is its name.
timeline-notice-approval-mode = Approval mode changed to { $mode }.
# The history's line when the Task's model changed. $model is its name.
timeline-notice-model = Model changed to { $model }.
# The history's line when the Task's thinking level changed. $level is its name.
timeline-notice-thinking-level = Thinking level changed to { $level }.
# The history's line when the Task's Access level changed. $access is its name.
timeline-notice-access-level = Access level changed to { $access }.
# The history's line when a Folder was attached read and write. $path is the Folder's path.
timeline-notice-folder-attached = Attached the Folder { $path }.
# The history's line when a Folder was attached read only. $path is the Folder's path.
timeline-notice-folder-attached-read-only = Attached the Folder { $path }, read only.
# The history's line when a Folder was made read only. $path is the Folder's path.
timeline-notice-folder-made-read-only = Made the Folder { $path } read only.
# The history's line when a Folder was made read and write. $path is the Folder's path.
timeline-notice-folder-made-read-write = Made the Folder { $path } read and write.
# The history's line when a Folder was detached. $path is the Folder's path.
timeline-notice-folder-detached = Detached the Folder { $path }.
# The history's line when the Task was archived.
timeline-notice-archived = Archived.
# The history's line when the Task came back from the archive.
timeline-notice-unarchived = Brought back from the archive.
# The history's line when the user stopped a turn.
timeline-notice-stopped = Stopped.
