## The composer: its buttons, popups, strips, the model picker's words, and the dialogs that move things between Accounts.

# The composer button that opens the file chooser. Tooltip.
composer-attach-files = Прикрепить файлы
# The Remove button on an Attachment chip. Tooltip.
composer-attachment-remove = Убрать это вложение
# The composer's Stop button, while a turn runs. Tooltip and accessibility label.
composer-stop = Остановить
# The composer's Send button. Accessibility label; the tooltip is the send key.
composer-send = Отправить

# What the empty field says: $agent is the Harness's agent name, such as Claude. Keep it on one line.
composer-placeholder = Спросите { $agent } о чём угодно. / для команд, @ для файлов.

# Shown when a directory is dropped on the composer.
composer-attachments-no-folders = Папку нельзя отправить вместе с сообщением. Прикрепите её к задаче кнопкой «+» под полем ввода.

# Shown when a directory is dropped on the Quick panel, which has no button that attaches a Folder.
composer-attachments-no-folders-quick = Папку нельзя отправить вместе с сообщением. Откройте задачу в главном окне и прикрепите её там.

# Shown when more files are added than a message takes. $max is the limit.
composer-attachments-too-many = В сообщение можно добавить не больше вложений: { $max }.

## The "/" and "@" popups.

# The tag on a slash command that only works in Claude Code's terminal; keep it short.
composer-popup-terminal-only = Только в терминале
# The file popup, while the first search runs.
composer-popup-searching = Ищу файлы…
# The file popup, when nothing matched.
composer-popup-no-files = Файлов нет
# What the "@" popup calls where a file was found; keep it short.
composer-place-folder = Папка
composer-place-project = Проект
composer-place-scratch = Черновики
composer-place-output = Результат
composer-place-home = Домашняя папка

## The model picker.

# What the model picker says for a model or thinking level left to the Harness when it can't name it.
composer-model-default = По умолчанию
# The model button's tooltip before the Harness has started and listed its models. $agent is the Harness's agent name.
composer-model-tip-empty = Модели появятся после запуска { $agent }
# The model button's tooltip once models are listed.
composer-model-tip = Модель и уровень размышления, на которых задача работает со следующего сообщения
# The picker's empty state. $agent is the Harness's agent name.
composer-model-empty = Модели появятся после запуска { $agent }.
# Why another Harness's models can't be picked once the Task has sent. $harness is the Harness's name.
composer-model-held = Чтобы использовать { $harness }, начните новую задачу
# The picker's footer menu heading for the Task's Access level.
composer-footer-access = Уровень доступа
# The picker's footer menu heading for the Task's Approval mode.
composer-footer-approval = Режим подтверждения

## The context window meter.

# The meter popover's title.
composer-context-title = Контекстное окно
# How much of the context window is used. $percent is a whole number.
composer-context-used = Занято: { $percent }%

## The Folders this Machine hasn't mapped, above the composer.

# What the strip says when the daemon refused a message for Folders it can't name here.
composer-unmapped-refused = Папки нет на этой системе.
# The strip's button that sends the message anyway, when one Folder is unmapped.
composer-unmapped-send-without-one = Отправить без неё
# The same button when several Folders are unmapped.
composer-unmapped-send-without-many = Отправить без них
# The button that asks for the directory a Folder is in here, when several Folders are listed. $name is the Folder's name.
composer-unmapped-map-named = Указать «{ $name }»…
# The same button when one Folder is listed.
composer-unmapped-map = Указать…
# That button's tooltip for a Folder attached on another Machine. $machine is that Machine's name, $path where it sits.
composer-unmapped-attached-on = Прикреплена на «{ $machine }» как { $path }

## The voice button's status line.

# A failed dictation's button that tries again.
composer-voice-retry = Повторить
# A failed dictation's button that downloads the speech model again.
composer-voice-redownload = Скачать снова

## The Ensemblr Bridge strip.

# The button that opens Settings' Ensemblr Bridge section; keep it short.
composer-bridge-defaults = По умолчанию…
# That button's tooltip.
composer-bridge-defaults-tip = Открыть раздел Ensemblr Bridge в настройках

## Where a Task syncs: the Account chip and its menu, and the sign-out and move dialogs.

# The line under This Machine only in a picker.
composer-placement-this-machine-detail = Остаётся на этой системе. Ни один сервер синхронизации её не получает.
# What a group, a picker or a mark calls a thing whose Account this Machine has left.
composer-placement-unknown-account = Другой аккаунт
# The composer's Account chip tooltip, after the Account's name and detail.
composer-placement-chip-tooltip = Где синхронизируется эта задача. Задаётся до отправки.
# The name of the place for things that never sync.
composer-placement-this-machine-only = Только эта система
# The line under an Account this Machine has left, in a picker.
composer-placement-account-gone = Эта система больше не вошла в него.
# The line under an Account that has an Alias. $email is its address, $host its server.
composer-placement-detail-alias = { $email } на { $host }
# The line under an Account in a picker. $host is its server.
composer-placement-detail-syncs = Синхронизируется через { $host }

# A count in the sign-out line.
composer-placement-count-project = { $count ->
    [one] { $count } проект
    [few] { $count } проекта
    [many] { $count } проектов
   *[other] { $count } проекта
}
composer-placement-count-task = { $count ->
    [one] { $count } задача
    [few] { $count } задачи
    [many] { $count } задач
   *[other] { $count } задачи
}
composer-placement-count-automation = { $count ->
    [one] { $count } автоматизация
    [few] { $count } автоматизации
    [many] { $count } автоматизаций
   *[other] { $count } автоматизации
}
composer-placement-count-skill = { $count ->
    [one] { $count } навык
    [few] { $count } навыка
    [many] { $count } навыков
   *[other] { $count } навыка
}
# Joins the counts in the sign-out line. $rest is the earlier counts, already separated by commas.
composer-placement-list-end = { $rest } и { $last }

# The sign-out dialog's line when nothing of the Account is here.
composer-placement-leaving-none = На этой системе нет ничего из этого аккаунта.
# What signing out removes. $list is the counts, such as "2 Projects and 1 Task". The Sync server keeps them.
composer-placement-leaving-kept = Будут удалены с этой системы: { $list }. Сервер синхронизации их сохранит, а повторный вход с ключом восстановления вернёт их.
# The same when a Project is among them.
composer-placement-leaving-kept-projects = Будут удалены с этой системы: { $list }. Сервер синхронизации их сохранит, а повторный вход с ключом восстановления вернёт их. Задачи, память и автоматизации проекта уйдут вместе с ним.
# What signing out removes when this is the Account's last Machine, so the server keeps nothing.
composer-placement-leaving-last = Будут удалены с этой системы: { $list }.
# The same when a Project is among them.
composer-placement-leaving-last-projects = Будут удалены с этой системы: { $list }. Задачи, память и автоматизации проекта уйдут вместе с ним.

# The warning when this Machine is the Account's last.
composer-placement-last-machine = Это последняя система аккаунта. Выход удалит аккаунт и всё, что в нём есть, с сервера синхронизации. Это нельзя отменить.
# The warning when the server's list of Machines hasn't been read.
composer-placement-last-machine-maybe = Эта система может быть последней в аккаунте: сервер синхронизации не сообщил, какие системы у него есть. Если это так, выход удалит аккаунт и всё, что в нём есть, с сервера синхронизации. Это нельзя отменить.
# The sign-out dialog's title. $account is the Account's address.
composer-placement-sign-out-question = Выйти из { $account }?
# The sign-out dialog's title once the sign-out failed.
composer-placement-sign-out-failed = Не удалось выйти из { $account }
# The sign-out dialog's checkbox, followed by a picker of where to move things.
composer-placement-move-first = Сначала перенести в
# The sign-out dialog's body while it counts what leaves.
composer-placement-counting = Считаю, что уйдёт с этой системы…
# The sign-out dialog's button while things move. $done is the one being moved, $total how many.
composer-placement-signing-progress = Перенос { $done } из { $total }…
# The sign-out dialog's button while it signs out.
composer-placement-signing-out = Выход…
# The sign-out dialog's button when this is the Account's last Machine.
composer-placement-sign-out-delete = Выйти и удалить аккаунт
# The sign-out dialog's button.
composer-placement-sign-out = Выйти

# The move dialog's line for a Project: what moves with it. Nothing is removed from a server.
composer-placement-move-project = Его задачи, инструкции, память и автоматизации переносятся вместе с ним.
# The same for a Project that syncs through $host, whose first copy is removed.
composer-placement-move-project-removed = Его задачи, инструкции, память и автоматизации переносятся вместе с ним. С { $host } он будет удалён навсегда.
# The move dialog's line for an Automation.
composer-placement-move-automation = Её запуски переносятся вместе с ней.
# The same for an Automation that syncs through $host.
composer-placement-move-automation-removed = Её запуски переносятся вместе с ней. С { $host } она будет удалена навсегда.
# The move dialog's line for a Task or a Skill that syncs through $host.
composer-placement-move-removed = С { $host } он будет удалён навсегда.
# The move dialog's title. $name is the thing's name.
composer-placement-move-question = Переместить «{ $name }»
# The move dialog's title once the move failed.
composer-placement-move-failed = Не удалось переместить «{ $name }»
# The move dialog's label before the picker of where to move to.
composer-placement-move-to = Переместить в
# The move dialog's button while it moves.
composer-placement-moving = Перемещение…
# The move dialog's button after a refusal.
composer-placement-move-retry = Повторить
# The move dialog's button.
composer-placement-move = Переместить

# The strip above the composer for a message that takes files from another Account's things to the Task's server. $count is the number of files, $from picks the source (machine, others or account), $name is the Account's name, $host the server.
composer-placement-reach = Это сообщение передаёт на { $host } { $count ->
    [one] { $count } файл
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файла
} { $from ->
    [machine] (источник — только эта система).
    [others] (из других аккаунтов).
   *[account] (из аккаунта «{ $name }»).
}

## The Quick panel, the file right-click menu and the daemon start notices.

# Quick panel, Account picker button tooltip. $account is the Account the next click moves to.
composer-quick-account-tip = Где синхронизируется этот чат. Нажмите, чтобы выбрать: { $account }.

# Quick panel, line under the box while no Harness is set up.
composer-quick-setup-missing = Concierge ещё не настроен.

# Quick panel, button beside that line; opens Concierge's Setup screen. Keep it short.
composer-quick-setup-open = Открыть Concierge

# Quick panel, button that moves the Chat to the Main window. Keep it short.
composer-quick-pop-out = Открыть в окне

# Quick panel, the agent's name before the daemon names a Harness; the subject of the sentences below.
composer-quick-agent-generic = Агент

# Quick panel, working line while the agent has not answered yet. $agent is its name.
composer-quick-thinking = { $agent } думает…

# Quick panel, card title when the Chat waits for a permission. $agent is its name.
composer-quick-permission-title = { $agent } нужно разрешение, чтобы продолжить

# Quick panel, the card's explanation.
composer-quick-permission-why = Ответьте в главном окне.

# Quick panel, the card's button; opens the permission in the Main window.
composer-quick-permission-review = Посмотреть запрос

# File menu, item that opens the file.
composer-menu-open = Открыть

# File menu, item that shows the file in the file manager.
composer-menu-show-in-folder = Показать в папке

# File menu, item that asks which app opens the file.
composer-menu-open-with = Открыть в программе…

# File menu, item that puts the file's path on the clipboard.
composer-menu-copy-path = Копировать путь

# File menu, item that puts the picture on the clipboard.
composer-menu-copy-image = Копировать изображение

# File menu, item that makes a SKILL.md a new Skill.
composer-menu-add-to-skills = Добавить в навыки…

# File menu, greyed-out line when the file is gone.
composer-menu-missing = Файла больше нет на диске

# Error notice when copying a picture fails. $reason is the system's reason.
composer-menu-copy-image-failed = Не удалось скопировать изображение. Попробуйте ещё раз. ({ $reason })

# Settings note under Restart on macOS: what restarting goes through.
composer-parts-service-restarts-launchd = Перезапускает агент launchd демона.

# Settings note under Restart on Linux: what restarting goes through.
composer-parts-service-restarts-systemd = Перезапускает пользовательский юнит systemd демона.

# Notice title when the app could not start the daemon.
composer-parts-service-failed-title = Не удалось запустить Concierge в фоне.

# Notice detail. $reason is why it failed.
composer-parts-service-failed-detail = Нажмите «Повторить» или подождите: Concierge продолжает попытки. ({ $reason })

# Notice title when the daemon starts but keeps stopping.
composer-parts-service-stopping-title = Concierge постоянно останавливается в фоне.

# Notice detail. $log says where to look: a file path on macOS, a command on Linux.
composer-parts-service-stopping-detail = Нажмите «Повторить». Если он продолжит останавливаться, причину может подсказать журнал: { $log }.

# Notice title while the app starts the daemon.
composer-parts-service-starting = Запуск Concierge…

# Shown in the history when Edit can't put a message back. $held is how many Attachments the message box holds, $most how many a message takes.
composer-too-many-attachments = Вложения в поле ввода: { $held }. Максимум на сообщение: { $most }. Уберите часть вложений и снова выберите «Изменить».
