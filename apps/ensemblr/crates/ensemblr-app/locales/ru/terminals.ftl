## Every word the dock and the terminals show (phase 9): the commands'.

# What a terminal's selection is called in the composer's tray.
terminals-selection = Выделение в терминале

terminals-nothing-selected = Выделите текст в терминале, чтобы прикрепить его.

# The Run menu's submenu, one item a run script.
terminals-run-menu = Запуск

# A script waits at a password prompt.
terminals-waiting-for-password = Ожидание пароля

# The setup script hasn't run.
terminals-setup-not-run = Ещё не запускался

# What the Setup pane says before its script has run here.
terminals-setup-not-run-body = Настройка в этом рабочем пространстве ещё не запускалась.

# No setup script is set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-setup-script = Нет скрипта настройки в

# No run scripts are set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-run-scripts = Нет скриптов запуска в

# Where a Repository's scripts are set.
# Same as English.
terminals-settings-file = {"."}ensemblr/settings.toml

# The Setup pane's header names its script.
terminals-setup-name = Скрипт настройки

# The action an empty Setup or Run pane offers (phase 15's Settings).
terminals-set-up-scripts = Настроить скрипты

# Runs the setup script.
terminals-run-setup = Запустить скрипт настройки

# Stops a script.
terminals-stop = Остановить

# Stops a script and runs it again; starts a fresh Shell in place of one that
# ended.
terminals-restart = Перезапустить

# Closes an ended Shell's tab.
terminals-close = Закрыть

# A run script this Machine isn't offered.
terminals-not-available-here = Недоступно в этой системе

# Above a Shell that came back after a daemon restart: the history above the
# line is from before the restart.
terminals-restored = Восстановлено до перезапуска

# What the masked field holds before the user types.
terminals-password = Пароль

# Sends the password.
terminals-send = Отправить

# The prompt was gone when the answer arrived: nothing was sent.
terminals-prompt-closed = Запрос закрылся до прихода ответа.

# The answer never reached Ensemblr's daemon.
terminals-prompt-unsent = Ensemblr не удалось отправить пароль.

# The bar's menu of run scripts.
terminals-run-scripts = Скрипты запуска

# The run scripts menu's last item: the Repository's Scripts pane.
terminals-configure = Настроить

# The menu item for the new terminal command.
terminals-label-new-terminal = Новый терминал

# The menu item for the close terminal command.
terminals-label-close-terminal = Закрыть терминал

# The menu item for the next terminal command.
terminals-label-next-terminal = Следующий терминал

# The menu item for the previous terminal command.
terminals-label-previous-terminal = Предыдущий терминал

# The menu item for the run or stop default script command.
terminals-label-run-or-stop-default-script = Запустить или остановить скрипт по умолчанию

# The menu item for the restart run script command.
terminals-label-restart-run-script = Перезапустить скрипт запуска

# The menu item for the stop run script command.
terminals-label-stop-run-script = Остановить скрипт запуска

# The menu item for the run setup script command.
terminals-label-run-setup-script = Запустить скрипт настройки

# The menu item for the attach selection to chat command.
terminals-label-attach-selection-to-chat = Прикрепить выделение к чату

# The menu item for the terminal copy command.
terminals-label-terminal-copy = Копировать

# The menu item for the terminal paste command.
terminals-label-terminal-paste = Вставить

# Why a terminal command is disabled: no dock.
terminals-reason-no-dock = Работает в доке рабочего пространства.

# Why a terminal command is disabled: no terminal.
terminals-reason-no-terminal = Работает во вкладке терминала.

# Why a terminal command is disabled: no run scripts.
terminals-reason-no-run-scripts = У этого рабочего пространства нет скрипта запуска для этой системы.

# Why a terminal command is disabled: nothing runs.
terminals-reason-nothing-runs = Ни один скрипт запуска не выполняется.

# Why a terminal command is disabled: no setup script.
terminals-reason-no-setup-script = У этого рабочего пространства нет скрипта настройки.

# Why a terminal command is disabled: setup runs.
terminals-reason-setup-runs = Выполняется настройка.

# A toast: the terminal the request named has closed.
terminals-failure-unknown-terminal = Этот терминал закрыт.

# A toast: a script of that kind already runs in the Workspace.
terminals-failure-conflict = Скрипт такого вида уже выполняется в этом рабочем пространстве.

# A toast: the Workspace has no Setup script.
terminals-failure-no-setup-script = У этого рабочего пространства нет скрипта настройки.

# A toast: the Workspace has no Run scripts.
terminals-failure-no-run-scripts = У этого рабочего пространства нет скриптов запуска.

# A toast: no Run script has that name. $script is the script's name as the dock shows it.
terminals-failure-unknown-run-script = Скрипта запуска «{ $script }» нет.

# A toast: a Run script isn't offered on this computer. $script is its name as the dock shows it.
terminals-failure-not-available-locally = «{ $script }» недоступен в этой системе.

# A toast: the user typed into a script's output pane.
terminals-failure-read-only = В панель вывода скрипта нельзя печатать. Остановите скрипт и запустите снова, чтобы изменить его поведение.

# A toast: the terminal's program has ended.
terminals-failure-exited = Программа терминала завершилась.

# A toast: the terminal can't take the request right now.
terminals-failure-busy = Терминал занят. Повторите через мгновение.

# A toast: a paste was over the limit and none of it was sent. $megabytes is the limit in whole megabytes.
terminals-too-large = Размер вставляемого текста превышает { $megabytes } МБ, поэтому ничего не отправлено.

# Why a terminal's process didn't start: no shell was found.
terminals-spawn-shell-missing = Терминал не запустился: оболочка не найдена.

# Why a terminal's process didn't start: the system refused a pseudo-terminal.
terminals-spawn-pty-unavailable = Терминал не запустился: система не открыла для него псевдотерминал.

# Why a terminal's process didn't start: the program couldn't be launched.
terminals-spawn-exec-failed = Терминал не смог запустить свою программу.

# A dock tab's name followed by the Child worktree its Shell runs in. $tab is the tab's name, $worktree the worktree's name.
# Same as English.
terminals-tab-in = { $tab } · { $worktree }

# A Shell tab's name from the second one on. $terminal is the word for a terminal, $number the tab number.
# Same as English.
terminals-shell-tab = { $terminal } { $number }

# A terminal's state in a script pane's header and a tab's tooltip: running.
terminals-state-running = Выполняется

# A terminal's state: the script finished with code 0.
terminals-state-finished = Завершён

# A terminal's state: stopped by a signal. $signal is the signal number.
terminals-state-signal = Остановлен сигналом { $signal }

# A terminal's state: exited with a non-zero code. $code is the exit code.
terminals-state-code = Завершился с кодом { $code }

# A terminal's state: ended with no code.
terminals-state-ended = Завершён

# What the Run pane says while its script isn't running. $script is the script's name as the dock shows it.
terminals-not-running = «{ $script }» не выполняется.

# Why a run script can't be picked in the run menu: this computer isn't offered it.
terminals-run-unavailable-here = Не в этой системе

# Why a run script can't be picked in the run menu: another script runs. $script is the running script.
terminals-run-stop-first = Сначала остановите «{ $script }»

# A button that opens the address a run script listens on. $port is the port number.
terminals-open-port = Открыть :{ $port }

# The bar's run button while a script runs. $script is the script's name.
terminals-stop-script = Остановить «{ $script }»

# The bar's run button's tooltip: what a click runs. $script is the script's name.
terminals-run-script = Запустить «{ $script }»

# The dock's toggle while the dock is open.
terminals-toggle-hide = Скрыть док

# The dock's toggle while the dock is closed.
terminals-toggle-show = Показать док
