## Messages agents left for the user when no Concierge could take them: the sidebar's bell and its list.

# The list's heading, and the bell's name for assistive tools.
notifications-title = Сообщения от агентов

# The bell's tooltip. $count is how many messages are unread.
notifications-unread = { $count ->
    [one] 1 непрочитанное сообщение от агента
    [few] { $count } непрочитанных сообщения от агентов
    [many] { $count } непрочитанных сообщений от агентов
   *[other] { $count } непрочитанных сообщения от агентов
}

# What a message shows when its Workspace was removed since it arrived.
notifications-workspace-gone = Рабочее пространство, которого больше нет

# A row's tooltip: opening it shows the sender's Workspace and clears the message.
notifications-open = Открыть рабочее пространство и убрать это сообщение

# What the list says when a message was opened but the daemon couldn't clear it; it stays listed.
notifications-offline = Не удалось убрать сообщение: демон недоступен. Оно остаётся в списке.

# Why a message was written: the agent needs the user to decide.
notifications-reason-need-decision = Нужно ваше решение

# Why a message was written: the agent can't go on.
notifications-reason-blocked = Работа заблокирована

# Why a message was written: the agent thinks its instructions are wrong.
notifications-reason-brief-wrong = Похоже, задание составлено неверно

# Why a message was written: a progress update.
notifications-reason-progress = Отчёт о ходе работы

# Why a message was written: the agent finished.
notifications-reason-done = Готово

# The title when an automation can't run. $automation is its name, $repository the repository's.
notifications-automation-cant-run = Автоматизация { $automation } не может выполняться в { $repository }

# The title when an automation starts to fail.
notifications-automation-failing = Автоматизация { $automation } даёт сбои в { $repository }

# Under that title.
notifications-automation-failing-body = Последний запуск завершился ошибкой.

# The body when git couldn't fetch, so nothing of a repository runs.
notifications-automation-fetch-failed-body = Не удалось получить последние настройки из удалённого репозитория git. Пока это не удастся, ничего нового не запустится.

# The title when a merged automation can be turned on.
notifications-automation-ready = Автоматизацию { $automation } можно включить в { $repository }

# Under that title.
notifications-automation-ready-body = Её ветка влита.

# The title when several automations can't run for one reason.
notifications-automation-cant-run-many = { $count ->
    [one] { $count } автоматизация не может выполняться
    [few] { $count } автоматизации не могут выполняться
    [many] { $count } автоматизаций не могут выполняться
   *[other] { $count } автоматизации не могут выполняться
}

# The title when several automations of one repository start to fail.
notifications-automation-failing-many = { $count ->
    [one] { $count } автоматизация даёт сбои в { $repository }
    [few] { $count } автоматизации дают сбои в { $repository }
    [many] { $count } автоматизаций дают сбои в { $repository }
   *[other] { $count } автоматизации дают сбои в { $repository }
}

# Under that title.
notifications-automation-failing-many-body = Их последние запуски завершились ошибкой.

# The title when several automations of one repository can be turned on.
notifications-automation-ready-many = { $count ->
    [one] { $count } автоматизацию можно включить в { $repository }
    [few] { $count } автоматизации можно включить в { $repository }
    [many] { $count } автоматизаций можно включить в { $repository }
   *[other] { $count } автоматизации можно включить в { $repository }
}

# Under that title.
notifications-automation-ready-many-body = Их ветка влита.

# On a lock screen, with no names.
notifications-automation-cant-run-private = Одна из автоматизаций не может выполняться

# On a lock screen, with no names.
notifications-automation-failing-private = Одна из автоматизаций даёт сбои

# On a lock screen, with no names.
notifications-automation-ready-private = Одну из автоматизаций можно включить

# The button on the toast, which opens the repository's automations.
notifications-automation-review = Посмотреть
