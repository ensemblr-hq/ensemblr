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
