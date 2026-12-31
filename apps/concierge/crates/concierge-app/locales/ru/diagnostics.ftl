## Settings > Diagnostics: the daemon, the agents, this machine, storage and logs.

# Line under the pane's top, beside the Refresh button.
diagnostics-intro = Что сейчас сообщают Concierge, его харнессы и эта система.

# Button that reads the diagnostics again; keep it short.
diagnostics-refresh = Обновить

# Alert when the diagnostics couldn't be read. { $reason } is why.
diagnostics-read-failed = Не удалось прочитать диагностику: { $reason }

# Row label: the daemon (the background service) and, in Logs, where its log goes.
diagnostics-row-daemon = Демон

# Row label: a version number.
diagnostics-row-version = Версия

# Row label: how long the daemon has run.
diagnostics-row-running-for = Работает

# Row label: the daemon's process.
diagnostics-row-process = Процесс

# Row value: the daemon's process id. { $pid } is the number.
# Same as English.
diagnostics-process-pid = pid { $pid }

# Row label: the daemon's socket path.
diagnostics-row-socket = Сокет

# Button that restarts the daemon's service; keep it short.
diagnostics-restart-service = Перезапустить службу

# Button that cancels a restart waiting for working Tasks; keep it short.
diagnostics-cancel = Отмена

# Note above the command that restarts the daemon from a terminal; it ends in a colon because the command follows.
diagnostics-restart-note = Ждёт завершения работающих задач, как и эта команда в терминале:

# Row label: the program a Harness runs.
diagnostics-row-program = Программа

# Row label: whether a Harness is signed in.
diagnostics-row-signed-in = Вход выполнен

# Row label: a sign-in the daemon started.
diagnostics-row-sign-in = Вход

# Status word when Claude Code isn't found; one or two words.
diagnostics-not-found = Не найден

# Reason under "Not found" for Claude Code. "claude" is the program's name.
diagnostics-not-found-reason = Установите Claude Code или добавьте claude в PATH.

# Row label: the sandbox that confines Tasks.
diagnostics-row-sandbox = Песочница

# Row label: the Wayland layer shell (Linux only).
# Same as English.
diagnostics-row-layer-shell = Layer shell

# Row label: the display server, Wayland or X11 (Linux only).
diagnostics-row-display-server = Графический сервер

# Row label for the global hotkey on macOS.
diagnostics-row-hotkey-macos = Глобальная горячая клавиша

# Row label for the global hotkey on Linux: the GlobalShortcuts portal.
diagnostics-row-hotkey-linux = Портал GlobalShortcuts

# Section title: what this computer supports.
diagnostics-section-machine = Эта система

# Section title: the login shell's environment.
diagnostics-section-environment = Окружение

# Line under the Environment title.
diagnostics-environment-line = Все агенты запускаются с окружением вашей оболочки входа. В диагностике показан только её PATH.

# Row value when the daemon found no login shell PATH. PATH is the environment variable's name.
diagnostics-path-none = Собственный PATH демона: PATH оболочки входа не найден.

# Section title: where Concierge keeps its data.
diagnostics-section-storage = Хранилище

# Size line under a storage path when the size couldn't be read.
diagnostics-storage-unmeasured = Не удалось измерить

# Button that opens the folder holding Concierge's data in the file manager.
diagnostics-open-data-folder = Открыть папку с данными

# Storage row label: the database.
diagnostics-storage-database = База данных

# Storage row label: the Projects folder.
diagnostics-storage-projects = Проекты

# Storage row label: the Scratch folder.
diagnostics-storage-scratch = Черновики

# Section title: where the logs go.
diagnostics-section-logs = Журналы

# Tooltip on the button that copies the daemon's log path.
diagnostics-copy-path = Копировать путь

# Where the daemon's log goes when it writes to standard error.
diagnostics-log-stderr = Стандартный поток ошибок того, кто его запустил.

# Where the daemon's log goes before the daemon has answered.
diagnostics-log-pending = Появится, когда демон ответит.

# Row label: the app's own log.
diagnostics-row-this-app = Это приложение

# Where the app's log goes on Linux; it ends in a colon because a command follows.
diagnostics-app-log-journal = Стандартный поток ошибок. При запуске с рабочего стола он обычно попадает в журнал вашей сессии:

# Where the app's log goes on macOS; it ends in a colon because a command follows.
diagnostics-app-log-macos = Стандартный поток ошибок, который macOS не сохраняет. Чтобы прочитать его, закройте Concierge и запустите из терминала:

# Button that copies the whole diagnostics report to the clipboard.
diagnostics-copy-diagnostics = Копировать диагностику

# Note beside the Copy diagnostics button after a copy.
diagnostics-copied-note = Скопировано. Секреты и значения окружения, кроме PATH, не включены.

# Note beside the Copy diagnostics button before a copy.
diagnostics-copy-note = Для отчёта об ошибке. Секреты и значения окружения, кроме PATH, не включаются.

# Under the Restart button while the service restarts.
diagnostics-restart-asking = Перезапускаю службу…

# Under the Restart button while the daemon waits for working Tasks. { $count } is how many.
diagnostics-restart-waiting = Ожидание завершения задач перед перезапуском. Осталось: { $count }…

# Under the Restart button while the daemon restarts.
diagnostics-restart-restarting = Перезапуск…

# Under the Restart button when the restart failed. { $message } is why.
diagnostics-restart-failed = Не удалось перезапустить службу. { $message }

## Status words: one or two words with a coloured dot.

# Status word: the daemon answers.
diagnostics-word-running = Работает

# Status word: the app is connecting to the daemon.
diagnostics-word-connecting = Подключение

# Status word: the daemon doesn't answer.
diagnostics-word-not-reachable = Недоступен

# Status word: nothing is known yet or the daemon said nothing.
diagnostics-word-unknown = Неизвестно

# Status word: a Harness isn't installed on this Machine.
diagnostics-word-not-installed = Не установлен

# Status word: yes, signed in.
diagnostics-word-yes = Да

# Status word: no, not signed in.
diagnostics-word-no = Нет

# Status word: a sign-in is waiting for the user in the browser.
diagnostics-word-waiting = Ожидание

# Status word: a sign-in failed.
diagnostics-word-failed = Сбой

# Status word: something works.
diagnostics-word-available = Доступно

# Status word: something doesn't work here.
diagnostics-word-unavailable = Недоступно

# Status word: still asking.
diagnostics-word-checking = Проверка

# Status word: the global hotkey is turned off.
diagnostics-word-off = Выключено

## Status reasons: the sentence under a status word.

# Reason: the version of Claude Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-claude = Старше { $oldest }, самой старой версии, которую поддерживает Concierge. Обновите командой «claude update» или тем способом, которым устанавливали

# Reason: the version of Codex, Pi or Muse Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-harness = Старше { $oldest }, самой старой версии, которую поддерживает Concierge. Обновите тем способом, которым устанавливали

# The same, where the update is offered below. $oldest is the oldest version that works.
diagnostics-too-old-updatable = Старше { $oldest }, самой старой версии, которую поддерживает Concierge

# Reason under "Not installed". { $program } is the program's name, such as codex.
diagnostics-not-installed-reason = Concierge подхватит { $program }, как только он появится в PATH

# Reason under "Yes" for Pi: what signed in means for it.
diagnostics-pi-signed-in = Предлагает модели от ваших провайдеров

# Reason under "No": the sign-in button is above; the command follows after the colon.
diagnostics-sign-in-or-run = Войдите ниже или выполните в терминале:

# Reason when a Harness's program isn't installed. { $program } is its name.
diagnostics-program-missing = { $program } не установлен

# Reason when Claude Code isn't installed. "claude" is the program's name.
diagnostics-claude-missing = claude не установлен

# Reason under "Yes" for Claude Code. { $how } says how it is signed in.
diagnostics-signed-in-with = Через { $how }

# Reason while a sign-in waits. { $target } is the service signed in to.
diagnostics-sign-in-waiting = Вход в { $target } в браузере

# Reason under the portal's status when its keys can't be changed by the app.
diagnostics-portal-keys = Клавиши меняются в настройках рабочего стола

# Reason under "Off". { $switch } is an environment variable's name.
diagnostics-hotkey-off = Выключено через { $switch }

# Reason when the compositor has no layer shell.
diagnostics-layer-missing = В этом композиторе его нет, поэтому быстрая панель — обычное окно

# Reason when the display server is X11, which has no layer shell.
diagnostics-layer-x11 = В X11 его нет, поэтому быстрая панель — обычное окно
