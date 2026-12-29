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

# The title when an automation can't run. $automation is its name, $repository the repository's.
notifications-automation-cant-run = { $repository } で { $automation } を実行できません

# The title when an automation starts to fail.
notifications-automation-failing = { $repository } で { $automation } が失敗しています

# Under that title.
notifications-automation-failing-body = 最新の実行が失敗しました。

# The body when git couldn't fetch, so nothing of a repository runs.
notifications-automation-fetch-failed-body = git リモートから最新の設定を取得できませんでした。取得できるまで、新しい作業は開始されません。

# The title when a merged automation can be turned on.
notifications-automation-ready = { $repository } で { $automation } をオンにできます

# Under that title.
notifications-automation-ready-body = ブランチがマージされました。

# The title when several automations can't run for one reason.
notifications-automation-cant-run-many = { $count ->
   *[other] { $count } 件のオートメーションを実行できません
}

# The title when several automations of one repository start to fail.
notifications-automation-failing-many = { $count ->
   *[other] { $repository } で { $count } 件のオートメーションが失敗しています
}

# Under that title.
notifications-automation-failing-many-body = 最新の実行がそれぞれ失敗しました。

# The title when several automations of one repository can be turned on.
notifications-automation-ready-many = { $count ->
   *[other] { $repository } で { $count } 件のオートメーションをオンにできます
}

# Under that title.
notifications-automation-ready-many-body = ブランチがマージされました。

# On a lock screen, with no names.
notifications-automation-cant-run-private = 実行できないオートメーションがあります

# On a lock screen, with no names.
notifications-automation-failing-private = 失敗しているオートメーションがあります

# On a lock screen, with no names.
notifications-automation-ready-private = オンにできるオートメーションがあります

# The button on the toast, which opens the repository's automations.
notifications-automation-review = 確認
