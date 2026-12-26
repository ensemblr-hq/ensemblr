## Every word the dock and the terminals show (phase 9): the commands'.

# What a terminal's selection is called in the composer's tray.
terminals-selection = 终端中选中的文本

terminals-nothing-selected = 在终端中选择要附加的文本。

# The Run menu's submenu, one item a run script.
terminals-run-menu = 运行

# A script waits at a password prompt.
terminals-waiting-for-password = 正在等待密码

# The setup script hasn't run.
terminals-setup-not-run = 尚未运行

# What the Setup pane says before its script has run here.
terminals-setup-not-run-body = 此工作区尚未运行初始化脚本。

# No setup script is set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-setup-script = 未找到初始化脚本，设置文件：

# No run scripts are set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-run-scripts = 未找到运行脚本，设置文件：

# Where a Repository's scripts are set.
# Same as English.
terminals-settings-file = {"."}ensemblr/settings.toml

# The Setup pane's header names its script.
terminals-setup-name = 初始化脚本

# The action an empty Setup or Run pane offers (phase 15's Settings).
terminals-set-up-scripts = 配置脚本

# Runs the setup script.
terminals-run-setup = 运行初始化脚本

# Stops a script.
terminals-stop = 停止

# Stops a script and runs it again; starts a fresh Shell in place of one that
# ended.
terminals-restart = 重启

# Closes an ended Shell's tab.
terminals-close = 关闭

# A run script this Machine isn't offered.
terminals-not-available-here = 在此计算机上不可用

# Above a Shell that came back after a daemon restart: the history above the
# line is from before the restart.
terminals-restored = 已恢复重启前的内容

# What the masked field holds before the user types.
terminals-password = 密码

# Sends the password.
terminals-send = 发送

# The prompt was gone when the answer arrived: nothing was sent.
terminals-prompt-closed = 密码输入提示已关闭，未收到回复。

# The answer never reached Ensemblr's daemon.
terminals-prompt-unsent = Ensemblr 无法发送密码。

# The bar's menu of run scripts.
terminals-run-scripts = 运行脚本

# The run scripts menu's last item: the Repository's Scripts pane.
terminals-configure = 配置

# The menu item for the new terminal command.
terminals-label-new-terminal = 新建终端

# The menu item for the close terminal command.
terminals-label-close-terminal = 关闭终端

# The menu item for the next terminal command.
terminals-label-next-terminal = 下一个终端

# The menu item for the previous terminal command.
terminals-label-previous-terminal = 上一个终端

# The menu item for the run or stop default script command.
terminals-label-run-or-stop-default-script = 运行或停止默认脚本

# The menu item for the restart run script command.
terminals-label-restart-run-script = 重启运行脚本

# The menu item for the stop run script command.
terminals-label-stop-run-script = 停止运行脚本

# The menu item for the run setup script command.
terminals-label-run-setup-script = 运行初始化脚本

# The menu item for the attach selection to chat command.
terminals-label-attach-selection-to-chat = 将选中文本添加到聊天

# The menu item for the terminal copy command.
terminals-label-terminal-copy = 复制

# The menu item for the terminal paste command.
terminals-label-terminal-paste = 粘贴

# Why a terminal command is disabled: no dock.
terminals-reason-no-dock = 在工作区底栏中可用。

# Why a terminal command is disabled: no terminal.
terminals-reason-no-terminal = 在终端标签页中可用。

# Why a terminal command is disabled: no run scripts.
terminals-reason-no-run-scripts = 此工作区没有可在本机执行的运行脚本。

# Why a terminal command is disabled: nothing runs.
terminals-reason-nothing-runs = 没有正在执行的运行脚本。

# Why a terminal command is disabled: no setup script.
terminals-reason-no-setup-script = 此工作区没有初始化脚本。

# Why a terminal command is disabled: setup runs.
terminals-reason-setup-runs = 初始化脚本正在运行。

# A toast: the terminal the request named has closed.
terminals-failure-unknown-terminal = 该终端已关闭。

# A toast: a script of that kind already runs in the Workspace.
terminals-failure-conflict = 此工作区已有同类脚本正在运行。

# A toast: the Workspace has no Setup script.
terminals-failure-no-setup-script = 此工作区没有初始化脚本。

# A toast: the Workspace has no Run scripts.
terminals-failure-no-run-scripts = 此工作区没有运行脚本。

# A toast: no Run script has that name. $script is the script's name as the dock shows it.
terminals-failure-unknown-run-script = 没有名为 { $script } 的运行脚本。

# A toast: a Run script isn't offered on this computer. $script is its name as the dock shows it.
terminals-failure-not-available-locally = { $script } 在本机不可用。

# A toast: the user typed into a script's output pane.
terminals-failure-read-only = 脚本输出区不接受键盘输入。要更改脚本行为，请先停止脚本，再重新运行。

# A toast: the terminal's program has ended.
terminals-failure-exited = 终端程序已结束。

# A toast: the terminal can't take the request right now.
terminals-failure-busy = 终端正忙，请稍后重试。

# A toast: a paste was over the limit and none of it was sent. $megabytes is the limit in whole megabytes.
terminals-too-large = 粘贴内容超过 { $megabytes } MB，未发送任何内容。

# Why a terminal's process didn't start: no shell was found.
terminals-spawn-shell-missing = 无法启动终端：未找到 Shell。

# Why a terminal's process didn't start: the system refused a pseudo-terminal.
terminals-spawn-pty-unavailable = 无法启动终端：系统未能为其打开终端。

# Why a terminal's process didn't start: the program couldn't be launched.
terminals-spawn-exec-failed = 终端无法启动其程序。

# A dock tab's name followed by the Child worktree its Shell runs in. $tab is the tab's name, $worktree the worktree's name.
# Same as English.
terminals-tab-in = { $tab } · { $worktree }

# A Shell tab's name from the second one on. $terminal is the word for a terminal, $number the tab number.
# Same as English.
terminals-shell-tab = { $terminal } { $number }

# A terminal's state in a script pane's header and a tab's tooltip: running.
terminals-state-running = 正在运行

# A terminal's state: the script finished with code 0.
terminals-state-finished = 已完成

# A terminal's state: stopped by a signal. $signal is the signal number.
terminals-state-signal = 已被信号 { $signal } 停止

# A terminal's state: exited with a non-zero code. $code is the exit code.
terminals-state-code = 已退出，退出码为 { $code }

# A terminal's state: ended with no code.
terminals-state-ended = 已结束

# What the Run pane says while its script isn't running. $script is the script's name as the dock shows it.
terminals-not-running = { $script } 未在运行。

# Why a run script can't be picked in the run menu: this computer isn't offered it.
terminals-run-unavailable-here = 非本机

# Why a run script can't be picked in the run menu: another script runs. $script is the running script.
terminals-run-stop-first = 请先停止 { $script }

# A button that opens the address a run script listens on. $port is the port number.
terminals-open-port = 打开 :{ $port }

# The bar's run button while a script runs. $script is the script's name.
terminals-stop-script = 停止 { $script }

# The bar's run button's tooltip: what a click runs. $script is the script's name.
terminals-run-script = 运行 { $script }

# The dock's toggle while the dock is open.
terminals-toggle-hide = 隐藏底栏

# The dock's toggle while the dock is closed.
terminals-toggle-show = 显示底栏
