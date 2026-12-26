## Every word the dock and the terminals show (phase 9): the commands'.

# What a terminal's selection is called in the composer's tray.
terminals-selection = ターミナルの選択範囲

terminals-nothing-selected = 添付するには、ターミナルでテキストを選択してください。

# The Run menu's submenu, one item a run script.
terminals-run-menu = 実行

# A script waits at a password prompt.
terminals-waiting-for-password = パスワードを待っています

# The setup script hasn't run.
terminals-setup-not-run = 未実行

# What the Setup pane says before its script has run here.
terminals-setup-not-run-body = このワークスペースではセットアップがまだ実行されていません。

# No setup script is set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-setup-script = セットアップスクリプトがありません：

# No run scripts are set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-run-scripts = 実行スクリプトがありません：

# Where a Repository's scripts are set.
# Same as English.
terminals-settings-file = {"."}ensemblr/settings.toml

# The Setup pane's header names its script.
terminals-setup-name = セットアップスクリプト

# The action an empty Setup or Run pane offers (phase 15's Settings).
terminals-set-up-scripts = スクリプトを設定

# Runs the setup script.
terminals-run-setup = セットアップスクリプトを実行

# Stops a script.
terminals-stop = 停止

# Stops a script and runs it again; starts a fresh Shell in place of one that
# ended.
terminals-restart = 再起動

# Closes an ended Shell's tab.
terminals-close = 閉じる

# A run script this Machine isn't offered.
terminals-not-available-here = このマシンでは利用できません

# Above a Shell that came back after a daemon restart: the history above the
# line is from before the restart.
terminals-restored = 再起動前の状態から復元

# What the masked field holds before the user types.
terminals-password = パスワード

# Sends the password.
terminals-send = 送信

# The prompt was gone when the answer arrived: nothing was sent.
terminals-prompt-closed = 入力が届く前にプロンプトが閉じました。

# The answer never reached Ensemblr's daemon.
terminals-prompt-unsent = Ensemblr はパスワードを送信できませんでした。

# The bar's menu of run scripts.
terminals-run-scripts = 実行スクリプト

# The run scripts menu's last item: the Repository's Scripts pane.
terminals-configure = 設定

# The menu item for the new terminal command.
terminals-label-new-terminal = 新規ターミナル

# The menu item for the close terminal command.
terminals-label-close-terminal = ターミナルを閉じる

# The menu item for the next terminal command.
terminals-label-next-terminal = 次のターミナル

# The menu item for the previous terminal command.
terminals-label-previous-terminal = 前のターミナル

# The menu item for the run or stop default script command.
terminals-label-run-or-stop-default-script = 既定のスクリプトを実行または停止

# The menu item for the restart run script command.
terminals-label-restart-run-script = 実行スクリプトを再起動

# The menu item for the stop run script command.
terminals-label-stop-run-script = 実行スクリプトを停止

# The menu item for the run setup script command.
terminals-label-run-setup-script = セットアップスクリプトを実行

# The menu item for the attach selection to chat command.
terminals-label-attach-selection-to-chat = 選択範囲をチャットに添付

# The menu item for the terminal copy command.
terminals-label-terminal-copy = コピー

# The menu item for the terminal paste command.
terminals-label-terminal-paste = ペースト

# Why a terminal command is disabled: no dock.
terminals-reason-no-dock = ワークスペースのドックで使えます。

# Why a terminal command is disabled: no terminal.
terminals-reason-no-terminal = ターミナルタブで使えます。

# Why a terminal command is disabled: no run scripts.
terminals-reason-no-run-scripts = このワークスペースには、このマシン用の実行スクリプトがありません。

# Why a terminal command is disabled: nothing runs.
terminals-reason-nothing-runs = 動いている実行スクリプトはありません。

# Why a terminal command is disabled: no setup script.
terminals-reason-no-setup-script = このワークスペースにはセットアップスクリプトがありません。

# Why a terminal command is disabled: setup runs.
terminals-reason-setup-runs = セットアップを実行中です。

# A toast: the terminal the request named has closed.
terminals-failure-unknown-terminal = そのターミナルは閉じられました。

# A toast: a script of that kind already runs in the Workspace.
terminals-failure-conflict = この種類のスクリプトは、このワークスペースですでに実行中です。

# A toast: the Workspace has no Setup script.
terminals-failure-no-setup-script = このワークスペースにはセットアップスクリプトがありません。

# A toast: the Workspace has no Run scripts.
terminals-failure-no-run-scripts = このワークスペースには実行スクリプトがありません。

# A toast: no Run script has that name. $script is the script's name as the dock shows it.
terminals-failure-unknown-run-script = { $script } という実行スクリプトはありません。

# A toast: a Run script isn't offered on this computer. $script is its name as the dock shows it.
terminals-failure-not-available-locally = { $script } はこのマシンでは利用できません。

# A toast: the user typed into a script's output pane.
terminals-failure-read-only = スクリプトの出力には入力できません。動作を変えるには、スクリプトを停止してから実行し直してください。

# A toast: the terminal's program has ended.
terminals-failure-exited = ターミナルのプログラムは終了しました。

# A toast: the terminal can't take the request right now.
terminals-failure-busy = ターミナルは処理中です。しばらくしてからもう一度お試しください。

# A toast: a paste was over the limit and none of it was sent. $megabytes is the limit in whole megabytes.
terminals-too-large = ペーストが { $megabytes } MB を超えているため、何も送信されませんでした。

# Why a terminal's process didn't start: no shell was found.
terminals-spawn-shell-missing = ターミナルを起動できませんでした。シェルが見つかりません。

# Why a terminal's process didn't start: the system refused a pseudo-terminal.
terminals-spawn-pty-unavailable = ターミナルを起動できませんでした。システムが擬似端末を開きませんでした。

# Why a terminal's process didn't start: the program couldn't be launched.
terminals-spawn-exec-failed = ターミナルがプログラムを起動できませんでした。

# A dock tab's name followed by the Child worktree its Shell runs in. $tab is the tab's name, $worktree the worktree's name.
terminals-tab-in = { $tab } · { $worktree }

# A Shell tab's name from the second one on. $terminal is the word for a terminal, $number the tab number.
terminals-shell-tab = { $terminal } { $number }

# A terminal's state in a script pane's header and a tab's tooltip: running.
terminals-state-running = 実行中

# A terminal's state: the script finished with code 0.
terminals-state-finished = 完了

# A terminal's state: stopped by a signal. $signal is the signal number.
terminals-state-signal = シグナル { $signal } で停止

# A terminal's state: exited with a non-zero code. $code is the exit code.
terminals-state-code = コード { $code } で終了

# A terminal's state: ended with no code.
terminals-state-ended = 終了

# What the Run pane says while its script isn't running. $script is the script's name as the dock shows it.
terminals-not-running = { $script } は実行されていません。

# Why a run script can't be picked in the run menu: this computer isn't offered it.
terminals-run-unavailable-here = このマシンでは使えません

# Why a run script can't be picked in the run menu: another script runs. $script is the running script.
terminals-run-stop-first = 先に { $script } を停止

# A button that opens the address a run script listens on. $port is the port number.
terminals-open-port = :{ $port } を開く

# The bar's run button while a script runs. $script is the script's name.
terminals-stop-script = { $script } を停止

# The bar's run button's tooltip: what a click runs. $script is the script's name.
terminals-run-script = { $script } を実行

# The dock's toggle while the dock is open.
terminals-toggle-hide = ドックを隠す

# The dock's toggle while the dock is closed.
terminals-toggle-show = ドックを表示
