## The tray: its tooltip, the close-window and quit notices, the Stop all question and the needs-you notification.

# The tray's tooltip while Workspaces wait for the user. $count is how many.
tray-waiting = { $count ->
   *[other] { $count }件のワークスペースが対応を待っています
}

# A notice's summary when the first closed window leaves the app running. $app is the app's name.
tray-still-running = { $app } は実行中です
# That notice's body when no agent runs.
tray-still-running-none = トレイに残っています。トレイから開けます。
# That notice's body while agents run. $count is how many.
tray-still-running-agents = { $count ->
   *[other] { $count }個のエージェントが作業を続けています。トレイからもう一度開けます。
}

# A notice's summary after Quit while Sessions run. $app is the app's name.
tray-quit = { $app } を終了しました
# That notice's body. $count is how many agents keep working.
tray-quit-agents = { $count ->
   *[other] { $count }個のエージェントが作業を続けています。デーモンがエージェントを動かし続けます。
}

# What a notification says under a Workspace's name when an agent waits for approval.
tray-needs-you-approval = エージェントが承認を待っています
# What a notification says when an agent has a question.
tray-needs-you-question = エージェントから質問があります
# What a notification says when a script waits for a password.
tray-needs-you-password = スクリプトがパスワードを待っています
# What a notification says when a plan is ready for review.
tray-needs-you-plan = エージェントのプランがレビュー待ちです

# The question before Stop all agents and quit when only the daemon runs.
tray-stop-all-title-none = デーモンを停止して終了しますか？
# The question before Stop all agents and quit. $count is how many Sessions run.
tray-stop-all-title = { $count ->
   *[other] { $count }件のセッションを停止して終了しますか？
}
# What that question says under its title.
tray-stop-all-body = このマシン上のすべてのエージェントがターン途中で停止し、デーモンも停止します。他のマシンのエージェントは動き続けます。
# The button that stops them; keep it short.
tray-stop-all-ok = 停止して終了

# What a notification on the lock screen says when an agent has an update; it names no Workspace or Session.
tray-agent-update = エージェントから更新があります。
# A desktop notification's default action, as a server that shows actions labels it.
tray-notification-open = 開く

# What a notification says when an agent left the user a message no Concierge could take.
tray-needs-you-notification = エージェントからメッセージがあります
