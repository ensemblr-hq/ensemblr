## The composer: placeholders, the send key hint, the tray, the queue, the popups, the model picker and the context gauge.

# The empty field, in a draft tab and a Session's alike.
# $forge is github, gitlab or other; the field names the Project's own request kind.
chat-composer-placeholder = { $forge ->
    [github] Message the agent. @ for files or chats, # for issues or pull requests, / for commands, ! for a shell
    [gitlab] Message the agent. @ for files or chats, # for issues or merge requests, / for commands, ! for a shell
   *[other] Message the agent. @ for files or chats, # for issues or pull or merge requests, / for commands, ! for a shell
}

# The line in the box while the draft is a `!` shell command.
chat-composer-shell-cue = Runs in a new terminal in the Dock. The agent watches it.

# Send's tooltip while the draft is a `!` shell command.
chat-composer-run-in-dock = Run in the Dock

# Send with a `!` and no command after it.
chat-composer-shell-empty = Type a command after the !, then send.

# The composer's accessible name.
chat-composer-field = Message

# The Send button.
chat-composer-send = Send

# The Stop button.
chat-composer-stop = Stop

# Stop's tooltip.
chat-composer-stop-tooltip = Stop the turn

# The attach button's tooltip.
chat-composer-attach = Attach files

# A tray item's remove button.
chat-composer-remove = Remove

# An attachment chip's tooltip while the daemon stores it.
chat-composer-still-attaching = Opens once it's attached

# The opened tray's way back to two rows.
chat-composer-fewer-attachments = Show fewer

# The tooltip on the problem strip's close button.
chat-composer-dismiss = Dismiss

# A token's mark while the daemon stores it.
chat-composer-storing = Attaching…

# The `#` popup with no tracker (Linear, GitHub or GitLab) to ask.
chat-composer-no-tracker = No issue tracker connected

# The `#` popup when no issue or pull request matches.
chat-composer-no-issues = No issues or pull or merge requests match

# The `#` popup while the daemon looks for issues and pull requests.
chat-composer-listing-issues = Looking for issues and pull or merge requests…

# The `/` popup when what was typed matches none.
chat-composer-no-commands = No slash commands match

# The `/` popup when the agent listed none to match.
chat-composer-none-listed = This agent hasn't listed any slash commands

# The `/` popup while the daemon looks up the agent's commands.
chat-composer-listing-commands = Looking for slash commands…

# The `@` popup with nothing to list.
chat-composer-no-files = No files match

# The `@` popup when the search failed.
chat-composer-search-failed = Couldn't search the files

# The `@` popup while the index is still being built and nothing matched yet.
chat-composer-indexing-none = Indexing the files: none match yet

# The `@` popup while the index is still being built.
chat-composer-indexing = Still indexing: more files may match

# The `@` popup past the index's cap.
chat-composer-capped = Only part of this worktree is indexed

# Why something couldn't go to the daemon.
chat-composer-not-connected = Not connected to the daemon, so nothing was sent.

# Send while an attachment is still on its way.
chat-composer-still-storing = Wait for the attachments to finish, then send.

# A file on this computer that couldn't be read to send to another one.
chat-composer-unreadable = Couldn't read that file to send it.

# A folder dropped on a chat whose Workspace is on another computer.
chat-composer-folder-remote = A folder on this computer can't go to a Workspace on another one. Attach files, or pick a folder on that computer.

# A pasted picture that couldn't be kept.
chat-composer-picture-unkept = Couldn't keep the pasted picture.
# An attachment refused while its Workspace moves to another Environment.
chat-composer-switching = Nothing can be attached while the Workspace switches Environment. Try again once it has.

# Edit on a queued message that has already left the queue.
chat-composer-queued-gone = This message has already left the queue. Your draft is unchanged.

# A message refused because the Workspace blocks follow-ups.
chat-composer-blocked = A turn is running and follow-ups wait for it to end. Send again then, or use Send now.

# Retry or Edit prompt on a turn whose prompt the window no longer holds.
chat-composer-prompt-gone = That turn's prompt isn't loaded. Scroll up to it and try again.

# The Continue recovery button label.
chat-composer-continue = Continue

# The strip's word on a queue a stop or a failure held.
chat-composer-parked = Held: the turn stopped. Resume sends them in order.

# Resume.
chat-composer-resume = Resume

# A queued message's buttons.
chat-composer-edit-queued = Edit

# Send a queued message at once, out of its turn.
chat-composer-send-queued-now = Send now

# A queued message's grip.
chat-composer-drag-queued = Drag to reorder

# The model picker's button when the tab runs on the Harness's default.
chat-composer-default-model = Default model

# The model picker's accessible name.
chat-composer-pick-model = Choose model

# The catalogue not there yet.
chat-composer-no-models = Models load once the daemon answers

# The gauge's popover title.
chat-composer-context = Context window

# The gauge of a window that was never measured.
chat-composer-not-measured = Not measured yet

# Before an empty chat's suggested summaries of the Workspace's earlier chats.
chat-composer-earlier-chats = Earlier chats

# An attachment chip's tooltip: what a click on it opens. $name is the attachment.
chat-composer-open-attachment = Open { $name }
# A folder chip's tooltip: a click shows it in the file manager.
chat-composer-reveal-attachment = Show { $name } in the file manager
# A Linear issue chip's tooltip: a click opens it in the Issues view.
chat-composer-open-in-linear = Open { $name } in Linear
# A GitHub or GitLab issue, pull request or merge request chip's tooltip.
chat-composer-open-in-browser = Open { $name } in the browser
# A Session chip's tooltip: a click brings its tab to the front.
chat-composer-show-chat = Go to { $name }
# A terminal chip's tooltip: a click shows it in the Dock.
chat-composer-show-terminal = Show { $name } in the Dock
# The tray's count of the cards past its two rows; keep it short.
chat-composer-more-attachments = +{ $count } more

# A `#` row's tag for an issue that is closed. $forge is github, gitlab or other; GitHub and GitLab are product names.
chat-composer-issue-closed-tag = { $forge ->
    [github] Closed GitHub issue
    [gitlab] Closed GitLab issue
   *[other] Closed issue
}
# A `#` row's tag for a Linear issue when its organization has no name; Linear is a product name.
chat-composer-linear = Linear
# A `#` row's tag for a Linear issue: its organization, a dot and its state as its team names it.
chat-composer-linear-tag = { $organization } · { $state }
# A `#` row's tag for a pull request (GitHub) or merge request (GitLab), which says its state in words as its mark does in shape. $forge is github, gitlab or other.
chat-composer-pull-request = { $forge ->
    [gitlab] Merge request
   *[other] Pull request
}
# A `#` row's tag for a draft pull or merge request. $forge is github, gitlab or other.
chat-composer-pull-request-draft = { $forge ->
    [gitlab] Draft merge request
   *[other] Draft pull request
}
# A `#` row's tag for a merged pull or merge request. $forge is github, gitlab or other.
chat-composer-pull-request-merged = { $forge ->
    [gitlab] Merged merge request
   *[other] Merged pull request
}
# A `#` row's tag for a closed pull or merge request. $forge is github, gitlab or other.
chat-composer-pull-request-closed = { $forge ->
    [gitlab] Closed merge request
   *[other] Closed pull request
}
# An `@` row's tag for another Session: what it is in its delegation tree, and whether its tab is closed.
chat-composer-tag-chat = Chat
chat-composer-tag-chat-closed = Closed chat
chat-composer-tag-manager = Manager
chat-composer-tag-manager-closed = Closed Manager
chat-composer-tag-leaf = Leaf
chat-composer-tag-leaf-closed = Closed Leaf

# The queue's strip, over its messages. $count is how many.
chat-composer-queued = { $count ->
    [one] { $count } queued message
   *[other] { $count } queued messages
}
# Why another Harness's model is disabled once a Session has sent. $model is the model.
chat-composer-other-harness = Start a new chat to use { $model }

# A thinking level's name.
chat-composer-level-low = Low
chat-composer-level-medium = Medium
chat-composer-level-high = High
chat-composer-level-xhigh = Extra high
chat-composer-level-max = Max

# The send key's hint when Enter sends.
chat-composer-send-hint-enter = ↵ send · ⇧↵ new line
# The send key's hint when the secondary key sends. $key is the key glyph, ⌘↵ or Ctrl+↵.
chat-composer-send-hint-mod-enter = { $key } send · ↵ new line

# Send's tooltip when a plain click starts a turn.
chat-composer-send-does-start = Send
# Send's tooltip when a plain click steers the running turn.
chat-composer-send-does-steer = Send into the running turn. Queue with ⌥↵
# Send's tooltip when a plain click queues the message.
chat-composer-send-does-queue = Queue for after this turn. Send now with ⌘⇧↵
# Send's tooltip when follow-ups wait for the turn.
chat-composer-send-does-refuse = Follow-ups wait for the turn to end. Send now with ⌘⇧↵

# Tokens used of the window's, in the gauge's popover. $used and $window are formatted counts.
chat-composer-tokens = { $used } of { $window }
# The share used, as the gauge's button shows it; keep it short.
chat-composer-percent = { $percent }%
# The share used, in the gauge's popover.
chat-composer-percent-used = { $percent }% used
# The gauge's tooltip and accessible name when the window was never measured.
chat-composer-gauge-unmeasured = Context window: Not measured yet
# The gauge's tooltip and accessible name. $percent is the share used.
chat-composer-gauge = Context window: { $percent }% used
# A suggested summary's tooltip. $title is its whole title, $ago how old it is.
chat-composer-attach-summary = Attach the summary of “{ $title }”, saved { $ago }

# Send's tooltip. $does is what a click does, $hint the key hint.
chat-composer-send-tip = { $does } · { $hint }
# A problem strip's sentence with the Harness's reason after it. $sentence has no final full stop.
chat-composer-with-reason = { $sentence }: { $reason }
chat-composer-open-in-kaneo = Open { $name } in Kaneo
# A GitHub or GitLab issue chip's tooltip when the Issues view opens it.
chat-composer-open-in-issues = Open { $name } in the Issues view
