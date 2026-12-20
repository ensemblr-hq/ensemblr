## Messages agents left for the user when no Concierge could take them: the sidebar's bell and its list.

# The list's heading, and the bell's name for assistive tools.
notifications-title = エージェントからのメッセージ

# The bell's tooltip. $count is how many messages are unread.
notifications-unread = { $count ->
   *[other] ('other', 'エージェントからの未読メッセージが { $count } 件あります')
}

# What a message shows when its Workspace was removed since it arrived.
notifications-workspace-gone = すでに存在しないワークスペース

# A row's tooltip: opening it shows the sender's Workspace and clears the message.
notifications-open = ワークスペースを開き、このメッセージを消去します

# What the list says when a message was opened but the daemon couldn't clear it; it stays listed.
notifications-offline = デーモンに接続できないため、メッセージを消去できませんでした。一覧に残ります。

# Why a message was written: the agent needs the user to decide.
notifications-reason-need-decision = 判断が必要です

# Why a message was written: the agent can't go on.
notifications-reason-blocked = 作業が止まっています

# Why a message was written: the agent thinks its instructions are wrong.
notifications-reason-brief-wrong = 指示が誤っているようです

# Why a message was written: a progress update.
notifications-reason-progress = 進捗の報告

# Why a message was written: the agent finished.
notifications-reason-done = 完了しました
