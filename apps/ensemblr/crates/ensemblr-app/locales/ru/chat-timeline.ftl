## The timeline's rows, cards, notices and every failure's sentence and next step.

# A thinking block still being written.
chat-timeline-thinking = Размышление

# The working row, while the turn writes its answer.
chat-timeline-writing = Пишет

# The working row, while a call's input is being written.
chat-timeline-preparing = Готовит вызов инструмента

# The working row, while a call of its kind runs.
chat-timeline-running-command = Выполняет команду

# See [`RUNNING_COMMAND`].
chat-timeline-reading = Читает

# See [`RUNNING_COMMAND`].
chat-timeline-editing = Редактирует

# See [`RUNNING_COMMAND`].
chat-timeline-searching = Ищет

# See [`RUNNING_COMMAND`].
chat-timeline-on-the-web = Ищет в интернете

# See [`RUNNING_COMMAND`].
chat-timeline-subagent-at-work = Работает суб-агент

# The working row, when nothing says more.
chat-timeline-working = Работает

# A prompt's menu item and button.
chat-timeline-branch = Создать ветку отсюда

# The right click menu's items.
chat-timeline-copy = Копировать

chat-timeline-select-all = Выделить всё

# Under a prompt sent into a running turn.
chat-timeline-steered = Отправлено, пока агент работал

# An open Subagent card with nothing to show yet.
chat-timeline-nothing-yet = Результата пока нет.

# An open Subagent card that was stopped before it reported.
chat-timeline-stopped-early = Остановлен, не успев ничего сообщить.

# Questions that wait.
chat-timeline-waiting-answer = Ждёт вашего ответа

# A permission request the Harness withdrew.
chat-timeline-withdrawn = Отозван

# A Question left unanswered.
chat-timeline-no-answer = Нет ответа

# An interrupted turn, as a notice.
chat-timeline-you-stopped = Вы остановили ход

# The timeline, to a screen reader.
chat-timeline-timeline = Лента

# How the user answered a permission request. Case: ApprovalAnswer::Allow
chat-timeline-answered-allowed = Разрешено

# How the user answered a permission request. Case: ApprovalAnswer::AllowForSession
chat-timeline-answered-allowed-for-this-session = Разрешено для этой сессии

# How the user answered a permission request. Case: ApprovalAnswer::Deny
chat-timeline-answered-denied = Отклонено

# What a notice says. Case: SessionNotice::Compacted
chat-timeline-notice-context-compacted = Контекст сжат

# What a notice says. Case: SessionNotice::SteerQueued
chat-timeline-notice-your-message-waits-in = Ваше сообщение ждёт в очереди: ход не смог его принять

# What a notice says. Case: SessionNotice::PlanSubmitted
chat-timeline-notice-plan-submitted-for-your = План отправлен на вашу проверку

# What a notice says. Case: SessionNotice::CheckpointFailed
chat-timeline-notice-this-turn-has-no = У этого хода нет контрольной точки: её не удалось записать

# What a notice says. Case: SessionNotice::CheckpointRestored
chat-timeline-notice-files-restored-to-an = Файлы возвращены к прежней контрольной точке

# What a notice says. Case: SessionNotice::LinkedDirectoriesApplied
chat-timeline-notice-linked-directories-updated = Прикреплённые директории обновлены

# What a command's output is headed when the Harness names no command.
chat-timeline-command-output = Вывод команды

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, _, _, true)
chat-timeline-mode-change-switched-to-plan-mode = Включён режим плана · AFK выключен

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, ..)
chat-timeline-mode-change-switched-to-plan-mode-2 = Включён режим плана

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, true, _)
chat-timeline-mode-change-switched-to-afk-plan = Включён AFK · режим плана выключен

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, ..)
chat-timeline-mode-change-switched-to-afk = Включён AFK

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, true, _)
chat-timeline-mode-change-plan-mode-off = Режим плана выключен

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, true)
chat-timeline-mode-change-afk-off = AFK выключен

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, false)
chat-timeline-mode-change-plan-mode-and-afk = Режим плана и AFK выключены

# The Session's Harness by name, once its summary came. Case: agent.map_or
chat-timeline-agent-name-the-agent = Агент

# The Continue at reset switch's tooltip.
chat-timeline-continue-at-reset-tip = Сам отправит «Продолжить» через полминуты после сброса лимита. Если вы отправите что-то раньше, он выключится.

# A recovery's button. Case: Recovery::Retry
chat-timeline-recovery-retry = Повторить

# A recovery's button. Case: Recovery::EditPrompt
chat-timeline-recovery-edit-prompt = Изменить промпт

# A recovery's button. Case: Recovery::ChangePermissionMode
chat-timeline-recovery-change-permission-mode = Изменить режим разрешений

# A recovery's button. Case: Recovery::SignIn
chat-timeline-recovery-sign-in = Войти

# A recovery's button. Case: Recovery::SwitchModel
chat-timeline-recovery-switch-model = Сменить модель

# A recovery's button. Case: Recovery::NewSession
chat-timeline-recovery-new-session = Новая сессия

# A recovery's button. Case: Recovery::StatusPage
chat-timeline-recovery-open-status-page = Открыть страницу статуса

# A recovery's button. Case: Recovery::OpenDiagnostics
chat-timeline-recovery-open-diagnostics = Открыть диагностику

# A recovery's button. Case: Recovery::OpenSetup
chat-timeline-recovery-open-setup = Открыть настройку

# A recovery's button. Case: Recovery::OpenConnectors
chat-timeline-recovery-open-connectors = Открыть коннекторы

# A recovery's button. Case: Recovery::Restart
chat-timeline-recovery-restart = Перезапустить

# A recovery's button. Case: Recovery::TurnOffPlanMode
chat-timeline-recovery-turn-plan-mode-off = Выключить режим плана

# A recovery's button. Case: Recovery::TurnOffAfk
chat-timeline-recovery-turn-afk-off = Выключить AFK

# The Continue button's label while a Continue at reset is armed.
chat-timeline-continue-now = Продолжить сейчас

# The empty tab's second line, before the branch it works on.
chat-timeline-works-on = Работает в ветке

# The empty tab when no Harness can take a message.
chat-timeline-no-agent = Нет готового агента: установите его и войдите.

# Why the user is asked. Case: AskReason::ApprovalRequired
chat-timeline-why-this-workspace-asks-before = Это рабочее пространство спрашивает перед записью инструментом.

# Why the user is asked. Case: AskReason::OutsideWorkspace
chat-timeline-why-it-would-write-outside = Запись пошла бы за пределы рабочего пространства.

# Why the user is asked. Case: AskReason::ConnectorAskFirst
chat-timeline-why-you-set-this-connector = Вы настроили этот коннектор на «Спрашивать».

# The approval card's buttons.
chat-timeline-allow = Разрешить

chat-timeline-allow-for-session = Разрешить для этой сессии

chat-timeline-deny = Отклонить

# Under a Question that takes several options.
chat-timeline-pick-several = Можно выбрать несколько

# The field under the options.
chat-timeline-something-else = Другое…

# Opens the note.
chat-timeline-add-note = Добавить заметку

# The question card's buttons.
chat-timeline-decline = Отказаться

chat-timeline-back = Назад

# The last step's tab.
chat-timeline-review = Проверка

# After a first Esc.
chat-timeline-esc-again = Нажмите Esc ещё раз, чтобы отказаться

# The answers didn't reach the agent.
chat-timeline-not-sent = Не удалось отправить ответы. Повторите попытку.

# An approval's answer didn't reach the agent.
chat-timeline-approval-not-sent = Не удалось отправить ответ. Выберите ещё раз.

# What the button that goes on says. Case: Next::Question
chat-timeline-next-next = Далее

# What the button that goes on says. Case: Next::Review
chat-timeline-next-review = Проверка

# What the button that goes on says. Case: Next::SendOne
chat-timeline-next-send-answer = Отправить ответ

# What the button that goes on says. Case: Next::SendAll
chat-timeline-next-send-answers = Отправить ответы

# What Enter does, in a key hint. Case: Next::Question
chat-timeline-enter-hint-next = далее

# What Enter does, in a key hint. Case: Next::Review
chat-timeline-enter-hint-review = проверка

# What Enter does, in a key hint. Case: Next::SendOne | Next::SendAll
chat-timeline-enter-hint-send = отправить

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-it-didn-t-say = Время сброса лимита не указано. Проверьте тариф и оплату.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-check-the-plan-and = Проверьте тариф и оплату, затем продолжите.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-change-the-prompt-and = Измените промпт и отправьте его снова.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-sends-the-prompt = «Повторить» отправит промпт ещё раз.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-the-provider-says-why = Причину называет провайдер в подробностях. Повторите, когда это будет устранено.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-in-a-moment = Повторите через минуту.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-switch-to-another-model = Выберите другую модель и повторите.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-shorten-the-prompt-or = Сократите промпт или начните новую сессию.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-picks-up-where = «Продолжить» возобновит с места остановки, либо измените промпт.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-carries-on-or = «Продолжить» продолжит работу, а «Повторить» отправит промпт ещё раз.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-run-pi-in-a = Запустите pi в терминале, введите /login и повторите.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-sign-in-then-retry = Войдите и повторите.

# The working row, while an MCP server's tool runs. $server is the server's name.
chat-timeline-using = Использует { $server }
# Why a test run failed. $count is how many tests.
chat-timeline-tests-failed = { $count ->
    [one] Не пройден { $count } тест
    [few] Не пройдено { $count } теста
    [many] Не пройдено { $count } тестов
   *[other] Не пройдено { $count } теста
}

# The head of a panel of Questions the user left unanswered. $total is how many.
chat-timeline-questions-left = { $total ->
    [one] Вы оставили без ответа { $total } вопрос
    [few] Вы оставили без ответа { $total } вопроса
    [many] Вы оставили без ответа { $total } вопросов
   *[other] Вы оставили без ответа { $total } вопроса
}
# The head of a panel of Questions the user answered.
chat-timeline-questions-answered = { $total ->
    [one] Вы ответили на { $total } вопрос
    [few] Вы ответили на { $total } вопроса
    [many] Вы ответили на { $total } вопросов
   *[other] Вы ответили на { $total } вопроса
}
# The head of a panel of Questions with some answered. $answered of $total.
chat-timeline-questions-answered-of = { $total ->
    [one] Вы ответили на { $answered } из { $total } вопроса
    [few] Вы ответили на { $answered } из { $total } вопросов
    [many] Вы ответили на { $answered } из { $total } вопросов
   *[other] Вы ответили на { $answered } из { $total } вопроса
}
# The head of a panel of Questions the user dismissed.
chat-timeline-questions-dismissed = { $total ->
    [one] Вы отклонили { $total } вопрос
    [few] Вы отклонили { $total } вопроса
    [many] Вы отклонили { $total } вопросов
   *[other] Вы отклонили { $total } вопроса
}
# The head of a panel of Questions the agent withdrew.
chat-timeline-questions-withdrawn = { $total ->
    [one] Отозван { $total } вопрос
    [few] Отозвано { $total } вопроса
    [many] Отозвано { $total } вопросов
   *[other] Отозвано { $total } вопроса
}

# A notice: compacting the conversation failed.
chat-timeline-compaction-failed = Не удалось сжать диалог
# A notice: a Connector failed to start. $name is the Connector.
chat-timeline-connector-failed = Коннектор { $name } не запустился
# A notice: a Connector needs a sign-in. $name is the Connector.
chat-timeline-connector-needs-sign-in = Коннектору { $name } нужен ваш вход
# A Harness warning's headline by where it came from.
chat-timeline-warning-hook = Хук сообщил о проблеме
chat-timeline-warning-extension = Расширение сообщило о проблеме
chat-timeline-warning-config = Предупреждение о конфигурации
chat-timeline-warning-harness = Агент выдал предупреждение
# A Harness warning with a name. $what is the headline, $name what it names.
chat-timeline-warning-named = { $what }: { $name }

# The one notice for two or more Connectors that failed to start. $count is how many.
chat-timeline-connectors-failed = Не запустились коннекторы: { $count }
# The one notice for two or more Connectors that need a sign-in. $count is how many.
chat-timeline-connectors-sign-in = Нужен вход для коннекторов: { $count }
# The one notice for Connectors down for both reasons. $total are down, $sign_in need a sign-in, $failed failed to start.
chat-timeline-connectors-both = Не работают коннекторы: { $total }. Нужен вход: { $sign_in }, не запустились: { $failed }
# One Connector's line in the notice's Details. $name is the Connector.
chat-timeline-connector-line-sign-in = { $name } (нужен ваш вход)
chat-timeline-connector-line-failed = { $name } (не запустился)

# A goal notice. $objective is the goal.
chat-timeline-goal-set = Цель задана: { $objective }
chat-timeline-goal-cleared = Цель сброшена
chat-timeline-goal-reached = Цель достигнута
chat-timeline-goal-paused = Цель приостановлена
chat-timeline-goal-resumed = Цель возобновлена

# What a kind of background work is called, lowercase, inside a sentence.
chat-timeline-kind-subagent = суб-агент
chat-timeline-kind-shell = команда оболочки
chat-timeline-kind-monitor = монитор
chat-timeline-kind-workflow = воркфлоу
chat-timeline-kind-mcp-task = MCP-задача
# A kind of background work the app doesn't know. $name is what the Harness called it.
chat-timeline-kind-other = задача ({ $name })
# The line of background work that started, by kind.
chat-timeline-started-subagent = Запущен суб-агент
chat-timeline-started-shell = Запущена команда оболочки
chat-timeline-started-monitor = Запущен монитор
chat-timeline-started-workflow = Запущен воркфлоу
chat-timeline-started-mcp-task = Запущена MCP-задача
# The line of background work of an unknown kind that started. $name is what the Harness called it.
chat-timeline-started-other = Запущена задача ({ $name })
# How a background task ended, lowercase, after its kind.
chat-timeline-outcome-completed = завершено
chat-timeline-outcome-stopped = остановлено
chat-timeline-outcome-failed = сбой
chat-timeline-outcome-replaced = заменено
# The line of background work that ended. $kind is its kind and $outcome how it ended, as words.
chat-timeline-background-ended = { $kind }: { $outcome }

# A failed turn's sentence. $agent is the Session's Harness, or "The agent" when unknown.
chat-timeline-failure-rate-limit = { $agent }: достигнут лимит запросов тарифа.
chat-timeline-failure-billing = Аккаунт провайдера не может оплатить этот ход.
chat-timeline-failure-refusal = Модель отказалась отвечать.
# $status is the exit status of its process.
chat-timeline-failure-crash-status = { $agent } остановился: его процесс завершился со статусом { $status }.
chat-timeline-failure-crash-killed = { $agent } остановился: его процесс был принудительно завершён.
chat-timeline-failure-disconnected = { $agent } потерял связь с провайдером.
chat-timeline-failure-not-signed-in = { $agent }: вход не выполнен.
chat-timeline-failure-other = Ход завершился сбоем.
chat-timeline-failure-account-blocked = Провайдер { $agent } заблокировал этот аккаунт.
chat-timeline-failure-provider-unavailable = Провайдер { $agent } недоступен.
chat-timeline-failure-invalid-request = Провайдер отклонил запрос.
chat-timeline-failure-model-unavailable = Модель недоступна для этого аккаунта.
chat-timeline-failure-context-full = Диалог больше не помещается в контекстное окно модели.
# The sentence for a turn that hit a limit.
chat-timeline-limit-output = Модель достигла лимита вывода для этого хода.
chat-timeline-limit-turns = { $agent }: достигнут лимит ходов.
chat-timeline-limit-spend = { $agent }: достигнут лимит расходов на этот ход.
chat-timeline-limit-attempts = { $agent }: попытки закончились.
# The sentence for a turn that was cancelled.
chat-timeline-cancelled-harness = { $agent } отменил ход.
chat-timeline-cancelled-hook = Хук остановил ход.
# The second line of a rate-limit row whose reset has passed. $time is a clock time.
chat-timeline-reset-passed = Сброс был в { $time }.

# A tool call the daemon refused without asking, and why. $tool is the tool.
chat-timeline-refused-read-only = Вызов { $tool } отклонён: это рабочее пространство только для чтения.
chat-timeline-refused-plan-mode = Вызов { $tool } отклонён: был включён режим плана, а он только читает.
chat-timeline-refused-unvouched = Вызов { $tool } отклонён: Ensemblr не может поручиться за этот инструмент.
chat-timeline-refused-afk = Вызов { $tool } отклонён: был включён AFK, и ждать вас было некому.
chat-timeline-refused-afk-history = Вызов { $tool } отклонён: был включён AFK, а он делает merge или переписывает историю.
chat-timeline-refused-compute-queue = Вызов { $tool } отклонён: тяжёлые команды идут через очередь вычислений.
chat-timeline-refused-harness-launch = Вызов { $tool } отклонён: агенты запускают других агентов как сессии Ensemblr.
chat-timeline-refused-linked-directory = Вызов { $tool } отклонён: прикреплённые директории доступны только для чтения.
chat-timeline-refused-other-worktree = Вызов { $tool } отклонён: агент дочернего worktree пишет только в своём worktree.
chat-timeline-refused-not-planning = Вызов { $tool } отклонён: режим плана выключен.
chat-timeline-refused-plan-enter = Вызов { $tool } отклонён: режим плана включаете только вы.
chat-timeline-refused-descendant = Вызов { $tool } отклонён: планы отправляет и вопросы задаёт только главный агент.
chat-timeline-refused-unreachable = Вызов { $tool } отклонён: Ensemblr не смог его проверить.
chat-timeline-refused-connector-off = Вызов { $tool } отклонён: вы выключили его коннектор для этой сессии.
chat-timeline-refused-unanswered = Вызов { $tool } отклонён: вовремя никто не ответил.

# The rule that refused a tool, as the Details of its row name it.
chat-timeline-rule-read-only = Режим разрешений: только чтение
chat-timeline-rule-plan-mode = Режим плана был включён в этой сессии
chat-timeline-rule-unvouched = Ensemblr не ручается за инструмент
chat-timeline-rule-afk = AFK был включён в этой сессии
chat-timeline-rule-afk-history = AFK запрещает merge и переписывание истории
chat-timeline-rule-compute-queue = Тяжёлые команды идут через очередь вычислений
chat-timeline-rule-harness-launch = Агенты запускают других агентов как сессии Ensemblr
chat-timeline-rule-linked-directory = Прикреплённые директории доступны только для чтения
chat-timeline-rule-other-worktree = Агент дочернего worktree пишет только в своём worktree
chat-timeline-rule-not-planning = Режим плана выключен: планы отправлять нельзя
chat-timeline-rule-plan-enter = Режим плана включает только пользователь
chat-timeline-rule-descendant = Планы отправляет и вопросы пользователю задаёт только главный агент
chat-timeline-rule-unreachable = Демон не смог проверить вызов
chat-timeline-rule-connector-off = Коннектор инструмента выключен для этой сессии
chat-timeline-rule-unanswered = Время ожидания разрешения истекло
# The Details line naming that rule. $rule is one of the lines above.
chat-timeline-rule = Правило: { $rule }

# The empty tab's first line. $agent is the Harness.
chat-timeline-new-chat = Новый чат с { $agent }
# The approval card's title. $agent is the Harness, or "The agent". $tool is the tool.
chat-timeline-wants-to-use = { $agent } хочет использовать { $tool }
# Which of the waiting requests or Questions shows, such as "1 of 3"; keep it short.
chat-timeline-position = { $index } из { $of }
# The question card's title with one Question. $agent is the Harness, or "The agent".
chat-timeline-has-a-question = У { $agent } есть вопрос
# The note field's placeholder. $agent is the Harness.
chat-timeline-note-for = Заметка для { $agent }…
# The note field's placeholder when no Harness is known.
chat-timeline-note-for-agent = Заметка для агента…
# A Question's step whose header is too long for a tab; keep it short. $number counts from 1.
chat-timeline-step-title = Вопрос { $number }
# The review's progress when every question is answered.
chat-timeline-all-answered = Все отвечены
# The review's progress, such as "2 of 3 answered".
chat-timeline-answered-count = Отвечено: { $answered } из { $of }
# The key hint under a Question: the keys that choose, such as "↑↓ 1-4". $max is the highest number key.
chat-timeline-choose-keys = ↑↓ 1-{ $max }
# The key hint under a Question that takes several options: what the keys do.
chat-timeline-choose-toggle = переключить
# The key hint under a Question that takes one option: what the keys do.
chat-timeline-choose-choose = выбрать

# A search call's target. $pattern is what it searched for, $path where.
chat-timeline-grep-in = { $pattern } в { $path }
# The last line of a long tool input cut short. $count is how many lines are left out.
chat-timeline-input-more-lines = { $count ->
    [one] … ещё { $count } строка
    [few] … ещё { $count } строки
    [many] … ещё { $count } строк
   *[other] … ещё { $count } строки
}
# A call row's sentence when it failed without saying why. $verb is the call's verb, such as Read.
chat-timeline-verb-failed = { $verb }: сбой
# A background task row's tooltip. $id is the task's id.
chat-timeline-task-tip = Задача { $id }
# Why a worktree merge was refused, as a clause inside the sentence about the merge.
chat-timeline-worktree-why-conflicts = есть конфликт с корневым
chat-timeline-worktree-why-child-dirty = в нём есть изменения без коммита
chat-timeline-worktree-why-root-dirty = в корневом есть изменения без коммита
chat-timeline-worktree-why-child-busy = сессия в нём ещё работает
chat-timeline-worktree-why-nothing-to-merge = нечего вливать
chat-timeline-worktree-why-git-too-old = этот git слишком старый
chat-timeline-worktree-why-not-live = он больше не активен
chat-timeline-worktree-why-failed = произошёл сбой
chat-timeline-tool-read = Чтение: { $target }
chat-timeline-tool-write = Запись: { $target }
chat-timeline-tool-edit = Изменение: { $target }
chat-timeline-tool-patch = Патч: { $target }
chat-timeline-tool-bash = Bash: { $target }
chat-timeline-tool-grep = Поиск: { $target }
chat-timeline-tool-glob = Поиск файлов: { $target }
chat-timeline-tool-list = Содержимое папки: { $target }
chat-timeline-tool-fetch = Загрузка: { $target }
chat-timeline-tool-search = Поиск в интернете: { $target }
chat-timeline-tool-subagent = Суб-агент: { $target }
chat-timeline-tool-tasks = Список задач

# A file's right click menu: a tool line's, or an opened picture's.
chat-timeline-open-in-tab = Открыть во вкладке
chat-timeline-open-diff-in-tab = Открыть diff во вкладке
chat-timeline-open-in-image-viewer = Открыть в просмотрщике изображений
chat-timeline-show-in-folder = Показать в папке
