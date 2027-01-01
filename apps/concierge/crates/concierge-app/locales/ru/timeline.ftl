## A Task's timeline: its status words, tool lines, Subagents, outputs and the Task view's header and controls.

# What a Subagent's card says when Claude gave it no description.
timeline-subagent-undescribed = Суб-агент
# How many Subagents are running, in words.
timeline-subagents-running = { $count ->
    [one] Работает { $count } суб-агент
    [few] Работают { $count } суб-агента
    [many] Работают { $count } суб-агентов
   *[other] Работают { $count } суб-агента
}

# The line under a file's name: what the Task did to it.
timeline-file-created = Создан
# The line under a file's name: what the Task did to it.
timeline-file-changed = Изменён
# The line under a file's name when the file isn't there any more.
timeline-file-missing = Не найден

# The heading of the Work files section. $count is how many files there are.
timeline-work-files-heading = Рабочие файлы ({ $count })

## The screen of a deleted Task.

# What the screen of a deleted Task says.
timeline-task-deleted = Эта задача удалена
# The button on that screen, which closes the Task; keep it short.
timeline-deleted-back = Назад

## The Outputs panel and its toggle.

# The tooltip of the header icon that shows the Outputs panel.
timeline-outputs-show = Показать результаты
# The tooltip of the header icon that hides the Outputs panel.
timeline-outputs-hide = Скрыть результаты
# The header icon's label while the panel is hidden. $count is how many Outputs there are.
timeline-outputs-toggle-count = Результаты { $count }
# The tooltip of an Output that lives on another Machine. $machine is its name, $path the file's path there.
timeline-output-on-machine-path = На «{ $machine }»: { $path }
# The line under the name of an Output that lives on another Machine. $machine is its name.
timeline-output-on-machine = На «{ $machine }»

## The Task view's timeline lines.

# The label of a printed command's output when the command has no name.
timeline-command-output = Вывод команды
# A notice's link; keep it short.
timeline-open-network-settings = Открыть настройки сети
# A notice's link; keep it short.
timeline-open-connectors = Открыть коннекторы
# A notice's link that picks a stopped turn up again; keep it short.
timeline-continue = Продолжить
# The heading when the user declined to answer questions. $agent is the agent's name, $count how many questions it asked.
timeline-declined-questions = { $count ->
    [1] Вы отказались отвечать на вопрос агента { $agent }
    [one] Вы отказались отвечать на вопросы агента { $agent }
    [few] Вы отказались отвечать на вопросы агента { $agent }
    [many] Вы отказались отвечать на вопросы агента { $agent }
   *[other] Вы отказались отвечать на вопросы агента { $agent }
}
# The word on an approval line the user allowed.
timeline-approval-allowed = Разрешено
# The word on an approval line the user denied.
timeline-approval-denied = Отклонено
# The word on an approval line that was withdrawn before the user answered.
timeline-approval-withdrawn = Отозвано

## A Subagent's card, and a message that waits or was refused.

# What a Subagent's card says when it was stopped before it reported.
timeline-subagent-stopped = Остановлен, не успев ничего сообщить.
# What a Subagent's card says while it has no result.
timeline-subagent-no-result = Результата пока нет.
# What the card of a Subagent that Concierge started says until it writes or does anything.
timeline-subagent-starting = Запускается…
# What a held message says it waits for. $machine is the Machine's name.
timeline-held-for-machine = Ждёт, пока «{ $machine }» закончит
# What a held message says when it waits for a Machine the Task didn't name.
timeline-held-other-machine = Ждёт, пока закончит другая система
# What a message held for this Task's own turn says.
timeline-held-here = Ждёт, пока задача освободится
# What a refused message says. $reason is why the daemon refused it.
timeline-not-sent = Не отправлено: { $reason }
# A refused message's button; keep it short.
timeline-retry = Повторить
# A refused message's button that sends it without the Folders this Machine hasn't mapped; keep it short.
timeline-send-without-it = Отправить без них
# A refused message's button that puts it back in the message box; keep it short.
timeline-edit = Изменить
# The tooltip of that button.
timeline-edit-tip = Вернуть в поле ввода

## A failed turn.

# Under a failed turn: what to do next. Case: signing in helps.
timeline-failure-next-sign-in = Войдите и отправьте сообщение снова.
# Case: Pi, which is signed in from its own program. Keep pi and /login as they are.
timeline-failure-next-pi = Запустите pi в терминале, введите /login и отправьте сообщение снова.
# Case: it failed on another Machine, where signing in has to happen. $agent is the agent's name.
timeline-failure-next-elsewhere = Войдите в { $agent } в той системе, где это выполнялось.
# Case: a rate limit or billing.
timeline-failure-next-plan = Проверьте тариф и оплату, затем продолжите.
# Case: the message itself was declined.
timeline-failure-next-change = Измените сообщение и отправьте его снова.
# Case: sending the message again may work.
timeline-failure-next-again = Отправьте сообщение снова.
# Case: the provider blocked the account. Details is the toggle under this line.
timeline-failure-next-blocked = Причину называет провайдер в подробностях. Отправьте сообщение снова, когда это будет устранено.
# Case: the provider is down.
timeline-failure-next-wait = Отправьте сообщение снова через минуту.
# Case: the account may not use the model.
timeline-failure-next-model = Выберите другую модель и отправьте сообщение снова.
# Case: the conversation is too long.
timeline-failure-next-context = Сократите сообщение или начните новый чат.
# Case: a limit, or the agent cancelled. Continue is the button under this line.
timeline-failure-next-continue = «Продолжить» возобновит работу с места остановки.

## The permission card's buttons.

# The permission card's note while the Task is held back. $held is the reason without its final full stop.
timeline-permission-held = { $held }. Ответьте, когда сеанс закончится.
# The permission card's button that denies the call; keep it short.
timeline-permission-deny = Отклонить
# The permission card's button that allows this one call, beside a lasting allow; keep it short.
timeline-permission-allow-once = Разрешить один раз
# The permission card's button that allows the call; keep it short.
timeline-permission-allow = Разрешить

## The Task view's menus, header and footer.

# A right-click menu's item that copies the selected text; keep it short.
timeline-menu-copy = Копировать
# A right-click menu's item that selects all the text; keep it short.
timeline-menu-select-all = Выделить всё
# The tooltip of the button in the Task header that opens its Access level, Approval mode and Grants.
timeline-reach-tip = Уровень доступа, режим подтверждения и разрешения
# When an Approval mode stops to ask, in a few words; starts lowercase and follows the Access level's name.
timeline-approval-ask = спрашивает перед действием
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-auto = спрашивает перед безвозвратным удалением
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-never-ask = спрашивает только про коннекторы
# The error above the composer when the agent stopped. $agent is its name, $reason says why without a final full stop.
timeline-agent-stopped = { $agent } остановился: { $reason }. Ваше следующее сообщение запустит его снова.
# Who a Task was shared by when the name isn't known.
timeline-the-owner = Владелец
# The empty Task's invitation. $agent is the agent's name.
timeline-say-what-you-need = Опишите, что вам нужно. { $agent } начнёт с вашего первого сообщения.

# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-ask-line = Спрашивает перед действием

# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-auto-line = Спрашивает перед безвозвратным удалением

# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-never-ask-line = Спрашивает только про коннекторы
# The history's line when the Task's Approval mode changed. $mode is its name.
timeline-notice-approval-mode = Режим подтверждения изменён на { $mode }.
# The history's line when the Task's model changed. $model is its name.
timeline-notice-model = Модель изменена на { $model }.
# The history's line when the Task's thinking level changed. $level is its name.
timeline-notice-thinking-level = Уровень размышления изменён на { $level }.
# The history's line when the Task's Access level changed. $access is its name.
timeline-notice-access-level = Уровень доступа изменён на { $access }.
# The history's line when a Folder was attached read and write. $path is the Folder's path.
timeline-notice-folder-attached = Папка { $path } подключена.
# The history's line when a Folder was attached read only. $path is the Folder's path.
timeline-notice-folder-attached-read-only = Папка { $path } подключена, только чтение.
# The history's line when a Folder was made read only. $path is the Folder's path.
timeline-notice-folder-made-read-only = Папка { $path }: теперь только чтение.
# The history's line when a Folder was made read and write. $path is the Folder's path.
timeline-notice-folder-made-read-write = Папка { $path }: теперь чтение и запись.
# The history's line when a Folder was detached. $path is the Folder's path.
timeline-notice-folder-detached = Папка { $path } отключена.
# The history's line when the Task was archived.
timeline-notice-archived = Заархивировано.
# The history's line when the Task came back from the archive.
timeline-notice-unarchived = Возвращено из архива.
# The history's line when the user stopped a turn.
timeline-notice-stopped = Остановлено.
