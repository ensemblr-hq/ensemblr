## The timeline: durations, counts, the work line, an answer's actions, picture placeholders and shell lines.

# A call that waits for the user's answer, beside its diamond. Keep it short.
ui-timeline-waiting-for-you = Ждёт вас

# How long a call took, under a second: less than a tenth of a second. "s" is seconds. Keep it short.
ui-timeline-duration-under-a-tenth = <0,1 с

# How long a call took under ten seconds, one decimal: "0.4s". $secs is whole seconds, $tenth one digit. Keep it short.
ui-timeline-duration-tenths = { $secs },{ $tenth } с

# How long a call took under a minute: "12s". Keep it short.
ui-timeline-duration-seconds = { $secs } с

# How long a call took under an hour: "2m 11s" (minutes, seconds). Keep it short.
ui-timeline-duration-minutes = { $minutes } мин { $secs } с

# How long a call took an hour or more: "1h 2m" (hours, minutes). Keep it short.
ui-timeline-duration-hours = { $hours } ч { $minutes } мин

# A turn's running clock under a minute: "12s". Keep it short.
ui-timeline-elapsed-seconds = { $secs } с

# A turn's running clock under an hour: "3m 05s". $secs is padded to two digits. Keep it short.
ui-timeline-elapsed-minutes = { $minutes } мин { $secs } с

# A turn's running clock of an hour or more: "1h 02m". $minutes is padded to two digits. Keep it short.
ui-timeline-elapsed-hours = { $hours } ч { $minutes } мин

# A count of tool calls in a work line: "4 tool calls".
ui-timeline-tool-calls = { $count ->
    [one] { $count } вызов инструмента
    [few] { $count } вызова инструмента
    [many] { $count } вызовов инструментов
   *[other] { $count } вызова инструмента
}

# A count of a sub-agent's steps: "14 steps".
ui-timeline-steps = { $count ->
    [one] { $count } шаг
    [few] { $count } шага
    [many] { $count } шагов
   *[other] { $count } шага
}

# A diff summary's head over the changed files: "3 files changed".
ui-timeline-files-changed = { $count ->
    [one] Изменён { $count } файл
    [few] Изменено { $count } файла
    [many] Изменено { $count } файлов
   *[other] Изменено { $count } файла
}

# The control under a folded file grid. With exactly two files it says both.
ui-timeline-show-all-files = { $count ->
    [2] Показать оба файла
   *[other] Показать все файлы ({ $count })
}

# The chip that ends a folded diff summary's row, for the files left out: "9 more". No "+", which would read as an added-lines count. Keep it short.
ui-timeline-more-files = ещё { $count }

# The control under a file grid shown whole, which folds it again. Keep it short.
ui-timeline-show-fewer = Показать меньше

# The tooltip of a file grid's controls once it shows whole.
ui-timeline-fold-files = Свернуть до первой строки

# A settled turn's work line: "Worked for 9s · 4 tool calls". $time is a stopwatch time, $calls the tool-call count.
ui-timeline-worked = Работал { $time } · { $calls }

# What failed on the way, after the work line's headline: "1 failed". Keep it short.
ui-timeline-failed = сбоев: { $count }

# What an image read's placeholder says while its picture is found.
ui-timeline-loading = Загрузка…

# A picture's size in pixels: "1920 × 1080".
ui-timeline-pixels = { $width } × { $height }

# A thinking block's line once it is done and its length isn't known.
ui-timeline-thought = Размышление

# A thinking block's line once it is done: "Thought for 12s". $time is a duration.
ui-timeline-thought-for = Размышлял { $time }

# A sub-agent card's facts: "14 steps · 2m 11s". $steps is the step count, $time a stopwatch time.
ui-timeline-sub-agent-facts = { $steps } · { $time }

# The tooltip of the Stop button on a running Subagent's row, which stops that one alone.
ui-timeline-stop-sub-agent = Остановить этого суб-агента

# The button on the line of a shell command that holds the turn: the command goes on beside the conversation.
ui-timeline-move-to-background = Перевести в фон
# The tooltip of that button: what a press does.
ui-timeline-move-to-background-tip = Команда продолжит выполняться, а агент — свою работу.

# The task list's line: "Tasks · 3 of 7 done".
ui-timeline-tasks = Задачи · выполнено { $done } из { $all }

# A test run's line when nothing failed: "612 passed".
ui-timeline-tests-passed = пройдено: { $passed }

# A test run's line when some failed: "612 passed · 2 failed".
ui-timeline-tests-passed-failed = пройдено: { $passed } · не пройдено: { $failed }

# A rate limit's line while it counts down: "Resets in 1:42:10". $left is the countdown clock.
ui-timeline-resets-in = Сброс через { $left }

# What an answer cut short by a stop ends with.
ui-timeline-stopped = Остановлено до завершения.

# What a prompt on its way says under it.
ui-timeline-sending = Отправка…

# The label over a call's raw input in the plain preset. Keep it short.
ui-timeline-details = Подробности

# The label over an opened call's input. Keep it short.
ui-timeline-input = Ввод

# The label over an opened call's output. Keep it short.
ui-timeline-output = Вывод

# What a call cut to its start says under it.
ui-timeline-shown-first = Показаны первые 2 КБ.

# A long prompt's way to the rest. Keep it short.
ui-timeline-show-more = Показать больше

# A long prompt's way back to its start. Keep it short.
ui-timeline-show-less = Показать меньше

# The final answer's copy button. Keep it short.
ui-timeline-copy = Копировать

# The final answer's copy button once pressed. Keep it short.
ui-timeline-copied = Скопировано

# The final answer's menu row that copies it without Markdown.
ui-timeline-copy-plain = Копировать как обычный текст

# The tooltip of the final answer's menu of other ways to copy.
ui-timeline-more-copy = Другие способы копирования

# A checkpoint's action, which restores the chat to it. Keep it short.
ui-timeline-restore = Восстановить

# The tooltip of Restore on a diff summary's head: what the press does to the files.
ui-timeline-restore-tip = Вернуть файлы к состоянию перед этим ходом

# A branchable prompt's action. Keep it short.
ui-timeline-branch = Ответвить отсюда

# The tooltip of a prompt's branch action: what the press makes.
ui-timeline-branch-tip = Ответвить отсюда: новая ветка сессии сохранит чат до этого промпта

# The accessible description of a prompt's branch action.
ui-timeline-branch-description = Открывает ветку сессии в новой вкладке и сохраняет чат до этого промпта

# Shown when a Session branch didn't open, before the reason.
ui-timeline-branch-failed = Не удалось ответвить отсюда

# Asks again for a Session branch that didn't open. Keep it short.
ui-timeline-try-again = Повторить

# The tooltip and accessible name of a control that focuses the chat tab called $title.
ui-timeline-focus-tab = Перейти к «{ $title }»
ui-timeline-open-in-tab = Открыть во вкладке
ui-timeline-open-file-in-tab = Открыть { $path } во вкладке

# What a Question the user left unanswered says in an answered-questions panel.
ui-timeline-no-answer = Без ответа

# A picture placeholder's reason when the file is gone.
ui-timeline-picture-no-file = Такого файла нет.

# A picture placeholder's reason when the picture is past the size caps.
ui-timeline-picture-too-large = Он слишком велик для предпросмотра.

# A picture placeholder's reason when the file doesn't decode.
ui-timeline-picture-unreadable = Не удалось прочитать как изображение.

# A picture placeholder's reason when what came back was a link, not a picture.
ui-timeline-picture-not-a-picture = Это не изображение.

# A shell call's whole line while it runs: "Running git status". $target is the command's name.
ui-timeline-shell-running = Выполняю { $target }

# A shell call's whole line once done: "Ran git status". $target is the command's name.
ui-timeline-shell-ran = Выполнил { $target }

# A shell call's whole line while it runs, when its command can't be summed up.
ui-timeline-shell-running-a-command = Выполняю команду

# A shell call's whole line once done, when its command can't be summed up.
ui-timeline-shell-ran-a-command = Выполнил команду
## Timeline: how the Session's tool calls, file tiles and sub-agent cards draw.

# Hover tip on an opened image read's picture preview; says what a click does.
ui-timeline-draw-open-picture = Открыть в программе просмотра изображений

# Small label over a sub-agent card's result when the sub-agent's call was refused; also over a tool line's refused result. Keep it to one word.
ui-timeline-draw-refused = Отказано

# Small label over a sub-agent card's result when the call succeeded. Keep it to one word.
ui-timeline-draw-result = Результат

# Small label on a tool line whose call the user stopped. Keep it to one word.
ui-timeline-draw-stopped = Остановлено

# Tooltip of the chevron button on a file card that folds the first lines of the file away.
ui-timeline-draw-hide-first-lines = Скрыть первые строки

# Tooltip of the chevron button on a file card that unfolds the first lines of the file.
ui-timeline-draw-show-first-lines = Показать первые строки

# Label of the quiet button on an opened Markdown file's card while the source shows; it switches to the formatted view. Keep it short.
ui-timeline-draw-formatted = С оформлением

# Tooltip of the "Formatted" button.
ui-timeline-draw-show-formatted = Показать с оформлением

# Label of the quiet button on an opened Markdown file's card while the formatted view shows; it switches to the source. Keep it short.
ui-timeline-draw-source = Исходный текст

# Tooltip of the "Source" button.
ui-timeline-draw-show-source = Показать исходный текст

# Muted note under a file card's first lines, saying the card shows only the start of the file.
ui-timeline-draw-showing-start = Показано начало. Откройте файл, чтобы прочитать его целиком.
## Dictation: the microphone button, its status line and the speech-model download. Model picker: the composer's model chooser.

# Composer status line, before the first speech-model download. { $size } is the model's size, such as "503 MB".
ui-dictation-download-question = Скачать речевую модель ({ $size })? Она останется на этом компьютере.

# The speech model's name in Settings. A product name; keep it as it is.
# Same as English.
ui-dictation-model-cohere = Cohere Transcribe 2 Nano

# The line under that name: every language the model hears.
ui-dictation-model-cohere-about = Арабский, китайский, нидерландский, английский, французский, немецкий, греческий, итальянский, японский, корейский, польский, португальский, испанский и вьетнамский.

# The other speech model's name in Settings. "Whisper" is a product name.
# Same as English.
ui-dictation-model-whisper = Whisper base

# The line under that name.
ui-dictation-model-whisper-about = Только английский.

# Status line while a recording is transcribed.
ui-dictation-transcribing = Расшифровка…

# Status line while the microphone starts.
ui-dictation-starting = Включение микрофона…

# Tooltip of the microphone button when another composer is dictating.
ui-dictation-tip-in-use = Диктовка используется в другом поле ввода

# Tooltip of the microphone button while recording. Enter is a key name.
ui-dictation-tip-finish = Закончить диктовку (Enter)

# Tooltip of the microphone button while the microphone starts. Esc is a key name.
ui-dictation-tip-stop = Выключить микрофон (Esc)

# Tooltip of the microphone button when idle.
ui-dictation-tip-dictate = Диктовать

# Button in the status line that dismisses the download question; keep it short.
ui-dictation-not-now = Не сейчас

# Button in the status line that starts the speech-model download; keep it short.
ui-dictation-download = Скачать

# Status line while this composer downloads the speech model.
ui-dictation-downloading = Скачивание речевой модели…

# Same, with progress. $progress is like "12 of 78 MB".
ui-dictation-downloading-progress = Скачивание речевой модели… { $progress }

# Status line while another composer downloads the speech model.
ui-dictation-downloading-elsewhere = Речевая модель уже скачивается…

# Same, with progress. $progress is like "12 of 78 MB".
ui-dictation-downloading-elsewhere-progress = Речевая модель уже скачивается… { $progress }

# Button that stops the speech-model download; keep it short.
ui-dictation-cancel = Отмена

# Status line while recording; the elapsed time follows it.
ui-dictation-listening = Слушаю

# Hint beside the recording time. Enter and Esc are key names.
ui-dictation-listening-keys = Enter — закончить · Esc — отмена

# Tooltip of the button that closes a dictation error.
ui-dictation-close = Закрыть

# Download progress in megabytes. $downloaded and $total are whole numbers.
ui-dictation-progress = { $downloaded } из { $total } МБ

# A size in megabytes. $megabytes is a whole number.
ui-dictation-size = { $megabytes } МБ

# Model picker: placeholder of the search field.
ui-model-picker-search = Поиск моделей

# Model picker: tooltip of the Favorites tab in the rail.
ui-model-picker-favorites = Избранное

# Model picker: heading of the thinking-levels column.
ui-model-picker-thinking = Размышление

# Model picker: tag on a model's default thinking level; keep it short.
ui-model-picker-default = По умолчанию

# Model picker: title of the empty Favorites tab.
ui-model-picker-no-favorites = В избранном пока пусто

# Model picker: the line under the empty Favorites title.
ui-model-picker-no-favorites-line = Отметьте модель звёздочкой, чтобы она была здесь.

# Model picker: shown in the levels column for a model without thinking levels.
ui-model-picker-no-levels = У этой модели нет уровней размышления.

# Model picker footer: the normal-speed segment; keep it short.
ui-model-picker-standard = Обычный

# Model picker footer: the fast-mode segment; keep it short.
ui-model-picker-fast = Быстрый

# Model picker: tooltip of an unstarred model's star.
ui-model-picker-star = Добавить в избранное

# Model picker: tooltip of a starred model's star.
ui-model-picker-unstar = Убрать из избранного

# Model picker: a Harness tab with no models yet. $harness is the Harness name.
ui-model-picker-no-models = Модели { $harness } появятся после его запуска

# Model picker: the list when the search matches nothing. $query is what the user typed.
ui-model-picker-no-match = Нет моделей, подходящих под «{ $query }»
## Shared parts: Markdown chrome (charts, pictures, tables, code), command boxes, dialogs, composer frame

# Under a chart block whose JSON could not be drawn.
ui-markdown-chart-undrawn = Не удалось нарисовать этот график.

# Chart toolbar button that switches to the numbers as a table; keep it short.
ui-markdown-chart-view-data = Данные

# Tooltip of the "View data" button.
ui-markdown-chart-view-data-tip = Показать числа в виде таблицы

# Chart toolbar button, shown while the table is open, that goes back to the chart; keep it short.
ui-markdown-chart-view-chart = График

# Tooltip of the "View chart" button.
ui-markdown-chart-view-chart-tip = Снова показать график

# Tooltip of the chart's copy button: copies the chart's numbers.
ui-markdown-chart-copy-data = Копировать данные

# Tooltip of the chart's copy button right after it copied.
ui-markdown-chart-copied = Скопировано

# Button on a picture placeholder that loads a picture from the web; keep it short.
ui-markdown-picture-load-image = Загрузить

# Placeholder text while a picture is on its way.
ui-markdown-picture-loading = Загрузка…

# Tooltip of the play button over a video preview: opens the video in the user's player.
ui-markdown-picture-play = Воспроизвести в вашем видеоплеере

# Tooltip of a picture preview: opens the file in the user's image viewer.
ui-markdown-picture-open = Открыть в программе просмотра изображений

# Placeholder reason when the app draws no pictures from the web or files.
ui-markdown-media-not-shown = Изображения здесь пока не показываются.

# Tooltip of a table's copy button right after it copied.
ui-markdown-table-copied = Скопировано

# Tooltip of a table's copy button: copies the table as Markdown.
ui-markdown-table-copy = Копировать таблицу

# Label and tooltip of a code block's copy button right after it copied; keep it short.
ui-markdown-code-copied = Скопировано

# Tooltip of a code block's copy button.
ui-markdown-code-copy = Копировать код

# Tooltip of the copy icon inside a box that holds a terminal command.
ui-commands-copy-command = Копировать команду

# Tooltip of the copy icon inside a box that holds a short code, such as a one-time sign-in code.
ui-commands-copy-code = Копировать код

# Italic note under a warning when a question was left without an answer.
ui-parts-no-answer = Без ответа

# Tooltip of a dialog's close button.
ui-dialog-close = Закрыть

# Hint the composer frame shows while files are dragged over it.
ui-composer-drop = Отпустите, чтобы прикрепить

# Text of a dialog's Cancel button. Keep it short.
ui-dialog-cancel = Отмена

# A Connector's setting: the agent uses it. Keep it short.
ui-setting-allowed = Разрешено

# A Connector's setting: every call asks first. Keep it short.
ui-setting-ask-first = Спрашивать

# A Connector's setting: the agent doesn't get it. Keep it short.
ui-setting-off = Выключено

# The Sandboxed Access level's name. Keep it short.
ui-access-sandboxed = В песочнице

# The Folder access Access level's name. Keep it short.
ui-access-folder-access = Доступ к папкам

# The Home access Access level's name. Keep it short.
ui-access-home-access = Доступ к домашней папке

# The Full access Access level's name. Keep it short.
ui-access-full-access = Полный доступ

# The Browser control Grant's name. Keep it short.
ui-grant-browser-control = Управление браузером

# The Computer use Grant's name. Keep it short.
ui-grant-computer-use = Управление компьютером

# A thinking level's name: Low. Keep it short.
ui-thinking-low = Низкий

# A thinking level's name: Medium. Keep it short.
ui-thinking-medium = Средний

# A thinking level's name: High. Keep it short.
ui-thinking-high = Высокий

# A thinking level's name: Extra high. Keep it short.
ui-thinking-extra-high = Очень высокий

# A thinking level's name: Max. Keep it short.
ui-thinking-max = Максимальный

## About's trade mark row.

# The row's label in About. Keep it short.
ui-trade-mark-label = Товарный знак

# The row's value. $number is the mark's number in the EU register, $owner its owner's name. Name the EU, and never use the ® symbol.
ui-trade-mark-notice = Товарный знак Ensemblr зарегистрирован в Европейском союзе (№ { $number }). Правообладатель: { $owner }.

# Why signing in to Claude Code failed. `claude auth login` is a command: keep it as it is.
# Its program, $program, is in none of the $directories directories searched.
ui-claude-sign-in-not-found = { $directories ->
    [one] Не удалось найти { $program } в { $directories } каталоге.
    [few] Не удалось найти { $program } в { $directories } каталогах.
    [many] Не удалось найти { $program } в { $directories } каталогах.
   *[other] Не удалось найти { $program } в { $directories } каталога.
}
# Its program, the file $program, couldn't be started. $detail is the system's own message.
ui-claude-sign-in-not-launched = Не удалось запустить { $program }: { $detail }
# It ended with an exit code, having printed $said last.
ui-claude-sign-in-exited-saying = Вход не завершён. Попробуйте снова. (claude auth login, код выхода { $code }: { $said })
# It ended with an exit code and printed nothing.
ui-claude-sign-in-exited = Вход не завершён. Попробуйте снова. (claude auth login, код выхода { $code })
# It was stopped, having printed $said last.
ui-claude-sign-in-stopped-saying = Вход не завершён. Попробуйте снова. (claude auth login остановлен: { $said })
# It was stopped and had printed nothing.
ui-claude-sign-in-stopped = Вход не завершён. Попробуйте снова. (claude auth login остановлен)
# Nobody finished in the browser in time.
ui-claude-sign-in-timed-out = { $minutes ->
    [one] Вход не завершили за { $minutes } минуту, поэтому ожидание прекращено.
    [few] Вход не завершили за { $minutes } минуты, поэтому ожидание прекращено.
    [many] Вход не завершили за { $minutes } минут, поэтому ожидание прекращено.
   *[other] Вход не завершили за { $minutes } минуты, поэтому ожидание прекращено.
}
# Ensemblr can't tell how it ended. $detail is the system's own message.
ui-claude-sign-in-lost-track = Состояние входа больше не известно: { $detail }
