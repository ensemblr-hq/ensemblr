## Messages agents left for the user when no Concierge could take them: the sidebar's bell and its list.

# The list's heading, and the bell's name for assistive tools.
notifications-title = 代理的訊息

# The bell's tooltip. $count is how many messages are unread.
notifications-unread = { $count ->
   *[other] ('other', '來自代理的未讀訊息：{ $count } 則')
}

# What a message shows when its Workspace was removed since it arrived.
notifications-workspace-gone = 已不存在的工作區

# A row's tooltip: opening it shows the sender's Workspace and clears the message.
notifications-open = 開啟該工作區並清除此訊息

# What the list says when a message was opened but the daemon couldn't clear it; it stays listed.
notifications-offline = 無法連線至常駐程式，因此未能清除該訊息。它會繼續留在清單中。

# Why a message was written: the agent needs the user to decide.
notifications-reason-need-decision = 需要你做決定

# Why a message was written: the agent can't go on.
notifications-reason-blocked = 已被阻擋

# Why a message was written: the agent thinks its instructions are wrong.
notifications-reason-brief-wrong = 任務說明似乎有誤

# Why a message was written: a progress update.
notifications-reason-progress = 進度更新

# Why a message was written: the agent finished.
notifications-reason-done = 已完成

# The title when an automation can't run. $automation is its name, $repository the repository's.
notifications-automation-cant-run = { $automation } 無法在 { $repository } 中執行

# The title when an automation starts to fail.
notifications-automation-failing = { $automation } 在 { $repository } 中執行失敗

# Under that title.
notifications-automation-failing-body = 最近一次執行失敗。

# The body when git couldn't fetch, so nothing of a repository runs.
notifications-automation-fetch-failed-body = 無法從 git 遠端取得最新設定。取得成功之前，不會啟動任何新工作。

# The title when a merged automation can be turned on.
notifications-automation-ready = { $automation } 可以在 { $repository } 中開啟了

# Under that title.
notifications-automation-ready-body = 它的分支已合併。

# The title when several automations can't run for one reason.
notifications-automation-cant-run-many = { $count ->
   *[other] { $count } 個自動化無法執行
}

# The title when several automations of one repository start to fail.
notifications-automation-failing-many = { $count ->
   *[other] { $count } 個自動化在 { $repository } 中執行失敗
}

# Under that title.
notifications-automation-failing-many-body = 它們最近一次執行都失敗了。

# The title when several automations of one repository can be turned on.
notifications-automation-ready-many = { $count ->
   *[other] { $count } 個自動化可以在 { $repository } 中開啟了
}

# Under that title.
notifications-automation-ready-many-body = 它們的分支已合併。

# On a lock screen, with no names.
notifications-automation-cant-run-private = 有一個自動化無法執行

# On a lock screen, with no names.
notifications-automation-failing-private = 有一個自動化執行失敗

# On a lock screen, with no names.
notifications-automation-ready-private = 有一個自動化可以開啟了

# The button on the toast, which opens the repository's automations.
notifications-automation-review = 檢視
