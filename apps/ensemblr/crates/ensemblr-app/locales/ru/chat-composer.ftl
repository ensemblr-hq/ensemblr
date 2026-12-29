## The composer: placeholders, the send key hint, the tray, the queue, the popups, the model picker and the context gauge.

# The empty field, in a draft tab and a Session's alike.
# $forge is github, gitlab or other; the field names the Project's own request kind.
chat-composer-placeholder = { $forge ->
    [github] Напишите агенту. @ файл или чат, # прикрепить задачу или pull request, / команды, ! оболочка
    [gitlab] Напишите агенту. @ файл или чат, # прикрепить задачу или запрос на слияние, / команды, ! оболочка
   *[other] Напишите агенту. @ файл или чат, # прикрепить задачу, pull request или запрос на слияние, / команды, ! оболочка
}

# The line in the box while the draft is a `!` shell command.
chat-composer-shell-cue = Выполнится в новом терминале в доке. Агент следит за ним.

# Send's tooltip while the draft is a `!` shell command.
chat-composer-run-in-dock = Выполнить в доке

# Send with a `!` and no command after it.
chat-composer-shell-empty = Введите команду после ! и отправьте.

# The composer's accessible name.
chat-composer-field = Сообщение

# The Send button.
chat-composer-send = Отправить

# The Stop button.
chat-composer-stop = Остановить

# Stop's tooltip.
chat-composer-stop-tooltip = Остановить ход

# The attach button's tooltip.
chat-composer-attach = Прикрепить файлы

# A tray item's remove button.
chat-composer-remove = Убрать

# An attachment chip's tooltip while the daemon stores it.
chat-composer-still-attaching = Откроется, когда файл прикрепится

# The opened tray's way back to two rows.
chat-composer-fewer-attachments = Свернуть

# The tooltip on the problem strip's close button.
chat-composer-dismiss = Скрыть

# A token's mark while the daemon stores it.
chat-composer-storing = Прикрепление…

# The `#` popup with neither Linear nor GitHub to ask.
chat-composer-no-tracker = Трекер задач не подключён

# The `#` popup when no issue or pull request matches.
chat-composer-no-issues = Нет подходящих задач, pull request или запросов на слияние

# The `#` popup while the daemon looks for issues and pull requests.
chat-composer-listing-issues = Поиск задач, pull request и запросов на слияние…

# The `/` popup when what was typed matches none.
chat-composer-no-commands = Нет подходящих слэш-команд

# The `/` popup when the agent listed none to match.
chat-composer-none-listed = Этот агент не сообщил ни одной слэш-команды

# The `/` popup while the daemon looks up the agent's commands.
chat-composer-listing-commands = Поиск слэш-команд…

# The `@` popup with nothing to list.
chat-composer-no-files = Нет подходящих файлов

# The `@` popup when the search failed.
chat-composer-search-failed = Не удалось выполнить поиск по файлам

# The `@` popup while the index is still being built and nothing matched yet.
chat-composer-indexing-none = Индексация файлов: пока ничего не найдено

# The `@` popup while the index is still being built.
chat-composer-indexing = Индексация продолжается: могут найтись другие файлы

# The `@` popup past the index's cap.
chat-composer-capped = Проиндексирована только часть этого worktree

# Why something couldn't go to the daemon.
chat-composer-not-connected = Нет связи с демоном, поэтому ничего не отправлено.

# Send while an attachment is still on its way.
chat-composer-still-storing = Дождитесь, пока вложения прикрепятся, и отправьте.

# A file on this computer that couldn't be read to send to another one.
chat-composer-unreadable = Не удалось прочитать этот файл, чтобы отправить его.

# A folder dropped on a chat whose Workspace is on another computer.
chat-composer-folder-remote = Папку с этого компьютера нельзя отправить в рабочее пространство на другом. Прикрепите файлы или выберите папку на том компьютере.

# A pasted picture that couldn't be kept.
chat-composer-picture-unkept = Не удалось сохранить вставленное изображение.
# An attachment refused while its Workspace moves to another Environment.
chat-composer-switching = Пока рабочее пространство меняет окружение, прикрепить ничего нельзя. Попробуйте снова, когда переключение закончится.

# Edit on a queued message that has already left the queue.
chat-composer-queued-gone = Этого сообщения уже нет в очереди. Ваш черновик не изменён.

# A message refused because the Workspace blocks follow-ups.
chat-composer-blocked = Ход выполняется, а дополнения ждут его завершения. Отправьте снова позже или нажмите «Отправить сейчас».

# Retry or Edit prompt on a turn whose prompt the window no longer holds.
chat-composer-prompt-gone = Промпт этого хода не загружен. Прокрутите к нему и повторите.

# The Continue recovery button label.
chat-composer-continue = Продолжить

# The strip's word on a queue a stop or a failure held.
chat-composer-parked = Ход остановился. Нажмите «Продолжить», чтобы отправить сообщения по порядку.

# Resume.
chat-composer-resume = Продолжить

# A queued message's buttons.
chat-composer-edit-queued = Изменить

# Send a queued message at once, out of its turn.
chat-composer-send-queued-now = Отправить сейчас

# A queued message's grip.
chat-composer-drag-queued = Перетащите, чтобы изменить порядок

# The model picker's button when the tab runs on the Harness's default.
chat-composer-default-model = Модель по умолчанию

# The model picker's accessible name.
chat-composer-pick-model = Выбрать модель

# The catalogue not there yet.
chat-composer-no-models = Модели загрузятся, когда ответит демон

# The gauge's popover title.
chat-composer-context = Контекстное окно

# The gauge of a window that was never measured.
chat-composer-not-measured = Пока не измерено

# Before an empty chat's suggested summaries of the Workspace's earlier chats.
chat-composer-earlier-chats = Прежние чаты

# An attachment chip's tooltip: what a click on it opens. $name is the attachment.
chat-composer-open-attachment = Открыть { $name }
# A folder chip's tooltip: a click shows it in the file manager.
chat-composer-reveal-attachment = Показать { $name } в файловом менеджере
# A Linear issue chip's tooltip: a click opens it in the Issues view.
chat-composer-open-in-linear = Открыть { $name } в Linear
# A GitHub issue or pull request chip's tooltip.
chat-composer-open-in-browser = Открыть { $name } в браузере
# A Session chip's tooltip: a click brings its tab to the front.
chat-composer-show-chat = Перейти к { $name }
# A terminal chip's tooltip: a click shows it in the Dock.
chat-composer-show-terminal = Показать { $name } в доке
# The tray's count of the cards past its two rows; keep it short.
chat-composer-more-attachments = ещё { $count }

# A `#` row's tag for an issue that is closed. $forge is github, gitlab or other; GitHub and GitLab are product names.
chat-composer-issue-closed-tag = { $forge ->
    [github] Закрытая задача GitHub
    [gitlab] Закрытая задача GitLab
   *[other] Закрытая задача
}
# A `#` row's tag for a Linear issue when its organization has no name; Linear is a product name.
# Same as English.
chat-composer-linear = Linear
# A `#` row's tag for a Linear issue: its organization, a dot and its state as its team names it.
chat-composer-linear-tag = { $organization } · { $state }
# A `#` row's tag for a pull request, which says its state in words as its mark does in shape.
# Same as English.
chat-composer-pull-request = { $forge ->
    [gitlab] Запрос на слияние
   *[other] Pull request
}
chat-composer-pull-request-draft = { $forge ->
    [gitlab] Черновик запроса на слияние
   *[other] Черновик pull request
}
chat-composer-pull-request-merged = { $forge ->
    [gitlab] Запрос на слияние с выполненным merge
   *[other] Pull request с выполненным merge
}
chat-composer-pull-request-closed = { $forge ->
    [gitlab] Закрытый запрос на слияние
   *[other] Закрытый pull request
}
# An `@` row's tag for another Session: what it is in its delegation tree, and whether its tab is closed.
chat-composer-tag-chat = Чат
chat-composer-tag-chat-closed = Закрытый чат
chat-composer-tag-manager = Менеджер
chat-composer-tag-manager-closed = Закрытый менеджер
chat-composer-tag-leaf = Лист
chat-composer-tag-leaf-closed = Закрытый лист

# The queue's strip, over its messages. $count is how many.
chat-composer-queued = { $count ->
    [one] { $count } сообщение в очереди
    [few] { $count } сообщения в очереди
    [many] { $count } сообщений в очереди
   *[other] { $count } сообщения в очереди
}
# Why another Harness's model is disabled once a Session has sent. $model is the model.
chat-composer-other-harness = Начните новый чат, чтобы использовать { $model }

# A thinking level's name.
chat-composer-level-low = Низкий
chat-composer-level-medium = Средний
chat-composer-level-high = Высокий
chat-composer-level-xhigh = Очень высокий
chat-composer-level-max = Максимальный

# The send key's hint when Enter sends.
chat-composer-send-hint-enter = ↵ отправить · ⇧↵ новая строка
# The send key's hint when the secondary key sends. $key is the key glyph, ⌘↵ or Ctrl+↵.
chat-composer-send-hint-mod-enter = { $key } отправить · ↵ новая строка

# Send's tooltip when a plain click starts a turn.
chat-composer-send-does-start = Отправить
# Send's tooltip when a plain click steers the running turn.
chat-composer-send-does-steer = Отправить в текущий ход. В очередь: ⌥↵
# Send's tooltip when a plain click queues the message.
chat-composer-send-does-queue = В очередь после этого хода. Отправить сейчас: ⌘⇧↵
# Send's tooltip when follow-ups wait for the turn.
chat-composer-send-does-refuse = Дополнения ждут завершения хода. Отправить сейчас: ⌘⇧↵

# Tokens used of the window's, in the gauge's popover. $used and $window are formatted counts.
chat-composer-tokens = { $used } из { $window }
# The share used, as the gauge's button shows it; keep it short.
chat-composer-percent = { $percent }%
# The share used, in the gauge's popover.
chat-composer-percent-used = использовано { $percent }%
# The gauge's tooltip and accessible name when the window was never measured.
chat-composer-gauge-unmeasured = Контекстное окно: пока не измерено
# The gauge's tooltip and accessible name. $percent is the share used.
chat-composer-gauge = Контекстное окно: использовано { $percent }%
# A suggested summary's tooltip. $title is its whole title, $ago how old it is.
chat-composer-attach-summary = Прикрепить сводку «{ $title }», сохранённую { $ago }

# Send's tooltip. $does is what a click does, $hint the key hint.
chat-composer-send-tip = { $does } · { $hint }
# A problem strip's sentence with the Harness's reason after it. $sentence has no final full stop.
chat-composer-with-reason = { $sentence }: { $reason }
chat-composer-open-in-kaneo = Открыть { $name } в Kaneo
chat-composer-open-in-issues = Открыть { $name } в представлении «Задачи»
