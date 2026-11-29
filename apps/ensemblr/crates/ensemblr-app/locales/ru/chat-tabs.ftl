## The chat tab strip: tab labels, menus, the tooltip, and each Session's notification.
# A draft tab's label, and a Session's label before it has a name; keep it short.
chat-tabs-new-chat = Новый чат
# The strip's new tab button.
chat-tabs-new-tab = Новая вкладка чата
# A tab's close button.
chat-tabs-close = Закрыть вкладку
# A working sub-agent's tab menu says this beside its Close row, which can't be picked until the sub-agent is idle.
chat-tabs-close-working = Работает
# A tab's menu: rename.
chat-tabs-rename = Переименовать…
# The strip's accessible name.
chat-tabs-strip = Вкладки чатов
# The rename field's placeholder.
chat-tabs-rename-placeholder = Название вкладки
# The Closed tabs button's tooltip.
chat-tabs-closed-tabs = Закрытые вкладки
# A preview tab's accessible name. $name is its file.
chat-tabs-preview = { $name }, предпросмотр
# A preview tab's tooltip, after its file on the first line. $path is the file.
chat-tabs-preview-tip =
    { $path }
    Предпросмотр: следующий открытый файл займёт это место. Дважды щёлкните, чтобы оставить.
# The overflow menu's button; keep it short. $count is how many tabs it holds.
chat-tabs-more = ещё { $count }
# What a screen reader calls the overflow button. $more is its label, $marks what the hidden chats carry.
chat-tabs-more-name = { $more }. В скрытых чатах: { $marks }
# A tab's tooltip while a Continue at reset is armed. $said is what failed, $continues when it sends.
chat-tabs-armed-line = { $said } · { $continues }
# A share of the context window, in a tab's tooltip. $percent is a whole percent.
chat-tabs-context = контекст: { $percent }%
# An unread tab's accessible name. $label is the tab's label.
chat-tabs-unread = { $label }, непрочитано
# A notice after a tab closed with messages still queued. $count is how many.
chat-tabs-dropped = { $count ->
    [one] Вкладка закрыта, а { $count } сообщение из очереди пропало вместе с ней.
    [few] Вкладка закрыта, а { $count } сообщения из очереди пропали вместе с ней.
    [many] Вкладка закрыта, а { $count } сообщений из очереди пропали вместе с ней.
   *[other] Вкладка закрыта, а { $count } сообщения из очереди пропали вместе с ней.
}
# A Session's notification body. $workspace is the Workspace's name.
chat-tabs-finished = Завершено в «{ $workspace }»
# A Session's notification body when it asks a question.
chat-tabs-question = Есть вопрос к вам в «{ $workspace }»
# A Session's notification body when it waits for an approval.
chat-tabs-approval = Нужно ваше разрешение в «{ $workspace }»
# A Session's notification body when its turn failed. $phrase says what failed.
chat-tabs-failed = { $phrase } в «{ $workspace }»
# A Session's notification body when its Harness went silent during a turn.
chat-tabs-not-responding = Нет ответа в «{ $workspace }»
# The title of the confirmation before closing a tab.
chat-tabs-close-question = Закрыть эту вкладку?
# The confirmation's button.
chat-tabs-close-anyway = Закрыть вкладку
# What closing a tab loses, under the question: a running turn.
chat-tabs-loss-turn = Агент ещё работает. Закрытие остановит его сессию.
# What closing a tab loses: queued messages. $count is how many.
chat-tabs-loss-queued = { $count ->
    [one] { $count } сообщение из очереди пропадёт вместе с ней.
    [few] { $count } сообщения из очереди пропадут вместе с ней.
    [many] { $count } сообщений из очереди пропадут вместе с ней.
   *[other] { $count } сообщения из очереди пропадут вместе с ней.
}
# What closing a tab loses: a message being written.
chat-tabs-loss-text = Набираемое сообщение пропадёт вместе с ней.
# A Session branch's tab until its summary lands.
chat-tabs-branching = Создание ветки…
