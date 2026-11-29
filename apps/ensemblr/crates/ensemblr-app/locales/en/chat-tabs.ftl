## The chat tab strip: tab labels, menus, the tooltip, and each Session's notification.

# A draft tab's label, and a Session's label before it has a name; keep it short.
chat-tabs-new-chat = New chat
# The strip's new tab button.
chat-tabs-new-tab = New Chat tab
# A tab's close button.
chat-tabs-close = Close tab
# A working sub-agent's tab menu says this beside its Close row, which can't be picked until the sub-agent is idle.
chat-tabs-close-working = Working
# A tab's menu: rename.
chat-tabs-rename = Rename…
# The strip's accessible name.
chat-tabs-strip = Chat tabs
# The rename field's placeholder.
chat-tabs-rename-placeholder = Tab name
# The Closed tabs button's tooltip.
chat-tabs-closed-tabs = Closed tabs

# A preview tab's accessible name. $name is its file.
chat-tabs-preview = { $name }, preview
# A preview tab's tooltip, after its file on the first line. $path is the file.
chat-tabs-preview-tip =
    { $path }
    Preview: the next file opened takes its place. Double-click to keep it.

# The overflow menu's button; keep it short. $count is how many tabs it holds.
chat-tabs-more = { $count } more
# What a screen reader calls the overflow button. $more is its label, $marks what the hidden chats carry.
chat-tabs-more-name = { $more }. In the chats not shown: { $marks }

# A tab's tooltip while a Continue at reset is armed. $said is what failed, $continues when it sends.
chat-tabs-armed-line = { $said } · { $continues }
# A share of the context window, in a tab's tooltip. $percent is a whole percent.
chat-tabs-context = { $percent }% context
# An unread tab's accessible name. $label is the tab's label.
chat-tabs-unread = { $label }, unread

# A notice after a tab closed with messages still queued. $count is how many.
chat-tabs-dropped = { $count ->
    [one] The tab closed, and its queued message went with it.
   *[other] The tab closed, and its { $count } queued messages went with it.
}

# A Session's notification body. $workspace is the Workspace's name.
chat-tabs-finished = Finished in { $workspace }
# A Session's notification body when it asks a question.
chat-tabs-question = Has a question for you in { $workspace }
# A Session's notification body when it waits for an approval.
chat-tabs-approval = Needs your approval in { $workspace }
# A Session's notification body when its turn failed. $phrase says what failed.
chat-tabs-failed = { $phrase } in { $workspace }
# A Session's notification body when its Harness went silent during a turn.
chat-tabs-not-responding = Not responding in { $workspace }

# The title of the confirmation before closing a tab.
chat-tabs-close-question = Close this tab?
# The confirmation's button.
chat-tabs-close-anyway = Close tab
# What closing a tab loses, under the question: a running turn.
chat-tabs-loss-turn = The agent is still working. Closing stops its Session.
# What closing a tab loses: queued messages. $count is how many.
chat-tabs-loss-queued = { $count ->
    [one] Its queued message goes with it.
   *[other] Its { $count } queued messages go with it.
}
# What closing a tab loses: a message being written.
chat-tabs-loss-text = The message you were writing goes with it.

# A Session branch's tab until its summary lands.
chat-tabs-branching = Branching…
