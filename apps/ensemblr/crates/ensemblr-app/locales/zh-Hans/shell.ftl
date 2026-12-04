## The shell's words: the title band, History, the empty and error states (phase 7, Builder A).

# The product's name, beside its mark when nothing else is named.
# Same as English.
shell-product = Ensemblr
# What the breadcrumb calls a view that isn't one Workspace. Case: workspace.
shell-view-workspace = 工作区
# What the breadcrumb calls a view that isn't one Workspace. Case: board.
shell-view-board = 看板
# What the breadcrumb calls a view that isn't one Workspace. Case: history.
shell-view-history = 历史记录
# What the breadcrumb calls a view that isn't one Workspace. Case: linear.
# Same as English.
shell-view-linear = Linear
# What the breadcrumb calls a view that isn't one Workspace. Case: cutover.
shell-view-cutover = 核对
# What the breadcrumb calls a view that isn't one Workspace. Case: settings.
shell-view-settings = 设置
# What the breadcrumb calls a view that isn't one Workspace. Case: onboarding.
shell-view-onboarding = 设置向导
# A disabled command's tooltip: what it is, and why it can't run now.
shell-disabled = { $label }：{ $reason }
# The Linux title band's menu button.
shell-main-menu = 菜单
# The welcome screen's line under the wordmark, with no Project yet.
shell-welcome-first = 同时运行多个编程智能体，每个都在自己的工作树中工作。
# The line with Projects but no Workspace shown.
shell-welcome-again = 在侧栏中选择工作区，或添加其他项目。
# The failure's action: connect again now.
shell-retry = 重试
# The centre when the daemon can't be reached; the app keeps trying.
shell-unreachable = 无法连接 Ensemblr 守护进程。
# Unreachable next.
shell-unreachable-next = Ensemblr 会继续重试。状态持续不变时，重试间隔会逐渐延长。
# The button that copies the path a refusal shows, and what it says once it has.
shell-copy-path = 复制路径
# Path copied.
shell-path-copied = 已复制。
# Said once a command is copied.
shell-copied = 已复制
# The local history couldn't be opened: what the screen says.
shell-history-unreadable = Ensemblr 无法打开本地历史记录。
# History unreadable next.
shell-history-unreadable-next = 数据库文件已损坏或无法读取。请在恢复帮助中找到该文件，将其移到别处后重试。Ensemblr 将新建空的历史记录，仓库和工作树将保留原样。
# Shows the database file in the file manager.
shell-recovery-help = 恢复帮助
# The disclosure over the log's last lines.
shell-details = 详情
# Hide details.
shell-hide-details = 隐藏详情
# The buttons beside Retry when the daemon left a log: open it, and copy what the screen says with the log's end, to paste in a report.
shell-open-log = 打开日志
# Copy diagnostics.
shell-copy-diagnostics = 复制诊断信息
# Diagnostics copied.
shell-diagnostics-copied = 已复制。
# The no-daemon screen as text: what it says, the log's path and end.
shell-diagnostics = 日志：{ $display }
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-reason = 错误：{ $why }。请修复后重试。
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-forbidden-place-next = 退出 Ensemblr，将 { $dirs } 设为独立文件夹或取消设置，然后重新打开 Ensemblr。
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-places-next = 确认已设置 HOME，且 { $dirs } 为绝对路径。然后退出并重新打开 Ensemblr。
# The centre when the daemon speaks another protocol version.
shell-incompatible = 正在运行的守护进程来自其他版本的 Ensemblr。
# Incompatible next.
shell-incompatible-next = 在终端中运行以下命令停止进程，然后重试。Ensemblr 将启动版本匹配的守护进程。
# The command that stops it. The app can't ask it to stop: it refuses this version's handshake.
# Same as English.
shell-stop-old-daemon = pkill -x ensemblr-daemon
# An archived Workspace's changes when it changed nothing.
shell-no-changes = 没有变更
# The button that widens History back to every Project.
shell-every-project = 显示所有项目
# History with nothing archived.
shell-nothing-archived = 暂无归档
# Nothing archived line.
shell-nothing-archived-line = 工作区归档后会保留其分支和工作内容，可在此恢复。
shell-lock = 锁定以防批量删除
shell-unlock = 解锁
shell-locked-no-tick = 已锁定，不会被批量删除。解锁后即可选择。
# The box over History's rows, with none ticked.
shell-select-all = 全选
# The same box once some are ticked.
shell-selected = 已选择 { $count } 个
# The button that deletes the ticked Workspaces, after asking.
shell-delete-selected = 删除 { $count } 个
# Its dialog's title, for more than one; one alone asks as its row's Delete does.
shell-delete-many-title = 删除 { $count } 个工作区？
# Its body.
shell-delete-many-body = 归档的工作内容、工作树及这些工作区创建的分支都将永久删除。

# The right panel's tab for the agents; keep it short.
shell-right-panel-tab-agents = 智能体
# The right panel's tab for every file in the Workspace; keep it short.
shell-right-panel-tab-all-files = 所有文件
# The right panel's tab for the changes; keep it short.
shell-right-panel-tab-changes = 变更
# The right panel's tab for the pull request's checks; keep it short.
shell-right-panel-tab-checks = 检查
# The dock's tab that runs the setup script; keep it short.
shell-dock-tab-setup = 初始化
# The dock's tab that runs the run script; keep it short.
shell-dock-tab-run = 运行
# The dock's tab for a terminal; keep it short.
shell-dock-tab-terminal = 终端

# Why the daemon is down, in the no-daemon screen: it is the generic next step.
shell-down-log-says = 请查看日志了解原因，修复后重试。
# The no-daemon screen's headline when the daemon stopped as it started.
shell-down-stopped = Ensemblr 守护进程刚启动就停止了。
# What to do when Ensemblr couldn't run the daemon at all.
shell-down-not-run = Ensemblr 无法运行守护进程。请确认已安装后重试。
# The no-daemon screen's headline when the daemon refused the folder it was given.
shell-down-forbidden-place = 守护进程无法使用此文件夹。该文件夹属于其他 Ensemblr 渠道、Ensemblr 0.2 或 Concierge。
# The no-daemon screen's headline when something else sits where the daemon's socket goes.
shell-down-socket-occupied = 守护进程的套接字路径被其他文件占用。
# What to do when something else sits where the daemon's socket goes.
shell-down-socket-occupied-next = 将其移走或删除后重试。
# The no-daemon screen's headline when the daemon couldn't listen on its socket.
shell-down-listen = 守护进程无法监听套接字。
# The no-daemon screen's headline when the daemon couldn't prepare one of its folders.
shell-down-directory = 守护进程无法准备所需的一个文件夹。
# What to do when the daemon couldn't prepare one of its folders.
shell-down-directory-next = 请查看日志中的文件夹和错误详情，修复后重试。
# The no-daemon screen's headline when the daemon couldn't start watching files.
shell-down-watch = 守护进程无法启动文件监视。
# The no-daemon screen's headline when the daemon couldn't read an environment variable.
shell-down-environment = 守护进程无法读取其中一个环境变量。
# What to do when the daemon couldn't read an environment variable.
shell-down-environment-next = 日志中列出了该变量。请改正或取消设置，然后退出并重新打开 Ensemblr。
# The no-daemon screen's headline when the daemon couldn't work out where to keep its files.
shell-down-places = 守护进程无法确定文件存放位置。

# A Workspace with no changes against its Base branch, in the title band.
shell-changes-none = 暂无变更
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-files = { $files } 个文件
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added = +{ $added } · { $files } 个文件
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-removed = −{ $removed } · { $files } 个文件
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added-removed = +{ $added } −{ $removed } · { $files } 个文件
# History's title line: how many Workspaces are archived.
shell-archived = { $count } 个已归档的工作区
# History's title line narrowed to one Project.
shell-archived-in = { $project } 中有 { $count } 个已归档的工作区
