## Messages agents left for the user when no Concierge could take them: the sidebar's bell and its list.

# The list's heading, and the bell's name for assistive tools.
notifications-title = 代理的消息

# The bell's tooltip. $count is how many messages are unread.
notifications-unread = { $count ->
   *[other] ('other', '来自代理的未读消息：{ $count } 条')
}

# What a message shows when its Workspace was removed since it arrived.
notifications-workspace-gone = 已不存在的工作区

# A row's tooltip: opening it shows the sender's Workspace and clears the message.
notifications-open = 打开该工作区并清除此消息

# What the list says when a message was opened but the daemon couldn't clear it; it stays listed.
notifications-offline = 守护进程无法连接，未能清除该消息。它仍保留在列表中。

# Why a message was written: the agent needs the user to decide.
notifications-reason-need-decision = 需要你做决定

# Why a message was written: the agent can't go on.
notifications-reason-blocked = 已被阻塞

# Why a message was written: the agent thinks its instructions are wrong.
notifications-reason-brief-wrong = 任务说明似乎有误

# Why a message was written: a progress update.
notifications-reason-progress = 进度更新

# Why a message was written: the agent finished.
notifications-reason-done = 已完成
