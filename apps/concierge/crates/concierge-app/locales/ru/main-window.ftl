## The main window: its sidebar, title bar, welcome screen, confirmations, notices, and the words the composer's meter and Harness-specific lines use.

# The composer's context meter, to a screen reader and in its tooltip. $percent is a whole number.
main-window-context-window-full = Контекстное окно заполнено на { $percent }%
# The context panel once the window is mostly full. $harness is the Harness's name.
main-window-context-window-compacts = Когда окно заполнится, { $harness } сожмёт диалог.

# Above the composer when this Machine lacks the Task's Harness: the history reads, nothing can be sent. $harness is the Harness's name.
main-window-harness-missing = Эта задача выполняется в { $harness }, который не установлен на этом компьютере. Установите { $harness }, чтобы продолжить её здесь.
# Under a Harness in a picker. $program is the command's name.
main-window-harness-pick-detail = Запускает на этом компьютере команду { $program }.
# How the history names a Harness's own pick of a model or thinking level. $harness is the Harness's name.
main-window-harness-default = По умолчанию в { $harness }
# The composer's placeholder. $agent is the agent's name.
main-window-harness-ask-anything = Спросите { $agent } о чём угодно…
# The question card's note field. $agent is the agent's name.
main-window-harness-note-placeholder = Добавьте заметку для { $agent }
# The welcome line. $agent is the agent's name.
main-window-harness-welcome-question = Над чем должен работать { $agent }?
# The Connectors button's tooltip. $count is already worded, such as "2 Connectors"; $agent is the agent's name.
main-window-harness-connectors-tooltip = Доступно для { $agent } в этой задаче: { $count }
# The Outputs panel's Work files heading tooltip. $agent is the agent's name.
main-window-harness-work-files-tooltip = Файлы, которые { $agent } оставил для себя, например снимки состояния и журналы
# The tooltip of "Send without it" in the composer's strip. $agent is the agent's name.
main-window-harness-wont-reach-folder = { $agent } не получит доступ к папке из этого сообщения
# The tooltip of "Send without it" under a message the daemon refused. $agent is the agent's name.
main-window-harness-wont-reach-unmapped = { $agent } не получит доступ к папкам, расположение которых не указано на этой системе

## Notices about the daemon, Claude Code, the tray icon and the keyboard shortcut.

# The reason shown when nothing answers on the daemon's socket. $socket is its path.
main-window-status-nothing-answers = Ничто не отвечает по адресу { $socket }
# A notice's headline when the Mac has no menu-bar icon.
main-window-status-menu-bar-missing = Concierge не удалось добавить значок в строку меню.
# A notice's headline when the desktop has no tray icon.
main-window-status-tray-missing = Concierge не удалось добавить значок в системный трей.
# What a missing menu-bar icon means for closing the window, when the Dock icon brings the app back.
main-window-status-tray-mac-returns = Если закрыть это окно, Concierge продолжит работать. Нажмите на его значок в Dock, чтобы открыть окно, а выйти можно из меню этого значка.
# What a missing menu-bar icon means for closing the window, when nothing brings the app back.
main-window-status-tray-mac-quits = Закрытие этого окна завершит Concierge.
# What a missing tray icon means for closing the window on Linux, when the app can be started again.
main-window-status-tray-linux-returns = Если закрыть это окно, Concierge продолжит работать. Запустите Concierge снова, чтобы открыть окно, а выйти можно сочетанием Ctrl+Q. В GNOME установите и включите расширение AppIndicator, чтобы получить значок в трее.
# What a missing tray icon means for closing the window on Linux, when nothing brings the app back.
main-window-status-tray-linux-quits = Закрытие этого окна завершит Concierge. В GNOME установите и включите расширение AppIndicator, затем запустите Concierge снова.
# What to do when the global shortcut couldn't be bound, on the Mac.
main-window-status-hotkey-mac = Быструю панель по-прежнему можно открыть из значка в строке меню.
# What to do when the global shortcut couldn't be bound, on Linux. Keep the quoted command as it is.
main-window-status-hotkey-linux = Назначьте клавишу для «concierge-app --quick-panel» в настройках клавиатуры вашего рабочего стола.
# A notice's headline when the global keyboard shortcut couldn't be set up.
main-window-status-hotkey-failed = Concierge не удалось настроить сочетание клавиш.
# A notice's headline while the UI reaches the daemon for the first time.
main-window-status-connecting = Подключение…
# A notice's headline while the connection to the daemon is coming back.
main-window-status-reconnecting = Повторное подключение…
# A notice's headline when the daemon isn't running.
main-window-status-not-running = Concierge не работает в фоне.
# The notice's detail when the daemon isn't running. $reason says why.
main-window-status-not-running-detail = Нажмите «Повторить» или подождите: Concierge продолжает попытки. ({ $reason })
# A notice's headline when the daemon doesn't answer.
main-window-status-not-responding = Concierge не отвечает.
# The notice's detail when the daemon doesn't answer. $reason says why.
main-window-status-not-responding-detail = Перезапустите службу, чтобы это исправить. Работающие задачи остановятся и продолжатся с вашим следующим сообщением. ({ $reason })
# A notice's headline when the daemon can't be reached for another reason.
main-window-status-cant-reach = Не удаётся связаться с Concierge в фоне.
# A notice's headline when the check couldn't tell whether Claude Code is signed in.
main-window-status-claude-unknown = Concierge не удалось определить, выполнен ли вход в Claude Code.
# A notice's headline when the installed Claude Code is too old and its version is unknown. $oldest is a version number.
main-window-status-claude-old = Этот Claude Code старше { $oldest }, самой старой версии, которую поддерживает Concierge.
# A notice's headline when the installed Claude Code is too old. $version and $oldest are version numbers.
main-window-status-claude-old-version = Claude Code { $version } старше { $oldest }, самой старой версии, которую поддерживает Concierge.
# The notice's detail for an old Claude Code. Keep the quoted command as it is.
main-window-status-claude-update = Обновите его командой «claude update» или тем способом, которым устанавливали, затем проверьте снова.
# A notice's headline when a Harness's check couldn't tell whether it is ready. $harness is its name.
main-window-status-harness-unknown = Concierge не удалось определить, готов ли { $harness }.
# A notice's headline when the daemon couldn't be asked about Claude Code.
main-window-status-claude-check-failed = Не удалось проверить Claude Code.

## The line under the Task header while changes wait for the turn at work to end.

# A waiting change, joined into the line below; starts lowercase. $project is the Project's name.
main-window-waiting-moves = { $first ->
    [yes] Переместится в «{ $project }»
   *[no] переместится в «{ $project }»
}
# A waiting change when the Project's name isn't known yet; starts lowercase.
main-window-waiting-moves-unnamed = { $first ->
    [yes] Переместится в свой новый проект
   *[no] переместится в свой новый проект
}
# A waiting change; starts lowercase. $level is an Access level's name.
main-window-waiting-access-level = { $first ->
    [yes] Перейдёт на «{ $level }»
   *[no] перейдёт на «{ $level }»
}
# A waiting change; starts lowercase. $grant is a Grant's name.
main-window-waiting-grant = { $first ->
    [yes] Включит «{ $grant }»
   *[no] включит «{ $grant }»
}
# A waiting change; starts lowercase.
main-window-waiting-connectors = { $first ->
    [yes] Применит новые настройки коннекторов
   *[no] применит новые настройки коннекторов
}
# A waiting change; starts lowercase.
main-window-waiting-writable = { $first ->
    [yes] Разрешит запись в папку
   *[no] разрешит запись в папку
}
# Joins the waiting changes. $rest is the comma-separated earlier ones, $last the final one.
main-window-waiting-and = { $rest } и { $last }
# The line under the Task header. $changes lists what waits, as "Moves into Taxes and switches to Full access".
main-window-waiting-line = { $changes } после завершения этого хода.

# What the sidebar calls a Task that has no title yet.
main-window-untitled-task = Новая задача

## The Task rows: what a turn did and what the Task is doing now.

# What a turn did to its files, when it only changed some. $count is how many.
main-window-tally-changed = { $count ->
    [one] Изменён { $count } файл
    [few] Изменено { $count } файла
    [many] Изменено { $count } файлов
   *[other] Изменено { $count } файла
}
# What a turn did to its files, when it only created some. $count is how many.
main-window-tally-created = { $count ->
    [one] Создан { $count } файл
    [few] Создано { $count } файла
    [many] Создано { $count } файлов
   *[other] Создано { $count } файла
}
# What a turn did to its files, when it created some and changed others.
main-window-tally-created-changed = Создано файлов: { $created }, изменено: { $changed }
# What the Task is doing, in a word: its message is on its way.
main-window-activity-sending = Отправка
# What the Task is doing, in a phrase: it asked a question.
main-window-activity-waiting = Ждёт вашего ответа
# What the Task is doing, in a word: the agent is writing its answer.
main-window-activity-writing = Пишет
# What the Task is doing when several tools run at once. $count is how many.
main-window-activity-running-tools = { $count ->
    [one] Работает { $count } инструмент
    [few] Работают { $count } инструмента
    [many] Работают { $count } инструментов
   *[other] Работают { $count } инструмента
}
# What the Task is doing, in a word: the agent is thinking.
main-window-activity-thinking = Думает
# The name a failure gives a tool call whose tool has no name.
main-window-failed-last-tool = Последний вызов инструмента
# What a failed turn says. $name is the tool's name.
main-window-tool-failed = { $name }: сбой
# What a failed turn says, with the reason. $name is the tool's name, $why the first line of its output.
main-window-tool-failed-why = { $name }: сбой. { $why }

## The settings list's groups and sections.

# A heading over a group of settings sections.
main-window-group-app = Приложение
# A heading over a group of settings sections.
main-window-group-tasks = Задачи
# A heading over a group of settings sections.
main-window-group-you = Вы
# A heading over a group of settings sections.
main-window-group-help = Справка
# A settings section's name in the list; keep it short.
main-window-section-general = Основные
# A settings section's name in the list; keep it short.
main-window-section-hotkeys = Горячие клавиши
# A settings section's name in the list; keep it short.
main-window-section-defaults = Для новых задач
# A settings section's name in the list; keep it short.
main-window-section-account = Аккаунт
# A settings section's name in the list; keep it short.
main-window-section-connectors = Коннекторы
# A settings section's name in the list; keep it short.
# Same as English.
main-window-section-ensemblr = Ensemblr Bridge
# A settings section's name in the list; keep it short.
main-window-section-skills = Навыки
# A settings section's name in the list; keep it short.
main-window-section-network = Сеть
# A settings section's name in the list; keep it short.
main-window-section-storage = Задачи и хранилище
# A settings section's name in the list; keep it short.
main-window-section-diagnostics = Диагностика
# A settings section's name in the list; keep it short.
main-window-section-about = О приложении

## The sidebar's foot and the notice banner.

# A Task mark's tooltip while it works.
main-window-mark-working = Работает
# A Task mark's tooltip while it waits for the user.
main-window-mark-needs-you = Нужны вы
# A Task mark's tooltip when its last turn failed.
main-window-mark-failed = Сбой
# At the foot of the sidebar while the connection to the daemon comes back; keep it short.
main-window-problem-reconnecting = Повторное подключение…
# At the foot of the sidebar when the daemon isn't running; keep it short.
main-window-problem-not-running = Concierge не работает
# At the foot of the sidebar when the daemon doesn't answer; keep it short.
main-window-problem-not-responding = Concierge не отвечает
# At the foot of the sidebar when the daemon can't be reached; keep it short.
main-window-problem-cant-reach = Нет связи с Concierge
# The Settings button's tooltip. $keys is its keyboard shortcut.
main-window-settings-tip = Настройки ({ $keys })
# The tooltip of a notice's close button.
main-window-dismiss = Закрыть
# A notice's button; keep it short.
main-window-remedy-try-again = Повторить
# A notice's button; keep it short.
main-window-remedy-check-again = Проверить снова
# A notice's button; keep it short.
main-window-remedy-got-it = Понятно
# A notice's button; keep it short.
main-window-remedy-restart-when-idle = Перезапустить в простое
# A notice's button; keep it short.
main-window-remedy-restart-now = Перезапустить сейчас
# A notice's button; keep it short.
main-window-remedy-cancel = Отмена
# A notice's button; keep it short.
main-window-remedy-restart-service = Перезапустить службу

# A Task mark's label while it waits for the user's answer to a question.
main-window-mark-needs-your-answer = Нужен ваш ответ
# What a Task says while another Machine is at work on a message from another Account. $by is that Account, $machine the Machine.
main-window-elsewhere-working-on = Обрабатывает сообщение от { $by } на «{ $machine }»
# What a Task says while another Machine is at work on it. $machine is the Machine's name.
main-window-elsewhere-at-work = Работает на «{ $machine }»
# The note under a long tool text that was cut. $count is how many characters are not shown.
main-window-more-characters = { $count ->
    [one] … ещё { $count } символ
    [few] … ещё { $count } символа
    [many] … ещё { $count } символов
   *[other] … ещё { $count } символа
}

## The sidebar's Automations and the row menus shared by Automations, Projects and Tasks.

# The question when the user leaves the Automation editor with unsaved edits.
main-window-automation-discard-question = Сохранить изменения этой автоматизации?
# A button in that question; keep it short.
main-window-automation-keep-editing = Продолжить правку
# A button in that question; keep it short.
main-window-automation-discard = Отменить изменения
# A button in that question; keep it short.
main-window-automation-save = Сохранить
# The sidebar's placeholder when there are no Automations.
main-window-automations-none = Автоматизаций пока нет
# The sidebar section's heading over the Automations.
main-window-automations-heading = Автоматизации
# The sidebar row that starts a new Automation.
main-window-new-automation = Новая автоматизация
# A row menu's item that renames the row.
main-window-rename = Переименовать
# A row menu's item that turns an Automation's Trigger off.
main-window-automation-disable = Отключить
# A row menu's item that turns an Automation's Trigger on.
main-window-automation-enable = Включить
# A row menu's item that opens the dialog moving a thing to another Account.
main-window-move-to-account = Переместить в аккаунт…
# A row menu's item that deletes the row; the question follows.
main-window-delete = Удалить…
# A row menu's submenu that moves a thing into a Project.
main-window-move-to-project = Переместить в проект
# The submenu's item that takes a thing out of any Project.
main-window-no-project = Без проекта

## The title bar's buttons.

# The tooltip of the title bar's button while the sidebar is shown.
main-window-title-hide-sidebar = Скрыть боковую панель
# The tooltip of the title bar's button while the sidebar is hidden.
main-window-title-show-sidebar = Показать боковую панель
# The tooltip of the window's minimize button.
main-window-title-minimize = Свернуть
# The tooltip of the window's restore button.
main-window-title-restore = Восстановить
# The tooltip of the window's maximize button.
main-window-title-maximize = Развернуть
# The tooltip of the window's close button.
main-window-title-close = Закрыть

## The sidebar's Projects.

# The label of the dialog button that confirms a deletion; keep it short.
main-window-confirm-delete = Удалить
# The placeholder of the box a new Project is named in.
main-window-project-name-placeholder = Название проекта
# The sidebar's placeholder when there are no Projects.
main-window-projects-none = Проектов пока нет
# The sidebar section's heading over the Projects.
main-window-projects-heading = Проекты
# The tooltip of the button that starts a new Project.
main-window-project-new-tip = Новый проект
# The tooltip of the line under the naming box, which moves the new Project to the next Account. $account is that Account's name.
main-window-project-account-tip = Нажмите, чтобы выбрать: { $account }
# The tooltip of a Project row's button that starts a Task in it.
main-window-project-new-task-tip = Новая задача в этом проекте
# The tooltip of a Project row's menu button.
main-window-project-actions = Действия с проектом
# The tooltip of a folded Project's chevron.
main-window-project-show-tasks = Показать его задачи
# The tooltip of an open Project's chevron.
main-window-project-fold-tasks = Свернуть его задачи
# A Project menu's item that opens the Project.
main-window-project-open = Открыть проект
# A Project menu's item that opens the Project's Connectors.
main-window-project-connectors = Коннекторы…
# A Project menu's item that opens the Project's Instructions.
main-window-project-instructions = Инструкции
# A Project menu's item that attaches a Folder.
main-window-project-attach-folder = Прикрепить папку
# A Project menu's item that attaches a Folder the agent can only read.
main-window-project-attach-folder-read-only = Прикрепить папку только для чтения
# A Project menu's item that asks where the Project goes.
main-window-project-move-to = Переместить в…
# A Project row's tooltip when it has no Folders. $name is the Project's name; the name goes on the first line.
main-window-project-tooltip-no-folders = { $name }
    Папок пока нет
# The tooltip of the arrow beside New Chat.
main-window-new-menu-tip = Другие способы начать
# An item of the menu beside New Chat.
main-window-new-cowork-task = Новая совместная задача
# An item of the menu beside New Chat.
main-window-new-project = Новый проект

## The sidebar's Tasks.

# The sidebar section's heading over the pinned Tasks.
main-window-tasks-pinned = Закреплённые
# The sidebar's placeholder when there are no Tasks.
main-window-tasks-none = Здесь появятся ваши задачи
# The sidebar section's heading over the Tasks.
main-window-tasks-heading = Задачи
# A Task menu's item that unpins the Task.
main-window-task-unpin = Открепить
# A Task menu's item that pins the Task.
main-window-task-pin = Закрепить
# A Task menu's item that opens its Project's directory in the file manager.
main-window-task-open-project-directory = Открыть папку проекта
# The Move to Project submenu's disabled item when there are no Projects.
main-window-task-no-projects = Проектов пока нет
# The Move to Project submenu's item that takes the Task out of its Project.
main-window-task-remove-from-project = Убрать из проекта
# The question before deleting a Task. $title is the Task's title.
main-window-task-delete-question = Удалить «{ $title }»?

## The Setup screen and the welcome screen.

# The Setup screen's title.
main-window-setup-title = Настройка Concierge
# The Setup screen's first paragraph.
main-window-setup-intro = Для работы Concierge установите Claude Code, Codex или Pi на этом компьютере и войдите в аккаунт. Ниже можно настроить Claude Code или Codex.
# What the Setup screen says while the daemon restarts to use a Harness it found. $harness is the Harness's name.
main-window-setup-restarting = Найден { $harness }. Concierge перезапускает фоновую службу, чтобы использовать его…
# The line beside the Pi documentation button.
main-window-setup-pi-works = Pi тоже подойдёт. Настройте его по документации.
# The button that opens Pi's documentation.
main-window-setup-pi-docs = Документация Pi
# The Setup screen's button that checks the Harnesses again; keep it short.
main-window-setup-check-again = Проверить снова
# The welcome screen's hint under the question.
main-window-welcome-hint = Начните чат, поработайте в одной из ваших папок или продолжите задачу из боковой панели.
# The welcome screen's button that starts a Chat; keep it short.
main-window-welcome-new-chat = Новый чат
# The welcome screen's button that starts a Cowork task; keep it short.
main-window-welcome-new-cowork = Новая совместная задача
# The title of the pane shown while nothing answers for the daemon.
main-window-offline-title = Concierge не может подключиться к фоновой службе
# The line under that title.
main-window-offline-detail = Ваши чаты, задачи и автоматизации вернутся, как только служба ответит. Concierge продолжает попытки.
# The pane's button that reaches for the daemon again; keep it short.
main-window-offline-try-again = Повторить

## The sidebar's search.

# The placeholder of the sidebar's search box.
main-window-search-placeholder = Поиск по всем задачам
# The sidebar section's heading over the search hits.
main-window-search-results = Результаты поиска
# The sidebar's placeholder when a search matches nothing.
main-window-search-no-match = Ничего не найдено
# The sidebar's placeholder in an Account group with nothing in it.
main-window-nothing-here = Здесь пока ничего нет
# The tooltip over an Account's heading when the Account syncs. $name is the Account's name, $host the server it syncs through.
main-window-account-syncs-through = { $name }
    Синхронизируется через { $host }

# The line under the new Project's naming box. $account is the Account it will go in.
main-window-project-in-account = В аккаунте { $account }

# Adds one more waiting change to the earlier ones of the line. $rest is what came before, $next the change.
# Same as English.
main-window-waiting-comma = { $rest }, { $next }

# The notice's title when the background service is newer than the app.
main-window-skew-newer-title = Чтобы обновить Concierge, выйдите из приложения и снова откройте его.

# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-newer-detail = Версия приложения — { $app }, фоновой службы — { $daemon }.

# The notice's title when the app was updated under a running background service.
main-window-skew-older-title = Concierge обновлён. Перезапустите фоновую службу, чтобы завершить обновление.

# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-older-detail = Версия приложения — { $app }, а служба всё ещё работает на версии { $daemon }. Можно дождаться завершения текущих задач или перезапустить службу сейчас. При немедленном перезапуске задачи остановятся и продолжатся с вашим следующим сообщением.

# The notice's title while the app asks the service to restart.
main-window-skew-asking = Отправка запроса на перезапуск фоновой службы…

# Under the waiting title: when the restart happens.
main-window-skew-waiting-detail = Служба перезапустится, как только задачи завершатся.

# The notice's title while the service restarts.
main-window-skew-restarting = Перезапуск фоновой службы…

# The notice's title when the service couldn't be asked to restart.
main-window-skew-failed = Concierge не удалось отправить фоновой службе запрос на перезапуск.

# The notice's title while the restart waits for working Tasks. $busy is how many.
main-window-skew-waiting-title = Перезапуск после завершения задач. Осталось: { $busy }…

# The notice's title when the app is older than a service that speaks another protocol.
main-window-skew-incompatible-newer-title = Чтобы продолжить работу, обновите Concierge.

# Under that title. $app and $daemon are the two protocol versions.
main-window-skew-incompatible-newer-detail = Затем снова откройте приложение. Его версия ({ $app }) старше версии фоновой службы ({ $daemon }).

# The notice's title when the service speaks an older protocol than the app.
main-window-skew-incompatible-older-title = Чтобы завершить обновление, перезапустите службу.

# Under that title.
main-window-skew-incompatible-older-detail = Текущие задачи остановятся и продолжатся с вашим следующим сообщением.

# The notice's title when the protocol versions are equal but the service refuses.
main-window-skew-incompatible-equal-title = Перезапустите Concierge, чтобы версии совпали.

# The header's menu entry for the Project's own folder.
main-window-place-project-directory = Папка проекта

# The header's menu entry for the Task's own scratch folder.
main-window-place-scratch = Черновики
