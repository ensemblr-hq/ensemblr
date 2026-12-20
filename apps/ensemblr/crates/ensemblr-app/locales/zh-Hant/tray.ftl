## The tray: its tooltip, the close-window and quit notices, the Stop all question and the needs-you notification.

# The tray's tooltip while Workspaces wait for the user. $count is how many.
tray-waiting = 有 { $count } 個工作區需要你處理

# A notice's summary when the first closed window leaves the app running. $app is the app's name.
tray-still-running = { $app } 仍在執行
# That notice's body when no agent runs.
tray-still-running-none = 可從系統匣再次開啟。
# That notice's body while agents run. $count is how many.
tray-still-running-agents = 有 { $count } 個代理程式仍在作業。可從系統匣再次開啟應用程式。

# A notice's summary after Quit while Sessions run. $app is the app's name.
tray-quit = { $app } 已結束
# That notice's body. $count is how many agents keep working.
tray-quit-agents = 有 { $count } 個代理程式仍在作業。背景服務程式會讓它們繼續執行。

# What a notification says under a Workspace's name when an agent waits for approval.
tray-needs-you-approval = 有代理程式需要你核准
# What a notification says when an agent has a question.
tray-needs-you-question = 有代理程式想問你問題
# What a notification says when a script waits for a password.
tray-needs-you-password = 有指令碼正在等候密碼
# What a notification says when a plan is ready for review.
tray-needs-you-plan = 有代理程式的計畫等候你審查

# The question before Stop all agents and quit when only the daemon runs.
tray-stop-all-title-none = 要停止背景服務程式並結束嗎？
# The question before Stop all agents and quit. $count is how many Sessions run.
tray-stop-all-title = 要停止 { $count } 個工作階段並結束嗎？
# What that question says under its title.
tray-stop-all-body = 此裝置上的代理程式會中斷作業，背景服務程式也會停止。其他裝置上的代理程式會繼續作業。
# The button that stops them; keep it short.
tray-stop-all-ok = 停止並結束

# What a notification on the lock screen says when an agent has an update; it names no Workspace or Session.
tray-agent-update = 代理程式有新進度。
# A desktop notification's default action, as a server that shows actions labels it.
tray-notification-open = 開啟

# What a notification says when an agent left the user a message no Concierge could take.
tray-needs-you-notification = 有代理為你留下一則訊息
