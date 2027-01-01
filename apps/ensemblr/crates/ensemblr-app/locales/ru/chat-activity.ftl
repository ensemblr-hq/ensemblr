## The activity strip above the composer: the goal, the background work and the two popovers they open.

# The background trigger when the Harness lost contact and its tasks are unknown.
chat-activity-status-unknown = Статус неизвестен

# Why the trigger says [`STATUS_UNKNOWN`].
chat-activity-stale-tip = Ensemblr потерял связь с харнессом. В списке последние полученные данные; следующий отчёт их заменит.

# The lost-contact banner over the popover's list.
chat-activity-stale-banner = Последние данные. Ensemblr потерял связь с харнессом; следующий отчёт заменит эти строки.

# The lost-contact banner at one line; [`STALE_BANNER`] is its tooltip.
chat-activity-stale-banner-short = Последние данные. Связь с харнессом потеряна.

# The goal trigger's tooltip.
chat-activity-goal-tip = Показать цель

# The goal trigger's tooltip while the status is the last one reported.
chat-activity-goal-stale-tip = Показать цель. Харнесс не подтверждал этот статус с момента потери связи.

# The goal popover's title.
chat-activity-goal = Цель

# The trigger's line while a goal is set. $objective is the goal, on one line.
chat-activity-goal-line = Цель: { $objective }
# The background popover's title.
chat-activity-background = Фоновая работа

# The trigger's line while background work runs. $count is how many.
chat-activity-background-count = Фоновые задачи · { $count }
# The background trigger's label when nothing runs but its popover is still open for the last output.
chat-activity-none-running = Ничего не выполняется

# The goal trigger's label where no goal shows: the Harness may or may not have one, so it names no state.
chat-activity-goal-trigger = Цель

# The popover when no task runs and none is on show.
chat-activity-no-tasks = В фоне ничего не выполняется.

# The detail of a sub-agent: where its work is. A Claude Code Subagent has no chat of its own; its messages sit in this conversation under the call that launched it.
chat-activity-subagent-output = Его работа показана в этом диалоге, под его вызовом.

# The detail of a sub-agent beside its Show in conversation button, which already says where.
chat-activity-subagent-output-shown = Его работа показана под его вызовом.

# Scrolls the conversation to the call that launched a sub-agent.
chat-activity-show-in-conversation = Показать в диалоге

# [`SHOW_IN_CONVERSATION`]'s tooltip.
chat-activity-show-in-conversation-tip = Закрыть это окно и прокрутить диалог к вызову, запустившему суб-агента

# The expanded output's collapser.
chat-activity-show-fewer-lines = Показать меньше строк

# What a goal status means, for its tooltip. Case: GoalStatus::Active
chat-activity-goal-status-tip-the-harness-works-toward = Харнесс работает над достижением цели.

# What a goal status means, for its tooltip. Case: GoalStatus::Paused
chat-activity-goal-status-tip-the-goal-is-paused = Цель приостановлена. Возобновите её, чтобы продолжить.

# What a goal status means, for its tooltip. Case: GoalStatus::Blocked
chat-activity-goal-status-tip-the-harness-can-t = Харнесс не может продвинуться к цели.

# What a goal status means, for its tooltip. Case: GoalStatus::UsageLimited
chat-activity-goal-status-tip-the-goal-stopped-on = Работа над целью остановилась из-за лимита использования харнесса.

# What a goal status means, for its tooltip. Case: GoalStatus::BudgetLimited
chat-activity-goal-status-tip-the-goal-stopped-on-2 = Работа над целью остановилась из-за исчерпанного бюджета токенов.

# What a goal status means, for its tooltip. Case: GoalStatus::Complete
chat-activity-goal-status-tip-the-harness-reports-the = Харнесс сообщает, что цель достигнута.

# What a goal status means, for its tooltip. Case: GoalStatus::Other(_)
chat-activity-goal-status-tip-the-status-the-harness = Статус, о котором сообщил харнесс.

# The goal's labels in its popover.
chat-activity-objective = Формулировка

# The status row's label.
chat-activity-status = Статус

# The usage row's label.
chat-activity-usage = Использование

# The last reason's label.
chat-activity-last-reason = Последняя причина

# The goal's actions.
chat-activity-edit = Изменить

# Clear the goal.
chat-activity-clear = Сбросить

# Pause the goal.
chat-activity-pause = Приостановить

# Resume the goal.
chat-activity-resume = Возобновить

# Open the editor with no goal set.
chat-activity-set-goal = Задать цель

# The Edit button's tooltip.
chat-activity-edit-tip = Изменить формулировку

# The Clear button's tooltip.
chat-activity-clear-tip = Убрать цель. Харнесс перестанет работать над ней.

# The Pause button's tooltip.
chat-activity-pause-tip = Приостановить цель до тех пор, пока вы её не возобновите

# The Resume button's tooltip.
chat-activity-resume-tip = Продолжить работу над целью

# Why a goal action is off: the Harness has no goal of its own.
chat-activity-no-goal-support = У этого харнесса нет цели, которую можно менять отсюда.

# Why a goal action is off: a change is on its way.
chat-activity-goal-pending = Изменение цели уже отправляется.

# The goal popover with no goal.
chat-activity-no-goal = Цели нет

# The goal popover on a Harness that never reports a goal.
chat-activity-no-goal-unknown = Ensemblr не знает, задана ли цель. «Сбросить цель» убирает любую цель этого чата.

# The label of Clear where the goal can't be seen: it names what it clears.
chat-activity-clear-goal = Сбросить цель

# Clear's tooltip where the goal can't be seen: it still sends the clear.
chat-activity-clear-unknown-tip = Ensemblr не знает, задана ли цель. Сброс всё равно будет отправлен.

# The Set goal button's tooltip.
chat-activity-set-goal-tip = Дать агенту цель, к которой он будет стремиться

# The editor's title over a goal that exists.
chat-activity-edit-title = Изменить цель

# The Save button's tooltip.
chat-activity-save-tip = Задать это как цель

# The goal editor.
chat-activity-editor-objective-placeholder = Чего должен добиться агент?

# The budget field's label.
chat-activity-budget = Бюджет токенов

# The budget field's placeholder.
chat-activity-budget-placeholder = Без ограничений

# The budget field's unit, after its digits.
chat-activity-tokens-unit = токенов

# Save the goal.
chat-activity-save = Сохранить цель

# Back out of the editor.
chat-activity-cancel = Отмена

# The empty-objective message.
chat-activity-objective-required = Введите формулировку цели.

# The not-a-number message.
chat-activity-budget-invalid = Введите целое число токенов или оставьте поле пустым.

# A task's state, as a word. Case: BackgroundStatus::Running
chat-activity-state-running = Выполняется

# A task's state, as a word. Case: BackgroundStatus::Paused
chat-activity-state-paused = Пауза

# A task's state, as a word. Case: BackgroundStatus::Stopping
chat-activity-state-stopping = Остановка…

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Running
chat-activity-state-stale-last-seen-running = Последний раз выполнялась

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Paused
chat-activity-state-stale-last-seen-paused = Последний раз была на паузе

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Stopping
chat-activity-state-stale-last-seen-stopping = Последний раз останавливалась

# No output has arrived.
chat-activity-no-output = Вывода пока нет.

# The task has no output to read.
chat-activity-no-output-kind = У задач этого типа нет вывода.

# The tail is loading for the first time.
chat-activity-loading-output = Чтение вывода…

# The Harness can't read output.
chat-activity-no-read = Этот харнесс не умеет показывать вывод задачи.

# Nothing is selected.
chat-activity-select-a-task = Выберите задачу, чтобы увидеть её вывод.

# Opens a task's output tail.
chat-activity-show-output = Показать вывод

# The Copy button.
chat-activity-copy = Копировать

# The Copy button's tooltip.
chat-activity-copy-tip = Копировать показанный вывод

# The Copy button while earlier output was discarded: it copies the retained tail only.
chat-activity-copy-tail = Копировать конец

# Why Copy is off.
chat-activity-copy-off = Вывода для копирования пока нет.

# Why a stop or a goal change is off: Ensemblr lost contact with the Harness.
chat-activity-stale-off = Связь с харнессом потеряна, поэтому ничего нельзя отправить, пока она не восстановится.

# The footer's short reason while contact is lost: Stop is off.
chat-activity-stale-stop-note = Для остановки нужна связь с харнессом

# Why Stop is off: the task already ended.
chat-activity-task-ended = Эта задача уже завершена.

# The Stop button.
chat-activity-stop = Остановить

# The Stop button, while the stop is on its way.
chat-activity-stopping = Остановка…

# Why Stop is off: the Harness stops no single task.
chat-activity-no-stop-support = Этот харнесс не умеет останавливать отдельную задачу.

# Why Stop is off: the task has no stop of its own.
chat-activity-no-stop-task = Эту задачу нельзя остановить отдельно. Она завершится сама или при завершении сессии.

# Why Stop is off: a sub-agent ends with its turn.
chat-activity-no-stop-subagent = Суб-агента нельзя остановить отдельно. Он завершит работу в конце своего хода.

# Why Stop is off: it already runs.
chat-activity-stop-pending = Остановка уже отправляется.

# The Harness declined the stop.
chat-activity-stop-refused = Харнесс отказался остановить эту задачу.

# The stop's reply never came.
chat-activity-stop-unknown = Остановка отправлена, но результат неизвестен. Его покажет следующее обновление.

# A running task's name in a counted list; the trigger joins these with a dot. $count is how many.
chat-activity-count-running = выполняется: { $count }
chat-activity-count-stopping = останавливается: { $count }
chat-activity-count-paused = на паузе: { $count }
# The background trigger's label after contact was lost. $what is what the strip last counted.
chat-activity-last-seen = Последние данные: { $what }
# The compact goal trigger's tooltip. $status is the goal's status, $objective its objective.
chat-activity-goal-compact-tip = Показать цель. { $status }: { $objective }
# The compact background trigger's label. $count is how many tasks.
chat-activity-tasks = { $count ->
    [one] { $count } задача
    [few] { $count } задачи
    [many] { $count } задач
   *[other] { $count } задачи
}
# The background trigger's tooltip when nothing runs.
chat-activity-background-tip-none = Показать последнюю фоновую работу
# The background trigger's tooltip. $count is how many tasks.
chat-activity-background-tip = { $count ->
    [one] Показать { $count } фоновую задачу
    [few] Показать { $count } фоновые задачи
    [many] Показать { $count } фоновых задач
   *[other] Показать { $count } фоновой задачи
}
# The accessible name of the Stop button of a task. $name is the task.
chat-activity-stop-name = Остановить { $name }
# A long command output's expander. $count is how many lines it adds.
chat-activity-show-more-lines = { $count ->
    [one] Показать ещё { $count } строку
    [few] Показать ещё { $count } строки
    [many] Показать ещё { $count } строк
   *[other] Показать ещё { $count } строки
}
# A goal's status as the Harness reports it.
chat-activity-goal-active = Активна
chat-activity-goal-paused = Пауза
chat-activity-goal-blocked = Заблокирована
chat-activity-goal-usage-limited = Лимит использования
chat-activity-goal-budget-limited = Бюджет исчерпан
chat-activity-goal-complete = Достигнута
# Usage of a goal: Claude's iterations.
chat-activity-iterations = { $count ->
    [one] { $count } итерация
    [few] { $count } итерации
    [many] { $count } итераций
   *[other] { $count } итерации
}
# Usage of a goal: Codex's tokens. $used is a compact count such as 1.2k.
chat-activity-tokens = Токены: { $used }
# Usage of a goal: tokens against the budget. $used and $budget are compact counts.
chat-activity-tokens-of = Токены: { $used } из { $budget }
# A count in thousands. $number is such as 1.2 or 10; keep the suffix short.
chat-activity-compact-thousands = { $number } тыс.
# A count in millions. $number is such as 3.4; keep the suffix short.
chat-activity-compact-millions = { $number } млн
# A duration of whole seconds; keep it short.
chat-activity-elapsed-seconds = { $seconds } с
# A duration of whole minutes; keep it short.
chat-activity-elapsed-minutes = { $minutes } мин
# A duration of whole hours; keep it short.
chat-activity-elapsed-hours = { $hours } ч
# A duration of hours and minutes; keep it short.
chat-activity-elapsed-hours-minutes = { $hours } ч { $minutes } мин
# A kind of background work, as a word.
chat-activity-kind-subagent = Суб-агент
chat-activity-kind-shell = Оболочка
chat-activity-kind-monitor = Монитор
chat-activity-kind-workflow = Воркфлоу
chat-activity-kind-mcp-task = MCP-задача
# The tool a task ran last. $tool is the tool's name.
chat-activity-last-tool = Последний инструмент: { $tool }
# The note that a task's output tail was cut. $shown and $total are sizes such as 8 KB.
chat-activity-cut = Показаны последние { $shown } из { $total }.
# The same note when the harness didn't say how much output there was.
chat-activity-cut-unknown = Показан только конец вывода.
# A size in bytes.
chat-activity-bytes = { $count } Б
# A size in kilobytes. $number is such as 8 or 2.4.
chat-activity-kilobytes = { $number } КБ
# A size in megabytes. $number is such as 2.4.
chat-activity-megabytes = { $number } МБ
# The Copy button's tooltip while earlier output was discarded. $kept is the note on the cut, such as "Showing the last 8 KB of 3 MB".
chat-activity-copy-tail-tip = Копировать показанный вывод. { $kept }; более ранний вывод потерян.
# A stale row's age: how long ago the task started. $elapsed is such as 4m.
chat-activity-started-ago = Запущена { $elapsed } назад
# The Stop button's tooltip for a task. $name is the task.
chat-activity-stop-tip = Остановить «{ $name }». Ход и остальные задачи продолжатся.
# A failure of a request from the strip: the Harness can't do it.
chat-activity-failure-unsupported = Этот харнесс этого не поддерживает.
# A failure of a request from the strip: no Session is running.
chat-activity-failure-not-running = Сессия не запущена, поэтому спрашивать не у кого.
# The popover's key hints, joined with dots; keep each short.
chat-activity-key-select = ↑↓ выбор
chat-activity-key-show-output = ↵ показать вывод
chat-activity-key-stop = ⌫ остановить
chat-activity-key-close = Esc закрыть
