## The shell's words: the title band, History, the empty and error states (phase 7, Builder A).

# The product's name, beside its mark when nothing else is named.
# Same as English.
shell-product = Ensemblr
# What the breadcrumb calls a view that isn't one Workspace. Case: workspace.
shell-view-workspace = Рабочее пространство
# What the breadcrumb calls a view that isn't one Workspace. Case: board.
shell-view-board = Доска
# What the breadcrumb calls a view that isn't one Workspace. Case: history.
shell-view-history = История
# What the breadcrumb calls a view that isn't one Workspace. Case: linear.
# Same as English.
shell-view-linear = Linear
# What the breadcrumb calls a view that isn't one Workspace. Case: cutover.
shell-view-cutover = Проверка
# What the breadcrumb calls a view that isn't one Workspace. Case: settings.
shell-view-settings = Настройки
# What the breadcrumb calls a view that isn't one Workspace. Case: onboarding.
shell-view-onboarding = Настройка
# A disabled command's tooltip: what it is, and why it can't run now.
# Same as English.
shell-disabled = { $label }: { $reason }
# The Linux title band's menu button.
shell-main-menu = Меню
# The welcome screen's line under the wordmark, with no Project yet.
shell-welcome-first = Запускайте несколько агентов параллельно, каждого в своём worktree.
# The line with Projects but no Workspace shown.
shell-welcome-again = Выберите рабочее пространство на боковой панели или добавьте ещё один проект.
# The failure's action: connect again now.
shell-retry = Повторить
# The centre when the daemon can't be reached; the app keeps trying.
shell-unreachable = Не удаётся связаться с демоном Ensemblr.
# Unreachable next.
shell-unreachable-next = Ensemblr продолжает попытки, а пока ничего не меняется, делает между ними всё большие паузы.
# The button that copies the path a refusal shows, and what it says once it has.
shell-copy-path = Копировать путь
# Path copied.
shell-path-copied = Скопировано.
# Said once a command is copied.
shell-copied = Скопировано
# The local history couldn't be opened: what the screen says.
shell-history-unreadable = Ensemblr не может открыть свою локальную историю.
# History unreadable next.
shell-history-unreadable-next = Файл её базы данных повреждён или не читается. «Помощь с восстановлением» покажет этот файл: отложите его в сторону и повторите, тогда Ensemblr начнёт новую пустую историю. Ваши репозитории и их worktree останутся как есть.
# Shows the database file in the file manager.
shell-recovery-help = Помощь с восстановлением
# The disclosure over the log's last lines.
shell-details = Подробности
# Hide details.
shell-hide-details = Скрыть подробности
# The buttons beside Retry when the daemon left a log: open it, and copy what the screen says with the log's end, to paste in a report.
shell-open-log = Открыть лог
# Copy diagnostics.
shell-copy-diagnostics = Копировать диагностику
# Diagnostics copied.
shell-diagnostics-copied = Скопировано.
# The no-daemon screen as text: what it says, the log's path and end.
shell-diagnostics = Лог: { $display }
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-reason = Он сообщил: { $why }. Исправьте это и повторите.
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-forbidden-place-next = Закройте Ensemblr, задайте для { $dirs } отдельную папку или уберите значение, затем откройте Ensemblr снова.
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-places-next = Проверьте, что HOME задан, а в { $dirs } указан абсолютный путь, закройте Ensemblr и откройте его снова.
# The centre when the daemon speaks another protocol version.
shell-incompatible = Запущенный демон относится к другой версии Ensemblr.
# Incompatible next.
shell-incompatible-next = Остановите его, выполнив это в терминале, затем повторите. Ensemblr запустит подходящий демон.
# The command that stops it. The app can't ask it to stop: it refuses this version's handshake.
# Same as English.
shell-stop-old-daemon = pkill -x ensemblr-daemon
# An archived Workspace's changes when it changed nothing.
shell-no-changes = Нет изменений
# The button that widens History back to every Project.
shell-every-project = Показать все проекты
# History with nothing archived.
shell-nothing-archived = Пока ничего не заархивировано
# Nothing archived line.
shell-nothing-archived-line = Заархивированное рабочее пространство сохраняет свою ветку и работу и возвращается отсюда.
shell-lock = Заблокировать от массового удаления
shell-unlock = Разблокировать
shell-locked-no-tick = Заблокировано от массового удаления. Разблокируйте, чтобы выбрать.
# The box over History's rows, with none ticked.
shell-select-all = Выбрать всё
# The same box once some are ticked.
shell-selected = Выбрано: { $count }
# The button that deletes the ticked Workspaces, after asking.
shell-delete-selected = Удалить: { $count }
# Its dialog's title, for more than one; one alone asks as its row's Delete does.
shell-delete-many-title = { $count ->
    [one] Удалить { $count } рабочее пространство?
    [few] Удалить { $count } рабочих пространства?
    [many] Удалить { $count } рабочих пространств?
   *[other] Удалить { $count } рабочих пространства?
}
# Its body.
shell-delete-many-body = Их сохранённые в архиве изменения, worktree и созданные ими ветки будут удалены навсегда.

# The right panel's tab for the agents; keep it short.
shell-right-panel-tab-agents = Агенты
# The right panel's tab for every file in the Workspace; keep it short.
shell-right-panel-tab-all-files = Все файлы
# The right panel's tab for the changes; keep it short.
shell-right-panel-tab-changes = Изменения
# The right panel's tab for the pull request's checks; keep it short.
shell-right-panel-tab-checks = Проверки
# The dock's tab that runs the setup script; keep it short.
shell-dock-tab-setup = Настройка
# The dock's tab that runs the run script; keep it short.
shell-dock-tab-run = Запуск
# The dock's tab for a terminal; keep it short.
shell-dock-tab-terminal = Терминал

# Why the daemon is down, in the no-daemon screen: it is the generic next step.
shell-down-log-says = Причина в его логе. Исправьте это и повторите.
# The no-daemon screen's headline when the daemon stopped as it started.
shell-down-stopped = Демон Ensemblr остановился сразу после запуска.
# What to do when Ensemblr couldn't run the daemon at all.
shell-down-not-run = Ensemblr не смог его запустить. Проверьте, что он установлен, и повторите.
# The no-daemon screen's headline when the daemon refused the folder it was given.
shell-down-forbidden-place = Демон не будет использовать эту папку. Она принадлежит другому каналу Ensemblr, Ensemblr 0.2 или Concierge.
# The no-daemon screen's headline when something else sits where the daemon's socket goes.
shell-down-socket-occupied = Путь к сокету демона занят другим объектом.
# What to do when something else sits where the daemon's socket goes.
shell-down-socket-occupied-next = Переместите или удалите это, затем повторите.
# The no-daemon screen's headline when the daemon couldn't listen on its socket.
shell-down-listen = Демон не смог начать слушать свой сокет.
# The no-daemon screen's headline when the daemon couldn't prepare one of its folders.
shell-down-directory = Демон не смог подготовить одну из своих папок.
# What to do when the daemon couldn't prepare one of its folders.
shell-down-directory-next = В его логе названы папка и ошибка. Исправьте это и повторите.
# The no-daemon screen's headline when the daemon couldn't start watching files.
shell-down-watch = Демон не смог начать следить за файлами.
# The no-daemon screen's headline when the daemon couldn't read an environment variable.
shell-down-environment = Демон не смог прочитать одну из своих переменных окружения.
# What to do when the daemon couldn't read an environment variable.
shell-down-environment-next = В его логе названа переменная. Исправьте её или уберите, закройте Ensemblr и откройте снова.
# The no-daemon screen's headline when the daemon couldn't work out where to keep its files.
shell-down-places = Демон не смог определить, где хранить свои файлы.

# A Workspace with no changes against its Base branch, in the title band.
shell-changes-none = Изменений пока нет
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-files = { $files ->
        [one] { $files } файл
        [few] { $files } файла
        [many] { $files } файлов
       *[other] { $files } файла
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added = +{ $added } · { $files ->
        [one] { $files } файл
        [few] { $files } файла
        [many] { $files } файлов
       *[other] { $files } файла
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-removed = −{ $removed } · { $files ->
        [one] { $files } файл
        [few] { $files } файла
        [many] { $files } файлов
       *[other] { $files } файла
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added-removed = +{ $added } −{ $removed } · { $files ->
        [one] { $files } файл
        [few] { $files } файла
        [many] { $files } файлов
       *[other] { $files } файла
    }
# History's title line: how many Workspaces are archived.
shell-archived = { $count ->
        [one] { $count } заархивированное рабочее пространство
        [few] { $count } заархивированных рабочих пространства
        [many] { $count } заархивированных рабочих пространств
       *[other] { $count } заархивированного рабочего пространства
    }
# History's title line narrowed to one Project.
shell-archived-in = { $count ->
        [one] { $count } заархивированное рабочее пространство в { $project }
        [few] { $count } заархивированных рабочих пространства в { $project }
        [many] { $count } заархивированных рабочих пространств в { $project }
       *[other] { $count } заархивированного рабочего пространства в { $project }
    }
