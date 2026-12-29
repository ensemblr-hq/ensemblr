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

# The title when an automation can't run. $automation is its name, $repository the repository's.
notifications-automation-cant-run = { $automation } 无法在 { $repository } 中运行

# The title when an automation starts to fail.
notifications-automation-failing = { $automation } 在 { $repository } 中运行失败

# Under that title.
notifications-automation-failing-body = 最近一次运行失败。

# The body when git couldn't fetch, so nothing of a repository runs.
notifications-automation-fetch-failed-body = 无法从 git 远程仓库获取最新设置。获取成功之前，不会启动任何新工作。

# The title when a merged automation can be turned on.
notifications-automation-ready = { $automation } 可以在 { $repository } 中开启了

# Under that title.
notifications-automation-ready-body = 它的分支已合并。

# The title when several automations can't run for one reason.
notifications-automation-cant-run-many = { $count ->
   *[other] { $count } 个自动化无法运行
}

# The title when several automations of one repository start to fail.
notifications-automation-failing-many = { $count ->
   *[other] { $count } 个自动化在 { $repository } 中运行失败
}

# Under that title.
notifications-automation-failing-many-body = 它们最近一次运行都失败了。

# The title when several automations of one repository can be turned on.
notifications-automation-ready-many = { $count ->
   *[other] { $count } 个自动化可以在 { $repository } 中开启了
}

# Under that title.
notifications-automation-ready-many-body = 它们的分支已合并。

# On a lock screen, with no names.
notifications-automation-cant-run-private = 有一个自动化无法运行

# On a lock screen, with no names.
notifications-automation-failing-private = 有一个自动化运行失败

# On a lock screen, with no names.
notifications-automation-ready-private = 有一个自动化可以开启了

# The button on the toast, which opens the repository's automations.
notifications-automation-review = 查看
