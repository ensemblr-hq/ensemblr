## The tray: its tooltip, the close-window and quit notices, the Stop all question and the needs-you notification.

# The tray's tooltip while Workspaces wait for the user. $count is how many.
tray-waiting = { $count ->
    [one] Рабочее пространство ждёт вас
    [few] { $count } рабочих пространства ждут вас
    [many] { $count } рабочих пространств ждут вас
   *[other] { $count } рабочих пространства ждут вас
}

# A notice's summary when the first closed window leaves the app running. $app is the app's name.
tray-still-running = { $app } продолжает работать
# That notice's body when no agent runs.
tray-still-running-none = Приложение остаётся в трее; откройте его оттуда.
# That notice's body while agents run. $count is how many.
tray-still-running-agents = { $count ->
    [one] { $count } агент продолжает работу. Откройте приложение снова из трея.
    [few] { $count } агента продолжают работу. Откройте приложение снова из трея.
    [many] { $count } агентов продолжают работу. Откройте приложение снова из трея.
   *[other] { $count } агента продолжают работу. Откройте приложение снова из трея.
}

# A notice's summary after Quit while Sessions run. $app is the app's name.
tray-quit = { $app } закрыт
# That notice's body. $count is how many agents keep working.
tray-quit-agents = { $count ->
    [one] { $count } агент продолжает работу. Демон не даёт ему остановиться.
    [few] { $count } агента продолжают работу. Демон не даёт им остановиться.
    [many] { $count } агентов продолжают работу. Демон не даёт им остановиться.
   *[other] { $count } агента продолжают работу. Демон не даёт им остановиться.
}

# What a notification says under a Workspace's name when an agent waits for approval.
tray-needs-you-approval = Агенту нужно ваше разрешение
# What a notification says when an agent has a question.
tray-needs-you-question = У агента есть вопрос к вам
# What a notification says when a script waits for a password.
tray-needs-you-password = Скрипт ждёт пароль
# What a notification says when a plan is ready for review.
tray-needs-you-plan = План агента готов к вашей проверке

# The question before Stop all agents and quit when only the daemon runs.
tray-stop-all-title-none = Остановить демон и выйти?
# The question before Stop all agents and quit. $count is how many Sessions run.
tray-stop-all-title = { $count ->
    [one] Остановить { $count } сессию и выйти?
    [few] Остановить { $count } сессии и выйти?
    [many] Остановить { $count } сессий и выйти?
   *[other] Остановить { $count } сессии и выйти?
}
# What that question says under its title.
tray-stop-all-body = Все агенты в этой системе остановятся посреди хода, как и её демон. Агенты в других системах продолжат работу.
# The button that stops them; keep it short.
tray-stop-all-ok = Остановить и выйти

# What a notification on the lock screen says when an agent has an update; it names no Workspace or Session.
tray-agent-update = Есть новости от агента.
# A desktop notification's default action, as a server that shows actions labels it.
tray-notification-open = Открыть

# What a notification says when an agent left the user a message no Concierge could take.
tray-needs-you-notification = Агент оставил вам сообщение
