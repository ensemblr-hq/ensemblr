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
