## Every word the dock and the terminals show (phase 9): the commands'.

# What a terminal's selection is called in the composer's tray.
terminals-selection = 終端機選取範圍

terminals-nothing-selected = 在終端機選取要附加的文字。

# The Run menu's submenu, one item a run script.
terminals-run-menu = 執行

# A script waits at a password prompt.
terminals-waiting-for-password = 正在等候密碼

# The setup script hasn't run.
terminals-setup-not-run = 尚未執行

# What the Setup pane says before its script has run here.
terminals-setup-not-run-body = 此工作區尚未執行設定指令碼。

# No setup script is set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-setup-script = 以下檔案中沒有設定指令碼：

# No run scripts are set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-run-scripts = 以下檔案中沒有執行指令碼：

# Where a Repository's scripts are set.
# Same as English.
terminals-settings-file = {"."}ensemblr/settings.toml

# The Setup pane's header names its script.
terminals-setup-name = 設定指令碼

# The action an empty Setup or Run pane offers (phase 15's Settings).
terminals-set-up-scripts = 前往指令碼設定

# Runs the setup script.
terminals-run-setup = 執行設定指令碼

# Stops a script.
terminals-stop = 停止

# Stops a script and runs it again; starts a fresh Shell in place of one that
# ended.
terminals-restart = 重新啟動

# Closes an ended Shell's tab.
terminals-close = 關閉

# A run script this Machine isn't offered.
terminals-not-available-here = 此裝置上無法使用

# Above a Shell that came back after a daemon restart: the history above the
# line is from before the restart.
terminals-restored = 已還原重新啟動前的內容

# What the masked field holds before the user types.
terminals-password = 密碼

# Sends the password.
terminals-send = 傳送

# The prompt was gone when the answer arrived: nothing was sent.
terminals-prompt-closed = 收到回答前，提示已關閉。

# The answer never reached Ensemblr's daemon.
terminals-prompt-unsent = Ensemblr 無法傳送密碼。

# The bar's menu of run scripts.
terminals-run-scripts = 執行指令碼

# The run scripts menu's last item: the Repository's Scripts pane.
terminals-configure = 設定

# The menu item for the new terminal command.
terminals-label-new-terminal = 新增終端機

# The menu item for the close terminal command.
terminals-label-close-terminal = 關閉終端機

# The menu item for the next terminal command.
terminals-label-next-terminal = 下一個終端機

# The menu item for the previous terminal command.
terminals-label-previous-terminal = 上一個終端機

# The menu item for the run or stop default script command.
terminals-label-run-or-stop-default-script = 執行或停止預設指令碼

# The menu item for the restart run script command.
terminals-label-restart-run-script = 重新啟動執行指令碼

# The menu item for the stop run script command.
terminals-label-stop-run-script = 停止執行指令碼

# The menu item for the run setup script command.
terminals-label-run-setup-script = 執行設定指令碼

# The menu item for the attach selection to chat command.
terminals-label-attach-selection-to-chat = 將選取範圍附加至聊天

# The menu item for the terminal copy command.
terminals-label-terminal-copy = 複製

# The menu item for the terminal paste command.
terminals-label-terminal-paste = 貼上

# Why a terminal command is disabled: no dock.
terminals-reason-no-dock = 在工作區的底部面板使用。

# Why a terminal command is disabled: no terminal.
terminals-reason-no-terminal = 在終端機分頁使用。

# Why a terminal command is disabled: no run scripts.
terminals-reason-no-run-scripts = 此工作區沒有適用於此裝置的執行指令碼。

# Why a terminal command is disabled: nothing runs.
terminals-reason-nothing-runs = 沒有執行中的執行指令碼。

# Why a terminal command is disabled: no setup script.
terminals-reason-no-setup-script = 此工作區沒有設定指令碼。

# Why a terminal command is disabled: setup runs.
terminals-reason-setup-runs = 正在執行設定指令碼。

# A toast: the terminal the request named has closed.
terminals-failure-unknown-terminal = 該終端機已關閉。

# A toast: a script of that kind already runs in the Workspace.
terminals-failure-conflict = 此工作區已有同類型的指令碼在執行。

# A toast: the Workspace has no Setup script.
terminals-failure-no-setup-script = 此工作區沒有設定指令碼。

# A toast: the Workspace has no Run scripts.
terminals-failure-no-run-scripts = 此工作區沒有執行指令碼。

# A toast: no Run script has that name. $script is the script's name as the dock shows it.
terminals-failure-unknown-run-script = 沒有名為 { $script } 的執行指令碼。

# A toast: a Run script isn't offered on this computer. $script is its name as the dock shows it.
terminals-failure-not-available-locally = 此裝置上無法使用 { $script }。

# A toast: the user typed into a script's output pane.
terminals-failure-read-only = 指令碼輸出區無法輸入文字。若要改變指令碼的行為，請先停止，再重新執行。

# A toast: the terminal's program has ended.
terminals-failure-exited = 終端機中的程式已結束。

# A toast: the terminal can't take the request right now.
terminals-failure-busy = 終端機忙碌中，請稍後再試。

# A toast: a paste was over the limit and none of it was sent. $megabytes is the limit in whole megabytes.
terminals-too-large = 貼上內容超過 { $megabytes } MB，未傳送任何內容。

# Why a terminal's process didn't start: no shell was found.
terminals-spawn-shell-missing = 無法啟動終端機：找不到 Shell。

# Why a terminal's process didn't start: the system refused a pseudo-terminal.
terminals-spawn-pty-unavailable = 無法啟動終端機：系統無法為它開啟終端機。

# Why a terminal's process didn't start: the program couldn't be launched.
terminals-spawn-exec-failed = 終端機無法啟動其程式。

# A dock tab's name followed by the Child worktree its Shell runs in. $tab is the tab's name, $worktree the worktree's name.
# Same as English.
terminals-tab-in = { $tab } · { $worktree }

# A Shell tab's name from the second one on. $terminal is the word for a terminal, $number the tab number.
# Same as English.
terminals-shell-tab = { $terminal } { $number }

# A terminal's state in a script pane's header and a tab's tooltip: running.
terminals-state-running = 執行中

# A terminal's state: the script finished with code 0.
terminals-state-finished = 已完成

# A terminal's state: stopped by a signal. $signal is the signal number.
terminals-state-signal = 因訊號 { $signal } 停止

# A terminal's state: exited with a non-zero code. $code is the exit code.
terminals-state-code = 已結束，結束碼為 { $code }

# A terminal's state: ended with no code.
terminals-state-ended = 已結束

# What the Run pane says while its script isn't running. $script is the script's name as the dock shows it.
terminals-not-running = { $script } 未執行。

# Why a run script can't be picked in the run menu: this computer isn't offered it.
terminals-run-unavailable-here = 此裝置無法使用

# Why a run script can't be picked in the run menu: another script runs. $script is the running script.
terminals-run-stop-first = 請先停止 { $script }

# A button that opens the address a run script listens on. $port is the port number.
terminals-open-port = 開啟 :{ $port }

# The bar's run button while a script runs. $script is the script's name.
terminals-stop-script = 停止 { $script }

# The bar's run button's tooltip: what a click runs. $script is the script's name.
terminals-run-script = 執行 { $script }

# The dock's toggle while the dock is open.
terminals-toggle-hide = 隱藏底部面板

# The dock's toggle while the dock is closed.
terminals-toggle-show = 顯示底部面板
