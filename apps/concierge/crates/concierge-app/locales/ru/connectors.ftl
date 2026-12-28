## Connectors: Settings' section, the Task's popover, a Project's and an Automation's list, and the Ensemblr Bridge.

# Settings' Connectors section, the line under its title.
connectors-intro = Коннекторы дают задачам инструменты. Разрешённый коннектор работает на любом уровне доступа.

# Settings, under the defaults' title: what the three settings do.
connectors-defaults-line = Что получает каждая задача, если её проект, её автоматизация или сама задача не решит иначе.

# Settings, before any Claude Code session has reported its servers.
connectors-empty = Ваши коннекторы появятся здесь, когда задача запустится и её агент составит их список.

# Settings, on a computer without Claude Code.
connectors-no-claude-code = Собственные коннекторы Claude Code и его коннекторы claude.ai здесь выключены: Claude Code не установлен на этом компьютере. Установите его, чтобы их использовать.

# Under a Program on this computer that isn't Off.
connectors-program-warning = Программа запускается на этом компьютере с вашими правами. Через неё задачи могут получить доступ к вашим файлам при любом уровне доступа.

# Under a Connector that needs signing in. The command stays as it is.
connectors-sign-in = Войдите в него командой `/mcp` в Claude Code.

# Under a Codex app that needs signing in. The command stays as it is.
connectors-codex-sign-in = Войдите в Codex командой `codex login`.

# Shown when Concierge's background service is older than the app.
connectors-unsupported = Фоновая служба Concierge старше этого приложения. Перезапустите её, чтобы увидеть здесь свои коннекторы.

# The row for every Connector a scope doesn't name.
connectors-others = Остальные коннекторы

# The Task's Connectors popover, under the list. $agent is Claude Code or Codex.
connectors-task-note = Расширение доступа к коннекторам ждёт окончания хода, а любое другое изменение сразу останавливает { $agent } в этой задаче. Ваше следующее сообщение запустит его снова.

# The Automation editor's Connectors section.
connectors-automation-line = Что получает каждый запуск. Выключите остальные коннекторы, чтобы ограничить запуск нужными.

# A Project's Connectors list, under its title.
connectors-project-line = Эти коннекторы доступны всем задачам проекта, если в самой задаче не заданы другие настройки. Изменения вступят в силу при следующем запуске агента.

# Tooltip on the Allowed choice.
connectors-hint-allowed = Агент его использует, и действует режим подтверждения задачи

# Tooltip on the Ask first choice.
connectors-hint-ask-first = Каждый вызов требует вашего разрешения, даже в режиме «Авто»

# Tooltip on the Off choice.
connectors-hint-off = Агент его не получает

# Where a Connector comes from, quiet text on its row. $plugin is the plugin's name.
connectors-origin-plugin = плагин { $plugin }

# Under a Connector that didn't start.
connectors-couldnt-connect = Не удалось подключиться. Concierge попробует снова со следующей задачей.

# A Connector's status, next to a dot.
connectors-status-connected = Подключён

# A Connector's status, next to a dot.
connectors-status-needs-sign-in = Нужен вход

# A Connector's status, next to a dot.
connectors-status-didnt-start = Не запустился

# A Connector's status, next to a dot.
connectors-status-starting = Запускается

# A Connector's status when the Codex app turned it off.
connectors-status-off-in-codex = Выключен в Codex

# A Connector's status when Claude Code turned it off.
connectors-status-off-in-claude-code = Выключен в Claude Code

# How many tools a Connector offers, on its row. $count is a number.
connectors-tools = { $count ->
    [0] Нет инструментов
    [one] { $count } инструмент
    [few] { $count } инструмента
    [many] { $count } инструментов
   *[other] { $count } инструмента
}

# Where a Program runs, on its row. $location is a command, shown in code.
connectors-location-runs = Запускает `{ $location }`

# Where an online service or app is, on its row. $location is a URL, shown in code.
connectors-location-at = По адресу `{ $location }`

# Tag on a tool that only reads.
connectors-hint-read-only = Только чтение

# Tag on a tool that can delete things.
connectors-hint-can-delete = Может удалять

# How many Connectors a Task gets, in the Task's header button. $count is a number.
connectors-count = { $count ->
    [0] Нет коннекторов
    [one] { $count } коннектор
    [few] { $count } коннектора
    [many] { $count } коннекторов
   *[other] { $count } коннектора
}

# The first choice of a Connector's setting picker.
connectors-default = По умолчанию

# A Connector's picker button while it follows the default. $setting is Allowed, Ask first or Off.
connectors-default-shown = По умолчанию · { $setting }

# Under the Default choice. $setting is Allowed, Ask first or Off.
connectors-default-detail = Используется настройка по умолчанию: { $setting }

# The Other Connectors row, under its title.
connectors-others-line = Каждый коннектор, не заданный выше, и любой добавленный позже.

# Other Connectors' first choice.
connectors-follow-default = Следовать значению по умолчанию

# Under the first choice of Other Connectors.
connectors-follow-default-detail = Для каждого коннектора действует настройка по умолчанию, как если бы список был пуст.

# Under the Off choice of Other Connectors.
connectors-off-others-detail = Только коннекторы, заданные выше, и ни один добавленный позже

# Title of a Project's Connectors dialog. $name is the Project's name.
connectors-project-title = Коннекторы проекта «{ $name }»

# Title of the Task header's Connectors popover.
connectors-task-title = Коннекторы этой задачи

# Button in that popover; opens Settings. Keep it short.
connectors-defaults-button = По умолчанию…

# Tooltip on that button.
connectors-defaults-tip = Открыть раздел «Коннекторы» в настройках

# Button that restarts Concierge's background service.
connectors-restart-service = Перезапустить службу

# Tooltip on that button.
connectors-restart-service-tip = Перезапускает фоновую службу Concierge после всех работающих задач

## The Ensemblr Bridge Connector.

# The Bridge row, while it is Off.
connectors-ensemblr-off-unless = Выключен, пока вы его не включите.

# The Bridge row, while it isn't Off.
connectors-ensemblr-warning = Запускает агентов Ensemblr на этом компьютере и управляет ими; они работают без песочницы. Задача на любом уровне доступа может через него изменять ваши репозитории.

# Label of the Bridge Task picker.
connectors-ensemblr-bridge-label = Сообщения из Ensemblr приходят в

# Under the picker while a Task takes the messages.
connectors-ensemblr-bridge-hint = Сообщения агентов Ensemblr приходят в задачу, которая запустила или последней направляла дерево сессий агента. Задача Bridge получает только остальные, когда свободна, и начинает свой следующий ход.

# Under the Bridge Task picker while that Task's Ensemblr Connector is Off.
connectors-ensemblr-bridge-off = Коннектор Ensemblr выключен для этой задачи, поэтому она не получает сообщения. Пока вы его не включите, они становятся уведомлениями в Ensemblr.

# Above the Composer while Ensemblr waits for the user to confirm a write.
connectors-ensemblr-confirming = Ensemblr запрашивает подтверждение. Откройте Ensemblr, чтобы ответить.

# Under the picker while no Task takes the messages.
connectors-ensemblr-no-bridge-hint = Сообщения агентов Ensemblr приходят в задачу, которая запустила или последней направляла дерево сессий агента. Без задачи Bridge сообщение, которое никто не принял, сохраняется в Ensemblr как уведомление.

# The picker's choice of no Task.
connectors-ensemblr-none = Нет

# Under that choice.
connectors-ensemblr-none-detail = Отключает только запасной путь для сообщений, которые не принимает ни одна задача

# The picker's button for a Task this computer doesn't list.
connectors-ensemblr-unknown-task = Задача, которой здесь нет в списке

# Starts the notice when a pick is refused.
connectors-ensemblr-bridge-refused = Не удалось изменить, куда идут сообщения Ensemblr

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-running = Ensemblr запущен

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-running = Ensemblr не запущен

# Status of the Ensemblr Bridge in Settings. $ensemblr and $concierge are version numbers.
connectors-ensemblr-version-mismatch = Версии Ensemblr { $ensemblr } и Concierge { $concierge } должны совпадать. Обновите оба.

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-answering = Ensemblr не ответил

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-untrusted = Ensemblr заблокирован ради безопасности

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-running = Запущен

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-not-running = Не запущен

## The composer's Ensemblr Bridge button and its menu.

# The menu's text under its title.
connectors-bridge-about = Claude в этой задаче может запускать агентов Ensemblr и управлять ими в связанных здесь проектах Ensemblr и ни в каких других.

# The menu's setting label.
connectors-bridge-setting-label = Для этой задачи

# The menu, while the Task links Projects and the Bridge is Off.
connectors-bridge-off-with-links = Ensemblr Bridge выключен для этой задачи, поэтому Claude пока не может к ним обратиться.

# The button's text beside the e: the first Project and how many more. $first is a name, $count a number.
connectors-bridge-label-more = { $first } +{ $count }
# The button's text while the Bridge is Off. $label is a name, or a name and a count.
connectors-bridge-label-off = { $label } · Выключено
# Tooltip on the button when the Task links nothing. $no_links is the sentence about linking a Project.
# Same as English.
connectors-bridge-tip-no-links = Ensemblr Bridge. { $no_links }
# Tooltip while the Bridge is Off. $names lists Projects.
connectors-bridge-tip-off = Ensemblr Bridge выключен для этой задачи. Включите его, чтобы получить доступ к: { $names }.

connectors-bridge-tip-pending = Связана с { $names }.
# Tooltip while Ensemblr isn't running. $word says how Ensemblr is; $names lists Projects.
connectors-bridge-tip-not-running = { $word }. Когда Ensemblr запустится, задача получит доступ к: { $names }.
# Tooltip while every call asks first. $names lists Projects.
connectors-bridge-tip-ask-first = Claude в этой задаче может работать через Ensemblr в проектах: { $names }, предварительно спрашивая вас.
# Tooltip while the Bridge is on. $names lists Projects.
connectors-bridge-tip-on = Claude в этой задаче может работать через Ensemblr в проектах: { $names }.
# Two or three Project names. $first is a comma-separated list, $last the final name.
connectors-bridge-names-few = { $first } и { $last }
# More than three Project names. $shown is a comma-separated list, $count the rest.
connectors-bridge-names-more = { $shown } и ещё { $count }
## Linking Ensemblr Projects to a Concierge Project or Task.
# Title of the Project screen's section.
connectors-links-section-title = Проекты Ensemblr
# Under that title.
connectors-links-project-line = Каждая задача этого проекта может получить доступ к этим проектам Ensemblr через Ensemblr Bridge, помимо тех, которые связала сама задача.
# Tag on a linked Project this computer doesn't have.
connectors-links-not-here = Нет на этом компьютере
# Tooltip on a Project linked by the Task's own Project.
connectors-links-from-project = Связан проектом этой задачи. Измените это там.
# Quiet tag on such a row. Keep it short.
connectors-links-from-project-note = Из проекта

# What a Task's row both it and its Project link says after its name.
connectors-links-both-note = Задача и проект
# Shown when nothing is linked.
connectors-links-no-links = Свяжите проект Ensemblr, чтобы использовать его.
# Shown when Ensemblr has no Projects.
connectors-links-no-projects = В Ensemblr пока нет проектов.
# Shown while the list loads.
connectors-links-loading = Читаю проекты Ensemblr…
# Starts the notice when reading the list failed.
connectors-links-couldnt-read = Не удалось прочитать проекты Ensemblr
# Retry button after a failed read. Keep it short.
connectors-links-try-again = Повторить

# The tip of the button that reads Ensemblr's Projects again, to find one added since.
connectors-links-refresh = Обновить проекты Ensemblr
# Starts the notice when a change was refused.
connectors-links-refused = Не удалось изменить связанные проекты Ensemblr
# Placeholder of the search field.
connectors-links-search = Связать проект Ensemblr…
# Shown when a search finds nothing.
connectors-links-no-match = Других подходящих проектов Ensemblr нет.
# Tooltip on a linked Project's remove button.
connectors-links-unlink = Отвязать
# Screen reader label of that button. $name is the Project's name.
connectors-links-unlink-named = Отвязать { $name }

# The tip of the remove button on such a row.
connectors-links-unlink-own = Убрать ссылку задачи. Ссылка проекта останется.

# The accessible name of that button.
connectors-links-unlink-own-named = Убрать ссылку этой задачи на { $name }
# Under the offered Projects when more match. $count is a number.
connectors-links-more = { $count ->
    [one] Ещё { $count }. Начните вводить, чтобы найти.
    [few] Ещё { $count }. Начните вводить, чтобы найти.
    [many] Ещё { $count }. Начните вводить, чтобы найти.
   *[other] Ещё { $count }. Начните вводить, чтобы найти.
}
# Why no new link can be picked while Ensemblr and Concierge versions differ. $word says how Ensemblr is.
connectors-links-unavailable-mismatch = { $word }. После этого можно будет связать другой его проект.
# Why no new link can be picked while Ensemblr is blocked. $word says how Ensemblr is.
connectors-links-unavailable-untrusted = { $word }. Причина указана в настройках.
# Why no new link can be picked while Ensemblr is closed or silent. $word says how Ensemblr is.
connectors-links-unavailable-open-it = { $word }. Откройте его, чтобы связать другой его проект.

# A Connector's kind: a service reached over the internet. Keep it short.
connectors-kind-online-service = Онлайн-сервис

# A Connector's kind: an app installed on this computer. Keep it short.
connectors-kind-app-on-this-computer = Приложение на этом компьютере

# A Connector's kind: a program that runs on this computer. Keep it short.
connectors-kind-program-on-this-computer = Программа на этом компьютере
