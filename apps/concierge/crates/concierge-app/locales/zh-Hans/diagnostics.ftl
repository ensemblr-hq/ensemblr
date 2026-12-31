## Settings > Diagnostics: the daemon, the agents, this machine, storage and logs.

# Line under the pane's top, beside the Refresh button.
diagnostics-intro = Concierge、智能体程序及此计算机的当前状态。

# Button that reads the diagnostics again; keep it short.
diagnostics-refresh = 刷新

# Alert when the diagnostics couldn't be read. { $reason } is why.
diagnostics-read-failed = 无法读取诊断信息：{ $reason }

# Row label: the daemon (the background service) and, in Logs, where its log goes.
diagnostics-row-daemon = 守护进程

# Row label: a version number.
diagnostics-row-version = 版本

# Row label: how long the daemon has run.
diagnostics-row-running-for = 运行时长

# Row label: the daemon's process.
diagnostics-row-process = 进程

# Row value: the daemon's process id. { $pid } is the number.
# Same as English.
diagnostics-process-pid = pid { $pid }

# Row label: the daemon's socket path.
diagnostics-row-socket = 套接字

# Button that restarts the daemon's service; keep it short.
diagnostics-restart-service = 重启服务

# Button that cancels a restart waiting for working Tasks; keep it short.
diagnostics-cancel = 取消

# Note above the command that restarts the daemon from a terminal; it ends in a colon because the command follows.
diagnostics-restart-note = 会等待正在运行的任务完成，效果与在终端执行以下命令相同：

# Row label: the program a Harness runs.
diagnostics-row-program = 程序

# Row label: whether a Harness is signed in.
diagnostics-row-signed-in = 已登录

# Row label: a sign-in the daemon started.
diagnostics-row-sign-in = 登录

# Status word when Claude Code isn't found; one or two words.
diagnostics-not-found = 未找到

# Reason under "Not found" for Claude Code. "claude" is the program's name.
diagnostics-not-found-reason = 请安装 Claude Code，或将 claude 加入 PATH。

# Row label: the sandbox that confines Tasks.
diagnostics-row-sandbox = 沙箱

# Row label: the Wayland layer shell (Linux only).
diagnostics-row-layer-shell = Layer Shell

# Row label: the display server, Wayland or X11 (Linux only).
diagnostics-row-display-server = 显示服务器

# Row label for the global hotkey on macOS.
diagnostics-row-hotkey-macos = 全局快捷键

# Row label for the global hotkey on Linux: the GlobalShortcuts portal.
diagnostics-row-hotkey-linux = GlobalShortcuts 门户

# Section title: what this computer supports.
diagnostics-section-machine = 此计算机

# Section title: the login shell's environment.
diagnostics-section-environment = 环境

# Line under the Environment title.
diagnostics-environment-line = 所有智能体都使用登录 Shell 的环境。诊断只显示其 PATH。

# Row value when the daemon found no login shell PATH. PATH is the environment variable's name.
diagnostics-path-none = 未找到登录 Shell 的 PATH，因此使用守护进程自己的 PATH。

# Section title: where Concierge keeps its data.
diagnostics-section-storage = 存储

# Size line under a storage path when the size couldn't be read.
diagnostics-storage-unmeasured = 无法测量

# Button that opens the folder holding Concierge's data in the file manager.
diagnostics-open-data-folder = 打开数据文件夹

# Storage row label: the database.
diagnostics-storage-database = 数据库

# Storage row label: the Projects folder.
diagnostics-storage-projects = 项目

# Storage row label: the Scratch folder.
diagnostics-storage-scratch = 暂存区

# Section title: where the logs go.
diagnostics-section-logs = 日志

# Tooltip on the button that copies the daemon's log path.
diagnostics-copy-path = 复制路径

# Where the daemon's log goes when it writes to standard error.
diagnostics-log-stderr = 启动方收到的标准错误输出。

# Where the daemon's log goes before the daemon has answered.
diagnostics-log-pending = 守护进程响应后显示。

# Row label: the app's own log.
diagnostics-row-this-app = 此应用

# Where the app's log goes on Linux; it ends in a colon because a command follows.
diagnostics-app-log-journal = 标准错误输出。从桌面启动时，通常可在会话日志中找到：

# Where the app's log goes on macOS; it ends in a colon because a command follows.
diagnostics-app-log-macos = macOS 不保留标准错误输出。如需查看，请退出 Concierge，再从终端启动：

# Button that copies the whole diagnostics report to the clipboard.
diagnostics-copy-diagnostics = 复制诊断信息

# Note beside the Copy diagnostics button after a copy.
diagnostics-copied-note = 已复制。机密以及 PATH 以外的环境变量值已省略。

# Note beside the Copy diagnostics button before a copy.
diagnostics-copy-note = 用于报告问题。会省略机密和 PATH 以外的环境变量值。

# Under the Restart button while the service restarts.
diagnostics-restart-asking = 正在重启服务…

# Under the Restart button while the daemon waits for working Tasks. { $count } is how many.
diagnostics-restart-waiting = 等待 { $count } 个任务完成后重启…

# Under the Restart button while the daemon restarts.
diagnostics-restart-restarting = 正在重启…

# Under the Restart button when the restart failed. { $message } is why.
diagnostics-restart-failed = 无法重启服务。{ $message }

## Status words: one or two words with a coloured dot.

# Status word: the daemon answers.
diagnostics-word-running = 正在运行

# Status word: the app is connecting to the daemon.
diagnostics-word-connecting = 正在连接

# Status word: the daemon doesn't answer.
diagnostics-word-not-reachable = 无法连接

# Status word: nothing is known yet or the daemon said nothing.
diagnostics-word-unknown = 未知

# Status word: a Harness isn't installed on this Machine.
diagnostics-word-not-installed = 未安装

# Status word: yes, signed in.
diagnostics-word-yes = 是

# Status word: no, not signed in.
diagnostics-word-no = 否

# Status word: a sign-in is waiting for the user in the browser.
diagnostics-word-waiting = 正在等待

# Status word: a sign-in failed.
diagnostics-word-failed = 失败

# Status word: something works.
diagnostics-word-available = 可用

# Status word: something doesn't work here.
diagnostics-word-unavailable = 不可用

# Status word: still asking.
diagnostics-word-checking = 正在检查

# Status word: the global hotkey is turned off.
diagnostics-word-off = 关闭

## Status reasons: the sentence under a status word.

# Reason: the version of Claude Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-claude = 版本低于 Concierge 支持的最低版本 { $oldest }。请运行「claude update」，或按原安装方式更新

# Reason: the version of Codex, Pi or Muse Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-harness = 版本低于 Concierge 支持的最低版本 { $oldest }。请按原安装方式更新

# The same, where the update is offered below. $oldest is the oldest version that works.
diagnostics-too-old-updatable = 版本低于 Concierge 支持的最低版本 { $oldest }

# Reason under "Not installed". { $program } is the program's name, such as codex.
diagnostics-not-installed-reason = 将 { $program } 加入 PATH 后，Concierge 会自动检测到它

# Reason under "Yes" for Pi: what signed in means for it.
diagnostics-pi-signed-in = 已提供来自你配置的模型服务商的模型

# Reason under "No": the sign-in button is above; the command follows after the colon.
diagnostics-sign-in-or-run = 请在下方登录，或在终端运行以下命令：

# Reason when a Harness's program isn't installed. { $program } is its name.
diagnostics-program-missing = 未安装 { $program }

# Reason when Claude Code isn't installed. "claude" is the program's name.
diagnostics-claude-missing = 未安装 claude

# Reason under "Yes" for Claude Code. { $how } says how it is signed in.
diagnostics-signed-in-with = 使用 { $how }

# Reason while a sign-in waits. { $target } is the service signed in to.
diagnostics-sign-in-waiting = 正在浏览器中登录 { $target }

# Reason under the portal's status when its keys can't be changed by the app.
diagnostics-portal-keys = 可在桌面设置中更改快捷键

# Reason under "Off". { $switch } is an environment variable's name.
diagnostics-hotkey-off = 已由 { $switch } 关闭

# Reason when the compositor has no layer shell.
diagnostics-layer-missing = 此合成器不支持 Layer Shell，快捷面板将以普通窗口显示

# Reason when the display server is X11, which has no layer shell.
diagnostics-layer-x11 = X11 不支持 Layer Shell，快捷面板将以普通窗口显示
