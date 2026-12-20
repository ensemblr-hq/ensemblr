## The tray: its tooltip, the close-window and quit notices, the Stop all question and the needs-you notification.

# The tray's tooltip while Workspaces wait for the user. $count is how many.
tray-waiting = 有 { $count } 个工作区需要你处理

# A notice's summary when the first closed window leaves the app running. $app is the app's name.
tray-still-running = { $app } 仍在运行
# That notice's body when no agent runs.
tray-still-running-none = 应用仍在系统托盘中，可从那里打开。
# That notice's body while agents run. $count is how many.
tray-still-running-agents = 有 { $count } 个智能体继续工作。可从系统托盘重新打开应用。

# A notice's summary after Quit while Sessions run. $app is the app's name.
tray-quit = { $app } 已退出
# That notice's body. $count is how many agents keep working.
tray-quit-agents = 有 { $count } 个智能体将在守护进程中继续工作。

# What a notification says under a Workspace's name when an agent waits for approval.
tray-needs-you-approval = 有智能体需要你批准
# What a notification says when an agent has a question.
tray-needs-you-question = 有智能体想向你提问
# What a notification says when a script waits for a password.
tray-needs-you-password = 有脚本正在等待密码
# What a notification says when a plan is ready for review.
tray-needs-you-plan = 有智能体的计划等待你审查

# The question before Stop all agents and quit when only the daemon runs.
tray-stop-all-title-none = 停止守护进程并退出？
# The question before Stop all agents and quit. $count is how many Sessions run.
tray-stop-all-title = 停止 { $count } 个会话并退出？
# What that question says under its title.
tray-stop-all-body = 本机的所有智能体都将在当前轮次中途停止，守护进程也将停止。其他计算机上的智能体会继续运行。
# The button that stops them; keep it short.
tray-stop-all-ok = 停止并退出

# What a notification on the lock screen says when an agent has an update; it names no Workspace or Session.
tray-agent-update = 有智能体发来了更新。
# A desktop notification's default action, as a server that shows actions labels it.
tray-notification-open = 打开

# What a notification says when an agent left the user a message no Concierge could take.
tray-needs-you-notification = 有代理给你留了一条消息
