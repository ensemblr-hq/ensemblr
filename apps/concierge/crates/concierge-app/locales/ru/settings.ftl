
## Settings: the model and state layers (defaults, storage, network, about, shortcuts, skills, open at login, keys)

# Defaults for new Tasks, line at the top of the pane. `concierge chat` is a command; keep it in backticks.
settings-m-defaults-applies-to = Действует для новых задач из главного окна, быстрой панели и `concierge chat`. У автоматизаций свои настройки.

# Defaults for new Tasks, note under the "Follow my last choice" switch.
settings-m-defaults-follow-note = Когда вы меняете уровень доступа или режим подтверждения задачи, новые задачи начинаются с тех же значений.

# Note after a change switched Grants off. { $name } is a Grant such as Browser control, { $level } the Access level.
settings-m-defaults-off-one = Выключено: { $name }. Уровень «{ $level }» этого не разрешает.

# Same for several Grants. { $names } is a list of Grants.
settings-m-defaults-off-many = Выключено: { $names }. Уровень «{ $level }» этого не разрешает.

# Confirm dialog title before every new Task starts at Full access.
settings-m-defaults-full-title = Начинать каждую новую задачу с полным доступом?

# Confirm dialog text for Full access.
settings-m-defaults-full-detail = Новые задачи будут действовать от вашего имени, без изоляции.

# Confirm button for Full access.
settings-m-defaults-full-confirm = Включить полный доступ

# Confirm dialog title before every new Task starts in Never ask mode.
settings-m-defaults-never-ask-title = Начинать каждую новую задачу в режиме «Не спрашивать»?

# Confirm dialog title before every new Task starts in Auto mode.
settings-m-defaults-auto-title = Начинать каждую новую задачу в режиме «Авто»?

# Confirm dialog text for Auto mode.
settings-m-defaults-auto-detail = Новые задачи будут выполнять всё в пределах своего уровня доступа без вопросов.

# Confirm button for Auto mode.
settings-m-defaults-auto-confirm = Включить «Авто»

# Confirm dialog title before a Grant is on for every new Task. { $grant } is the Grant's name.
settings-m-defaults-grant-title = Начинать каждую новую задачу с разрешением «{ $grant }»?

# Confirm dialog text for the browser control Grant.
settings-m-defaults-grant-detail-browser = Новые задачи смогут использовать ваш обычный браузер, где вы уже вошли в аккаунты.

# Confirm dialog text for the computer use Grant.
settings-m-defaults-grant-detail-computer = Новые задачи смогут видеть ваш экран и управлять мышью и клавиатурой, если вы разрешите это на каждом ходе.

# Confirm button for a Grant. { $grant } is the Grant's name.
settings-m-defaults-grant-confirm = Включить «{ $grant }»

# Access level row note. { $note } is what the level allows, { $names } the Grants it switches off.
settings-m-defaults-level-switches-off = { $note } Будут отключены: { $names }.

# Approval mode row note for Ask.
settings-m-defaults-mode-ask = Спрашивает перед каждой записью, командой оболочки и исходящим действием.

# Approval mode row note for Auto.
settings-m-defaults-mode-auto = Действует сам, но спрашивает перед безвозвратным удалением вне черновиков самой задачи.

# Approval mode row note for Never ask. Ask first is a Connector setting.
settings-m-defaults-mode-never-ask = Не останавливается с вопросами, кроме коннекторов со значением «Спрашивать».

# Model and thinking level lists, first row: Claude Code's own default.
settings-m-defaults-claude-code-default = Claude Code по умолчанию

# Model list, shown while Claude Code has not said which models it offers.
settings-m-defaults-models-unknown = Модели появятся после запуска Claude.

# Model list, line under the first row when Claude Code gives no description.
settings-m-defaults-whichever-model = Любая модель, которую выберет Claude Code.

# Model list, line under the first row when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-in-use-until = Используется, пока Claude Code снова не предложит { $name }.

# Model list, warning when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-no-longer-offered = Claude Code больше не предлагает { $name }. Новые задачи начинаются с модели Claude Code по умолчанию.

# Model name with the 1M token context suffix. { $name } is the model alias, such as Sonnet.
settings-m-defaults-wide-context = { $name } (контекст 1M)

# Thinking level row, line under Claude Code default.
settings-m-defaults-think-default-detail = Claude Code сам решает, как долго размышлять.

# Thinking level row name.
settings-m-defaults-think-low = Низкий

# Thinking level row, line under Low.
settings-m-defaults-think-low-detail = Самый быстрый

# Thinking level row name.
settings-m-defaults-think-medium = Средний

# Thinking level row, line under Medium.
settings-m-defaults-think-medium-detail = Сбалансированный

# Thinking level row name.
settings-m-defaults-think-high = Высокий

# Thinking level row, line under High.
settings-m-defaults-think-high-detail = Глубже

# Thinking level row name.
settings-m-defaults-think-xhigh = Очень высокий

# Thinking level row, line under Extra high.
settings-m-defaults-think-xhigh-detail = Ещё глубже

# Thinking level row name.
settings-m-defaults-think-max = Максимальный

# Thinking level row, line under Max.
settings-m-defaults-think-max-detail = Глубже всего

# Storage settings, line at the top of the pane.
settings-m-storage-intro = Ваши задачи и всё, что Concierge и его задачи хранят на этом компьютере, включая удалённые задачи. Файлы, которые вы удаляете здесь, попадают в корзину.

# Storage settings, line under the "Clean up deleted Tasks" button: what it takes and what it leaves.
settings-m-storage-cleanup-line = Их черновики и файлы сессий их агентов. Файлы, которые они создали в ваших папках или в домашней папке, остаются: удаляйте их по одному в разделе «Задачи».

# Storage settings, line above the list of Tasks.
settings-m-storage-tasks-line = Все существующие задачи и каждая удалённая задача, у которой ещё есть файлы на диске, с тем, что она хранит. Отметьте несколько, чтобы удалить их вместе.

# Storage settings, line above the orphans: files that belong to no Task.
settings-m-storage-orphans-line = Папки черновиков и файлы Claude Code, которые не принадлежат ни одной известной Concierge задаче.

# Storage settings, note under the speech model row: what removing it costs.
settings-m-storage-speech-model-note = Диктовка снова скачает нужную модель при следующем использовании.

# Storage settings, tooltip on a disabled Move to trash button for a live Task's Scratch or Claude Code files.
settings-m-storage-in-use = Задача всё ещё это использует. Удалите задачу, чтобы убрать это.

# Storage settings, tooltip on a disabled Move to trash button for an Output outside the cleanable folders.
settings-m-storage-outside = Это вне папок, которые Concierge может очищать.

# Storage settings, title for a Task that has no title yet.
settings-m-storage-untitled = Без названия

# Storage settings, filter choice: all Tasks, live and deleted.
settings-m-storage-shown-all = Все

# Storage settings, filter choice: only Tasks that were not deleted.
settings-m-storage-shown-live = Существующие

# Storage settings, filter choice: only deleted Tasks.
settings-m-storage-shown-deleted = Удалённые

# Storage settings, sort choice: largest first.
settings-m-storage-sort-size = Размер

# Storage settings, sort choice: latest first.
settings-m-storage-sort-date = Дата

# Storage settings, Project filter choice for a Project without a name.
settings-m-storage-unnamed-project = Проект без названия

# Storage settings, Project filter choice for Tasks in no Project.
settings-m-storage-no-project = Без проекта

# Storage settings, Project filter button when no Project is picked.
settings-m-storage-all-projects = Все проекты

# Dialog title before a deleted Task is removed from the Sync server. { $title } is the Task's title.
settings-m-storage-remove-title = Удалить «{ $title }» с сервера?

# Dialog text under that title. { $server } is the Sync server's host.
settings-m-storage-remove-note = Её история, файлы и опубликованные копии будут безвозвратно удалены с { $server }, а каждая система, где она есть (ваша и тех, с кем её делили), удалит свою копию при следующей синхронизации. Система, которая с тех пор не синхронизировалась, хранит копию до этого момента. Это нельзя отменить.

# Task title used inside the remove-from-server question when the Task has no title.
settings-m-storage-untitled-task = Задача без названия

# Line under a Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-active = Активность: { $when }

# Line under a deleted Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-deleted = Удалена: { $when }

# Storage totals bar legend: Task Scratch folders.
settings-m-storage-share-scratch = Черновики

# Storage totals bar legend: files attached to messages.
settings-m-storage-share-attachments = Вложения

# Storage totals bar legend: Outputs kept outside a Scratch folder.
settings-m-storage-share-outputs-elsewhere = Результаты вне черновиков

# Storage totals bar legend: Claude Code session files.
settings-m-storage-share-claude-sessions = Сессии Claude Code

# Storage totals bar legend: Codex session files.
settings-m-storage-share-codex-sessions = Сессии Codex

# Storage totals bar legend: Pi session files.
settings-m-storage-share-pi-sessions = Сессии Pi

# Storage totals bar legend: Muse Code session files.
settings-m-storage-share-muse-sessions = Сессии Muse Code

# Storage totals bar legend: downloaded speech models.
settings-m-storage-share-speech-models = Речевые модели

# Storage totals bar legend: Concierge's database.
settings-m-storage-share-database = База данных

# Storage item kind label: a Scratch folder.
settings-m-storage-kind-scratch = Черновики

# Storage item kind label: an Output the Task created.
settings-m-storage-kind-created = Создан

# Storage item kind label: an Output the Task changed.
settings-m-storage-kind-changed = Изменён

# Storage item kind label: a folder the Task works in.
settings-m-storage-kind-work-folder = Рабочая папка

# Storage item kind label: the downloaded speech model.
settings-m-storage-kind-speech-model = Речевые модели

# Storage item line when the file is gone.
settings-m-storage-missing = Не найден

# Storage item line. { $size } is a size such as 2.1 MB.
settings-m-storage-in-attachments = { $size } во вложениях

# Storage item line for an Output or work folder inside the Task's Scratch.
settings-m-storage-in-scratch = В её черновиках

# Summary of files a bulk action moves to the trash, such as "3 items, 2.1 MB".
settings-m-storage-batch-summary = { $count ->
    [one] { $count } элемент, { $size }
    [few] { $count } элемента, { $size }
    [many] { $count } элементов, { $size }
   *[other] { $count } элемента, { $size }
}

# Count of files, such as "3 items".
settings-m-storage-items = { $count ->
    [one] { $count } элемент
    [few] { $count } элемента
    [many] { $count } элементов
   *[other] { $count } элемента
}

# Message after files were moved to the trash. { $size } is the space freed.
settings-m-storage-trashed = { $count ->
    [one] В корзину перемещён { $count } элемент ({ $size }).
    [few] В корзину перемещено { $count } элемента ({ $size }).
    [many] В корзину перемещено { $count } элементов ({ $size }).
   *[other] В корзину перемещено { $count } элемента ({ $size }).
}

# Storage settings, tooltip on a deleted Task that can't be picked for bulk cleanup.
settings-m-storage-nothing-to-clean = Остались только файлы в ваших папках или в домашней папке: удаляйте их по одному.

settings-m-storage-hidden-tasks = { $count ->
    [one] Скрыта { $count } удалённая задача, от которой на диске ничего не осталось.
    [few] Скрыты { $count } удалённые задачи, от которых на диске ничего не осталось.
    [many] Скрыто { $count } удалённых задач, от которых на диске ничего не осталось.
   *[other] Скрыто { $count } удалённой задачи, от которой на диске ничего не осталось.
}

# Storage settings, bulk summary under the list. "Tasks" are Concierge Tasks.
settings-m-storage-bulk-summary = { $count ->
    [one] { $count } задача, { $size }
    [few] { $count } задачи, { $size }
    [many] { $count } задач, { $size }
   *[other] { $count } задачи, { $size }
}

# Dialog title before deleting one picked Task. { $title } is the Task's title.
settings-m-storage-bulk-delete-one = Удалить «{ $title }»?

# Dialog title before deleting several picked Tasks.
settings-m-storage-bulk-delete-many = { $count ->
    [one] Удалить { $count } задачу?
    [few] Удалить { $count } задачи?
    [many] Удалить { $count } задач?
   *[other] Удалить { $count } задачи?
}

# Dialog text when the one picked Task was deleted already. { $size } is the space its files take.
settings-m-storage-bulk-description-already-one = Она уже удалена. Её черновики и файлы сессий ({ $size }) будут перемещены в корзину. Файлы, которые она создала в ваших папках или в домашней папке, останутся.

# Dialog text when every picked Task was deleted already.
settings-m-storage-bulk-description-already-many = Они уже удалены. Их черновики и файлы сессий ({ $size }) будут перемещены в корзину. Файлы, которые они создали в ваших папках или в домашней папке, останутся.

# Dialog text when the one picked Task is live.
settings-m-storage-bulk-description-live-one = Её диалог исчезнет, а черновики и файлы сессий ({ $size }) будут перемещены в корзину. Файлы, которые она создала в ваших папках или в домашней папке, останутся.

# Dialog text when several live Tasks are picked.
settings-m-storage-bulk-description-live-many = Их диалоги исчезнут, а черновики и файлы сессий ({ $size }) будут перемещены в корзину. Файлы, которые они создали в ваших папках или в домашней папке, останутся.

# Dialog text when live Tasks are picked together with exactly one that was deleted already.
settings-m-storage-bulk-description-mixed-one = Их диалоги исчезнут, а черновики и файлы сессий ({ $size }) будут перемещены в корзину. Одна из них уже удалена, и у неё остались только файлы. Файлы, которые они создали в ваших папках или в домашней папке, останутся.

# Dialog text when live Tasks are picked together with { $already } that were deleted already (two or more).
settings-m-storage-bulk-description-mixed-many = Их диалоги исчезнут, а черновики и файлы сессий ({ $size }) будут перемещены в корзину. Уже удалены: { $already }, у них остались только файлы. Файлы, которые они создали в ваших папках или в домашней папке, останутся.

# Storage settings, row over the list while nothing is picked.
settings-m-storage-select-all = Выбрать все

# Storage settings, row over the list. { $picked } of { $selectable } Tasks are picked and take { $size }.
settings-m-storage-selection-line = Выбрано { $picked } из { $selectable } · { $size }

# Message after Tasks were deleted from the Storage list.
settings-m-storage-bulk-deleted = { $count ->
    [one] Удалена { $count } задача.
    [few] Удалено { $count } задачи.
    [many] Удалено { $count } задач.
   *[other] Удалено { $count } задачи.
}

# Error when the one live Task could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-one = Не удалось удалить задачу. ({ $error })

# Error when some of several live Tasks could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-many = Не удалось удалить задач: { $failed } из { $asked }. ({ $error })

# Delete Task dialog text when the Task's storage was not read yet.
settings-m-storage-deletion-general = Её диалог исчезнет, а черновики и файлы сессий будут перемещены в корзину. Файлы, которые она изменила в ваших папках, останутся.

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-scratch = её черновики ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-claude = её сессия Claude Code ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-codex = её сессия Codex ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-pi = её сессия Pi ({ $size })

# Part of the delete question: the Muse Code session. { $size } is its size, such as 48 KB.
settings-m-storage-deletion-muse = её сессия Muse Code ({ $size })

# Delete Task dialog text when no files go to the trash.
settings-m-storage-deletion-nothing = Её диалог исчезнет.

# Delete Task dialog text when one thing goes to the trash. { $what } is such as "its Scratch (2.1 MB)".
settings-m-storage-deletion-one = Её диалог исчезнет, а в корзину будет перемещено: { $what }.

# Delete Task dialog text when two things go to the trash.
settings-m-storage-deletion-two = Её диалог исчезнет, а в корзину будет перемещено: { $first } и { $second }.

# Delete Task dialog, added after the text above when the Task created Outputs outside its Scratch.
settings-m-storage-deletion-with-outputs = { $moved } Она также создала файлы ниже. Они останутся, если вы их не отметите.

# Network settings, line at the top of the pane: what the lists are for and when a change takes hold.
settings-m-network-applies-to = Действует для каждой задачи и запуска ниже уровня «Доступ к домашней папке» при следующем запуске их агента. Уже работающий агент сохраняет хосты, с которыми он начал.

# Network settings note on what no list can do. `:28981` is a port.
settings-m-network-ports-note = Ниже уровня «Доступ к домашней папке» задачи могут обращаться только к портам 80 и 443. Для другого порта, например Paperless на `:28981`, используйте доступ к домашней папке.

# Network settings note on why a host on this computer can stay blocked after it was added.
settings-m-network-localhost-note = Имя, которое указывает только на этот компьютер, остаётся заблокированным, если в список не добавлен и `localhost` или его адрес.

# Network settings line above the user's own hosts. Folder access and Sandboxed are access levels.
settings-m-network-your-hosts-line = Доступ к папкам открывает эти хосты. Уровень «В песочнице» — нет: он ограничивается хостами, которые нужны его харнессу.

# Network settings line above a Connector's hosts. Home access, Sandboxed are access levels.
settings-m-network-servers-line = Каждый коннектор обращается к своим хостам на каждом уровне ниже «Доступ к домашней папке», включая «В песочнице».

# Network settings line above the built-in hosts.
settings-m-network-built-in-line = Каждая задача уже получает эти хосты.

# Network settings line above the hosts a Task's proxy refused.
settings-m-network-refused-line = Добавьте хост, чтобы доступ к папкам мог к нему обращаться. Задачи пробовали эти хосты, и им отказали.

# Alert note when the network settings file is invalid; what is wrong with the file shows under it.
settings-m-network-problem-note = Задачи ниже уровня «Полный доступ» не запустятся, пока файл сетевых настроек не будет исправлен. Откройте его, исправьте проблему ниже и повторите.

# Placeholder of the host field while it is empty.
# Same as English.
settings-m-network-placeholder = example.com

# Refusal under the host field when the host is already listed. { $host } is the typed host.
settings-m-network-already-in-list = `{ $host }` уже есть в этом списке.

# Refusal under the host field when a listed pattern covers the typed host.
settings-m-network-list-covers = `{ $listed }` в этом списке уже охватывает `{ $host }`.

settings-m-network-invalid = `{ $host }` не является именем хоста, шаблоном `*.` или IP-адресом.
settings-m-network-apex = Это охватывает поддомены { $apex }, но не сам { $apex }. Добавьте { $apex } отдельно, если он тоже нужен.
settings-m-network-shared-service = { $service } размещает сайты кого угодно, поэтому *.{ $service } открывает задачам доступ ко всем из них, включая чужие. Укажите точный хост.
settings-m-network-top-level = *.{ $domain } охватывает все сайты в .{ $domain }. Вместо этого перечислите нужные хосты.

# Refusal under the host field when a built-in host is reached at every access level.
settings-m-network-reached-every-level = Каждый уровень уже обращается к `{ $host }`.

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-every-level-through = Каждый уровень уже обращается к `{ $host }` через `{ $through }`.

# Refusal under the host field when a built-in host is reached by Folder access.
settings-m-network-reached-folder-access = Доступ к папкам уже обращается к `{ $host }`.

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-folder-access-through = Доступ к папкам уже обращается к `{ $host }` через `{ $through }`.

# About, and the copied version info: the build of a development build.
settings-m-about-development-build = Сборка для разработки

# About, "Installed" row: the app was built from source, not installed as an AppImage or from Nix.
settings-m-about-install-mac-app = Приложение для Mac
settings-m-about-install-source = Собрано из исходников

# Copied version info line. { $build } is a commit and date, or the development build text.
settings-m-about-build-line = Сборка: { $build }

# Copied version info line. { $install } is AppImage, Nix or the built-from-source text.
settings-m-about-installed-line = Установлено: { $install }

# Copied version info line. { $id } is the app id, such as dev.ensemblr.concierge.
settings-m-about-app-id-line = Идентификатор приложения: { $id }

# Copied version info line. { $version } is the daemon's version.
settings-m-about-service-line = Фоновая служба: { $version }

# Row label in the report's App section.
settings-m-about-row-version = Версия

# Row label in the report's App section.
settings-m-about-row-build = Сборка

# Row label in the report's App section.
settings-m-about-row-installed = Установлено

# Row label in the report's App section.
settings-m-about-row-app-id = Идентификатор приложения

# Shortcuts settings, command name: start a new chat.
settings-m-shortcuts-label-new-chat = Новый чат

# Shortcuts settings, command name: open Settings.
settings-m-shortcuts-label-open-settings = Открыть настройки

# Shortcuts settings, command name: search across all Tasks.
settings-m-shortcuts-label-search-tasks = Поиск по всем задачам

# Shortcuts settings, command name: go to the previous Task in the sidebar.
settings-m-shortcuts-label-previous-task = Предыдущая задача

# Shortcuts settings, command name: go to the next Task in the sidebar.
settings-m-shortcuts-label-next-task = Следующая задача

# Shortcuts settings, command name: scroll to the message the user wrote before.
settings-m-shortcuts-label-previous-prompt = Предыдущий промпт

# Shortcuts settings, command name: scroll to the message the user wrote after.
settings-m-shortcuts-label-next-prompt = Следующий промпт

# Shortcuts settings, command name: toggle the sidebar.
settings-m-shortcuts-label-toggle-sidebar = Показать или скрыть боковую панель

# Shortcuts settings, command name: toggle the Outputs panel.
settings-m-shortcuts-label-toggle-outputs = Показать или скрыть результаты

# Shortcuts settings, command name on macOS: the app stays in the menu bar, so this closes windows only.
settings-m-shortcuts-label-close-all-windows = Закрыть все окна

# Shortcuts settings, command name on Linux: quit the app.
settings-m-shortcuts-label-quit = Выйти

# Shortcuts settings, line under the search command.
settings-m-shortcuts-description-search-tasks = Ставит курсор в поле поиска на боковой панели.

# Shortcuts settings, line under the previous and next prompt commands.
settings-m-shortcuts-description-prompt-jump = Прокручивает открытую задачу к вашему предыдущему или следующему сообщению.

# Shortcuts settings, line under the close-all-windows command on macOS.
settings-m-shortcuts-description-quit-mac = Concierge продолжает работать в строке меню. Выйти можно из значка в строке меню.

# Shortcuts settings, line under the quit command on Linux.
settings-m-shortcuts-description-quit = Работает из любого окна Concierge.

# Shortcuts settings, warning under a command whose keystroke another command has. { $command } is that command's name.
settings-m-shortcuts-clash-command = Это же сочетание у команды «{ $command }»

# Shortcuts settings, warning under a command whose keystroke text fields act on.
settings-m-shortcuts-clash-text-fields = Эту клавишу используют текстовые поля

# Send key setting, detail under the Enter option on Linux.
settings-m-shortcuts-detail-enter-linux = Shift+Enter добавляет новую строку.

# Send key setting, detail under the Enter option on macOS. ⇧ is the Shift key glyph.
settings-m-shortcuts-detail-enter-mac = ⇧Enter добавляет новую строку.

# Send key setting, detail under the Ctrl+Enter (⌘Enter on macOS) option.
settings-m-shortcuts-detail-ctrl-enter = Enter добавляет новую строку.

# Composer hint. { $keys } is the key that sends, such as Enter or Ctrl+Enter.
settings-m-shortcuts-hint-send = { $keys }: отправить

# Quick panel hint under an answer. { $keys } is the key that sends.
settings-m-shortcuts-hint-quick-panel = { $keys } — спросить · Esc — закрыть

# Skills section, text under the section title. Scratch is a Task's own folder.
settings-m-skills-intro = Навыки — это инструкции, которые каждый агент загружает, когда они подходят к работе. Они синхронизируются с вашими другими системами. Ниже уровня «Полный доступ» задача оставляет новые навыки в своих черновиках, чтобы вы их добавили.

# Skills section, line under the Concierge Skills title.
settings-m-skills-concierge-line = Новые задачи получают включённые навыки наряду с собственными навыками каждого агента.

# Skills section, shown when the list of Concierge Skills is empty.
settings-m-skills-none-yet = Навыков Concierge пока нет. Добавьте один, и его сможет использовать каждый агент.

# Skills section, line under the agents' own skills title.
settings-m-skills-harnesses-line = Их хранят сами агенты, поэтому Concierge только показывает их. Добавляйте и удаляйте их в самом агенте.

# Skills section, shown when an agent's list holds none.
settings-m-skills-no-own = Собственных навыков пока нет.

# Delete dialog title. { $name } is the Skill's name.
settings-m-skills-delete-title = Удалить «{ $name }»?

# Delete dialog text under the title.
settings-m-skills-delete-note = Новые задачи перестанут его получать на всех системах вашего аккаунта. Это нельзя отменить.

# Count of an agent's own skills, next to its name.
settings-m-skills-counted = { $count ->
    [0] Нет навыков
    [one] { $count } навык
    [few] { $count } навыка
    [many] { $count } навыков
   *[other] { $count } навыка
}

# Where an agent keeps its skills, one folder. { $directory } is a path in backticks, drawn as code.
settings-m-skills-looks-in-one = Ищет в { $directory }.

# Where an agent keeps its skills, several folders. { $first } is a comma-separated list of paths in backticks, { $last } the final one.
settings-m-skills-looks-in-many = Ищет в { $first } и { $last }.

# Skill editor title for a new Skill.
settings-m-skills-new-title = Новый навык

# Skill editor title for an existing Skill. { $name } is the Skill's name.
settings-m-skills-edit-title = Изменить «{ $name }»

# Where on macOS the user turns Concierge back on after turning it off. Match the wording of the system's own Settings app.
settings-m-open-at-login-login-items = Системные настройки › Основные › Объекты входа и расширения

# Open at login row where a Nix configuration decides.
settings-m-open-at-login-managed-by-nix = Управляется вашей конфигурацией Nix.

# Open at login row when the user turned the Mac app off in System Settings. { $where } is the System Settings path.
settings-m-open-at-login-system-settings = Concierge выключен в разделе { $where }. Включите его там снова.

# Open at login row on Linux where home-manager decides. { $option } is a home-manager option name.
settings-m-open-at-login-nix-linux = Измените это через `{ $option }`.

# Open at login row on macOS where a Nix configuration decides.
settings-m-open-at-login-nix-mac = Измените это там, где ваша конфигурация Nix запускает Concierge.

# Open at login row when the AppImage leaves the autostart entry to another installation.
settings-m-open-at-login-other-installation = Concierge также установлен здесь другим способом, например через home-manager, и AppImage не трогает ту установку. Измените это там, где она настроена.

# Open at login row on Linux for a build that is neither the AppImage nor started by Nix.
settings-m-open-at-login-nothing-linux = При входе открываются только AppImage или Concierge из Nix. Эта сборка не относится ни к тому, ни к другому.

# Open at login row on macOS for a binary run outside its app bundle.
settings-m-open-at-login-nothing-mac = При входе открывается только Concierge.app из папки «Программы». Эта сборка запущена вне пакета приложения.

# Recovery key field, while it is empty. Shows the shape of the key; keep the groups of four.
# Same as English.
settings-m-keys-placeholder = XXXX-XXXX-XXXX-…

# Recovery key row while signing in to an Account that exists already.
settings-m-keys-sign-in-key-line = Всё в аккаунте зашифровано им. Без него эта система войдёт, но ничего не синхронизирует.

# Row that unlocks an Account. The key is 32 letters and digits.
settings-m-keys-unlock-line = 32 буквы и цифры, как вы их записали.

# Fingerprint row in Settings. Collaborators are the people a Task is shared with.
settings-m-keys-fingerprint-line = Что видят участники у вас. Если у них отпечаток другой, ничем не делитесь, пока они не совпадут.

# Recovery key row of an Account that can make a new key.
settings-m-keys-recovery-row-line = Открывает этот аккаунт на новой системе.

# Dialog title before a new Recovery key replaces the old one.
settings-m-keys-new-key-title = Создать новый ключ восстановления?

# Dialog note under the new-key question.
settings-m-keys-new-key-note = Текущий ключ восстановления перестанет работать. Новая система сможет читать аккаунт только с новым ключом. Системы, где вход уже выполнен, продолжат синхронизироваться.

# Title of the screen that shows a Recovery key made with the Account.
settings-m-keys-save-title = Сохраните ключ восстановления

# Title of the screen that shows a Recovery key that replaced another.
settings-m-keys-save-new-title = Сохраните новый ключ восстановления

# Line on the Recovery key screen saying what the key is for.
settings-m-keys-save-line = Новой системе нужен этот ключ, чтобы читать что-либо в аккаунте. Храните его в менеджере паролей или запишите. Он показывается только один раз.

# Line on the Recovery key screen saying the old key no longer works.
settings-m-keys-old-key-gone = Старый ключ восстановления больше не работает.

# Warning on the Recovery key screen about losing the key.
settings-m-keys-loss-warning = Если вы потеряете этот ключ и все системы, где выполнен вход в аккаунт, данные пропадут навсегда. Никто не сможет их восстановить, включая оператора сервера.

# Checkbox label that has to be ticked before the Recovery key screen closes.
settings-m-keys-kept-label = Мой ключ сохранён в надёжном месте

# Line above the fingerprints in a shared Task's Collaborator list.
settings-m-keys-compare-line = Сверьте отпечаток ключа каждого участника с ним лично по другому каналу связи. Если отпечатки различаются, возможна подмена ключа. Делитесь данными только после того, как убедитесь, что отпечатки совпадают.

# Warning under a Collaborator whose key changed after they were invited.
settings-m-keys-changed-since-invited = После приглашения ключ участника изменился. Прежде чем снова делиться данными, сверьте с ним этот отпечаток.

# Warning under the Task's starter whose key changed after the Collaborator joined.
settings-m-keys-changed-since-joined = С тех пор как вы присоединились, ключ участника изменился. Прежде чем снова делиться данными, сверьте с ним этот отпечаток.

# Line under the Recovery key screen's title. { $email } is the Account's email, { $host } the server.
settings-m-keys-for-line = Для `{ $email }` на `{ $host }`.

# Defaults for new Tasks, error line when a change failed. { $error } is the daemon's reason.
settings-m-defaults-change-failed = Не удалось изменить значения по умолчанию. Попробуйте ещё раз. ({ $error })

# Network settings, error line when a change to the hosts failed. { $error } is the daemon's reason.
settings-m-network-change-failed = Не удалось изменить хосты. Попробуйте ещё раз. ({ $error })

# Skills section, error line when turning a Skill on or off failed. { $error } is the daemon's reason.
settings-m-skills-toggle-failed = Не удалось включить или выключить навык. Попробуйте ещё раз. ({ $error })

# Skills section, error line when deleting a Skill failed. { $error } is the daemon's reason.
settings-m-skills-delete-failed = Не удалось удалить навык. Попробуйте ещё раз. ({ $error })

# Skills section, error line when reading a Skill failed. { $error } is the daemon's reason.
settings-m-skills-read-failed = Не удалось прочитать навык. ({ $error })

# Storage settings, error line when removing a Task from the Sync server failed. { $error } is the reason.
settings-m-storage-remove-failed = Не удалось удалить с сервера. Попробуйте ещё раз. ({ $error })

# Storage settings, error line when moving files to the trash failed. { $error } is the reason.
settings-m-storage-trash-failed = Не удалось переместить в корзину. Попробуйте ещё раз. ({ $error })

# Storage settings, error line when moving deleted Tasks' files to the trash failed. { $error } is the reason.
settings-m-storage-bulk-trash-failed = Не удалось переместить их файлы в корзину. ({ $error })

# Open at login row, error line when changing the setting failed. { $error } is the reason.
settings-m-open-at-login-change-failed = Не удалось изменить, открывается ли Concierge при входе. Попробуйте ещё раз. ({ $error })

# Open at login row, error line when reading what starts at login failed. { $error } is the reason.
settings-m-open-at-login-read-failed = Не удалось прочитать, что запускается при входе. ({ $error })

## Settings panes: General, Hotkeys, Network, Storage, Skills, About, Defaults, Ensemblr Bridge, Connectors, and the parts they share.

# General pane, the Open at login row's description.
settings-general-open-at-login-description = Запускать Concierge при входе в систему.

# General pane, under the Startup heading (macOS).
settings-general-startup-line-macos = При входе Concierge запускается в строке меню, без открытого окна. Автоматизации запускаются при входе в любом случае.

# General pane, under the Startup heading (Linux).
settings-general-startup-line-other = При входе Concierge запускается в трее, без открытого окна. Автоматизации запускаются при входе в любом случае.

# General pane, shown while the system hasn't answered yet.
settings-general-checking = Проверяю, что запускается при входе…

# General pane, the locked value when a Nix configuration turns Open at login on; keep it short.
settings-general-on = Вкл.

# General pane, the locked value when a Nix configuration turns Open at login off; keep it short.
settings-general-off = Выкл.

# General pane, the label of the Open at login row.
settings-general-open-at-login = Открывать при входе

# General pane, button that reads the login list again after a failure.
settings-general-try-again = Повторить

# General pane, the section heading.
settings-general-startup = Запуск

# Settings panes, button that loads a pane again after a failure.
settings-parts-try-again = Повторить

# About pane, under the name. { $version } is the version number.
settings-about-version = Версия { $version }

# About pane, row label for the build.
settings-about-build = Сборка

# About pane, row label for how Concierge was installed.
settings-about-installed = Установлено

# About pane, row label for who made Concierge.
settings-about-creator = Автор

# About pane, row label for the application id.
settings-about-app-id = Идентификатор приложения

# About pane, row label for the background service.
settings-about-background-service = Фоновая служба

# About pane, row label for the license.
settings-about-license = Лицензия

# About pane, row label for the Rust crates' licenses.
settings-about-rust-crates = Крейты Rust

# About pane, heading of the open source software section.
settings-about-open-source = Программы с открытым кодом

# About pane, button that copies the version info; keep it short.
settings-about-copy-version = Копировать сведения о версии

# About pane, shown beside the Copy button for a moment after copying.
settings-about-copied = Скопировано

# About pane, tooltip of the Quit button. { $keys } is the shortcut.
settings-about-quit-tooltip = Выйти из Concierge ({ $keys })

# About pane, button that quits the app; keep it short.
settings-about-quit = Выйти из Concierge

# Connectors pane, heading of the section with the default for every Task.
settings-connectors-default-title = По умолчанию для каждой задачи

# Connectors pane, shown when reading the Connectors failed, before the reason.
settings-connectors-waiting-failed = Не удалось прочитать коннекторы

# Connectors pane, shown while the Connectors load.
settings-connectors-waiting-loading = Читаю коннекторы…

# Connectors pane, button that shows or hides how a Connector starts and its tools' own names.
settings-connectors-technical = Технические подробности

# Connectors pane, shown under an open Connector that listed no tools.
settings-connectors-no-tools = При последнем подключении он не предложил инструментов.

# Connectors pane, in an opened Connector that isn't connected and has no known tools.
settings-connectors-tools-once-connected = Инструменты появятся, когда он подключится.

# Connectors pane, button that shows or hides a Connector's tools. { $count } is how many.
settings-connectors-tools-count = Инструменты · { $count }

# Ensemblr Bridge pane, the line under the default section's heading.
settings-ensemblr-default-line = Эта настройка применяется ко всем задачам. Её можно изменить для отдельного проекта или задачи. Задаче также нужен связанный проект Ensemblr. Добавьте его на вкладке Ensemblr в проекте или кнопкой Bridge в поле ввода.

# Ensemblr Bridge pane, the line under the Messages heading.
settings-ensemblr-messages-line = Агенты Ensemblr могут писать в задачу здесь.

# Ensemblr Bridge pane, heading of the section that says how Ensemblr is.
settings-ensemblr-status = Статус

# Ensemblr Bridge pane, heading of the section with the default for every Task.
settings-ensemblr-default-title = По умолчанию для каждой задачи

# Ensemblr Bridge pane, heading of the section that picks the Task that takes Ensemblr's agents' messages.
settings-ensemblr-messages = Сообщения

# Defaults pane, shown when reading the defaults failed, before the reason.
settings-defaults-waiting-failed = Не удалось прочитать значения по умолчанию

# Defaults pane, shown while the defaults load.
settings-defaults-waiting-loading = Читаю значения по умолчанию…

# Defaults pane, the Harness row's description.
settings-defaults-harness-line = Агент, на котором начинается новая задача. Задача может переключиться до первого сообщения.

# Defaults pane, under the model section's heading.
settings-defaults-model-line = На какой модели работает новая задача Claude Code и как долго она размышляет перед ответом. Задачи других агентов начинаются с собственных значений по умолчанию. Если модель не предлагает выбранный уровень размышления, она использует ближайший.

# Defaults pane, heading of the Access level section.
settings-defaults-access-title = Уровень доступа

# Defaults pane, under the Access level heading.
settings-defaults-access-line = К чему получит доступ новая задача.

# Defaults pane, heading of the Approval mode section.
settings-defaults-approval-title = Режим подтверждения

# Defaults pane, under the Approval mode heading. Ask, Auto and Never ask are the mode names.
settings-defaults-approval-line = Нужно ли новой задаче запрашивать разрешение перед действием. В режимах «Спрашивать» и «Авто» действия за пределами уровня доступа требуют вашего разрешения. В режиме «Не спрашивать» такие действия запрещены.

# Defaults pane, heading of the Grants section.
settings-defaults-grants-title = Разрешения

# Defaults pane, under the Grants heading.
settings-defaults-grants-line = Что доступно новой задаче сверх её уровня доступа.

# Defaults pane, the Model row's description when the chosen model has none.
settings-defaults-model-fallback = Модель, на которой начинается новая задача.

# Defaults pane, label of the Model row.
settings-defaults-model = Модель

# Defaults pane, title of the section on the Subagents a Task's agent starts.
settings-defaults-agents-title = Суб-агенты

# Defaults pane, under that title.
settings-defaults-agents-line = Агенты, которых агент задачи запускает, чтобы разделить работу. Изменение действует для всех задач на этом компьютере со следующего хода.

# Defaults pane, label of the switch that lets a Task's agent start Subagents on other agents than its own, such as Codex from Claude Code.
settings-defaults-cross-harness = Оркестрация между харнессами

# Defaults pane, that switch's description.
settings-defaults-cross-harness-line = Агент задачи может запускать суб-агентов на любом установленном здесь агенте. Если выключено, он запускает их только на своём.

# Defaults pane, label of the switch for the Subagents an agent has itself. `{ $harness }` is its name, such as Codex.
settings-defaults-native-subagents = Собственные суб-агенты { $harness }

# Defaults pane, that switch's description.
settings-defaults-native-subagents-line = { $harness } может запускать суб-агентов и своими инструментами. Если выключено, он запускает их только через Concierge.

# Defaults pane, label of the row for Muse Code's Contributor mode, a setting of Muse Code's own.
settings-defaults-contributor = Режим Contributor

# Defaults pane, the Contributor mode row's description.
settings-defaults-contributor-line = С подпиской Muse компания Meta может обучать свои модели на ваших запросах, коде и ответах. Взамен вы получаете больший лимит.

# Defaults pane, Contributor mode: the choice that follows Muse Code's own setting.
settings-defaults-contributor-as-in-muse = Как задано в Muse Code

# Under that choice in the menu. /settings is a command in Muse Code; keep it.
settings-defaults-contributor-as-in-muse-line = Следует настройке в /settings самого Muse.

# Defaults pane, Contributor mode: the choice that turns it off for every Muse Code Task.
settings-defaults-contributor-off = Выключен

# Under that choice in the menu.
settings-defaults-contributor-off-line = Meta не обучает модели на том, что отправляют ваши задачи. Действует со следующего запуска задачи.

# Defaults pane, heading of the model and thinking level section.
settings-defaults-model-title = Модель и уровень размышления

# Defaults pane, label of the Harness row.
settings-defaults-harness = Харнесс

# Defaults pane, label of the Thinking level row.
settings-defaults-thinking = Уровень размышления

# Defaults pane, label of the switch that makes a Task's last level or mode the default.
settings-defaults-follow = Запоминать мой последний выбор

# Hotkeys pane, the recorder's button text while it waits for the new keys; keep it short, it sits in a button.
settings-hotkeys-recording = Нажмите новое сочетание · Esc — отмена

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Linux keyboards.
settings-hotkeys-needs-modifier-linux = Нажмите клавишу вместе с Ctrl, Alt или Super либо выберите функциональную клавишу (F1, F2 и т. д.).

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Mac keyboards.
settings-hotkeys-needs-modifier-mac = Нажмите клавишу вместе с Control, Option или Command либо выберите функциональную клавишу (F1, F2 и т. д.).

# Hotkeys pane, what an unbound global shortcut shows; keep it short.
settings-hotkeys-not-set = Не задано

# Hotkeys pane, under a global shortcut whose keys change only in the desktop's settings.
settings-hotkeys-change-in-desktop = Измените это в настройках клавиатуры вашего рабочего стола.

# Hotkeys pane, macOS: under a global shortcut that couldn't be registered.
settings-hotkeys-keys-taken = Эти клавиши уже использует другое приложение. Быструю панель по-прежнему можно открыть из значка в строке меню.

# Hotkeys pane, macOS: under a shortcut other than the Quick panel's that couldn't be registered.
settings-hotkeys-keys-taken-other = Эти клавиши уже использует другое приложение.

# Hotkeys pane, heading of the global shortcuts section.
settings-hotkeys-global-title = Глобальные сочетания

# Hotkeys pane, under the global shortcuts heading.
settings-hotkeys-global-line = Эти клавиши принадлежат вашему рабочему столу. Они работают из любого приложения, пока работает Concierge.

# Hotkeys pane, macOS: under the global shortcuts heading.
settings-hotkeys-global-line-mac = Эти клавиши назначает Concierge. Они работают из любого приложения, пока он запущен.

# Hotkeys pane, heading of the section that picks the key that sends a message.
settings-hotkeys-send-title = Отправлять сообщения клавишей

# Hotkeys pane, under the Send messages with heading.
settings-hotkeys-send-line = В главном окне и в быстрой панели.

# Hotkeys pane, button that resets every in-app shortcut.
settings-hotkeys-reset-all = Сбросить все к значениям по умолчанию

# Hotkeys pane, heading of the in-app shortcuts section.
settings-hotkeys-in-app-title = Сочетания в приложении

# Hotkeys pane, under the in-app shortcuts heading.
settings-hotkeys-in-app-line = Щёлкните по сочетанию клавиш или выберите его и нажмите Enter. Затем нажмите новое сочетание.

# Hotkeys pane, tooltip of a shortcut's keys button. { $command } is the command's name.
settings-hotkeys-change-for = Изменить сочетание для «{ $command }»

# Hotkeys pane, tooltip of the button that resets one shortcut. { $keys } are its default keys.
settings-hotkeys-back-to = Вернуть { $keys }

# Hotkeys pane, shown while the global shortcuts are being set up.
settings-hotkeys-setting-up = Настройка…

# Hotkeys pane, button that opens the desktop's shortcut settings; keep it short.
settings-hotkeys-change = Изменить…

# Hotkeys pane, warning when the desktop's shortcut settings couldn't be opened. { $failure } is the reason.
settings-hotkeys-settings-failed = Не удалось открыть настройки сочетаний клавиш рабочего стола. ({ $failure })

# Hotkeys pane, the value of a global shortcut that is turned off; keep it short.
settings-hotkeys-off = Выкл.

# Hotkeys pane, under a turned-off global shortcut. { $switch } is an environment variable name.
settings-hotkeys-turned-off = Выключено через { $switch }.

# Hotkeys pane, above the command to bind by hand.
settings-hotkeys-bind-by-hand = Назначьте эту команду на клавишу в настройках рабочего стола:

# Network pane, button that adds a refused host to the allowed hosts; keep it short.
settings-network-add = Добавить

# Network pane, button that hides the refused hosts; keep it short.
settings-network-dismiss = Скрыть

# Network pane, heading of the section that lists hosts a Task's proxy refused.
settings-network-refused-title = Отклонено для задачи

# Network pane, shown in an empty host list the user can add to.
settings-network-none-yet = Пока нет.

# Network pane, shown in an empty host list the user can't change.
settings-network-none = Нет.

# Network pane, heading of the section with the hosts the user allows.
settings-network-your-hosts-title = Ваши хосты

# Network pane, heading of the section with the hosts each Connector may reach.
settings-network-connectors-title = Коннекторы

# Network pane, row label for the hosts every level may reach.
settings-network-every-level = Каждый уровень

# Network pane, row label for the hosts Folder access adds.
settings-network-folder-access-adds = Добавляет доступ к папкам

# Network pane, heading of the section with the hosts that are always allowed.
settings-network-built-in-title = Встроенные

# Network pane, row label for the path of the settings file.
settings-network-file = Файл

# Network pane, row label for the path a settings file link points to.
settings-network-links-to = Ссылается на

# Network pane, button that opens the settings file; keep it short.
settings-network-open-settings-file = Открыть файл настроек

# Network pane, note under the lists. { $path } is where the list is kept; the backticks show it in the code font.
settings-network-kept-in = Concierge хранит этот список в `{ $path }`.

# Network pane, button that reads the network settings again; keep it short.
settings-network-try-again = Повторить

# Network pane, shown when the settings couldn't be read. { $failure } is the reason.
settings-network-load-failed = Не удалось прочитать сетевые настройки. Попробуйте ещё раз. ({ $failure })

# Network pane, shown while the network settings load.
settings-network-loading = Читаю сетевые настройки…

# Network pane, tooltip of the button that takes a host out of a list.
settings-network-remove = Убрать

# Network pane, label before the paths a Connector may read; keep it short, it has a fixed width.
settings-network-reads = Чтение

# Network pane, label before the paths a Connector may write; keep it short, it has a fixed width.
settings-network-writes = Запись

# Network pane, Pictures section, the switch row's description.
settings-network-pictures-load-line = Показывать изображения, на которые ссылается ответ. Concierge загружает каждое один раз по защищённому соединению и без файлов cookie и хранит его вместе с задачей. Пока это выключено, каждое изображение ждёт, когда вы нажмёте «Загрузить».

# Network pane, Pictures section, under its heading.
settings-network-pictures-line = Изображения в ответах берутся из ваших папок, файлов задачи и интернета.

# Network pane, Pictures section, label of the switch row.
settings-network-pictures-load = Загружать изображения из интернета

# Network pane, heading of the Pictures section.
settings-network-pictures-title = Изображения

# Skills pane, shown when listing the Skills failed, before the reason.
settings-skills-waiting-failed = Не удалось получить список навыков

# Skills pane, shown while the Skills load.
settings-skills-waiting-loading = Читаю навыки…

# Skills pane, button that starts a new Skill; keep it short.
settings-skills-new = Новый навык

# Skills pane, heading of the section with the Skills every agent gets.
settings-skills-concierge-title = Навыки Concierge

# Skills pane, heading of the section with the skills each installed agent keeps itself.
settings-skills-harnesses-title = Собственные навыки каждого агента

# Skills pane, button that hides a refusal message; keep it short.
settings-skills-dismiss = Скрыть

# Skills pane, under a Skill's description when the Machine has several Accounts. { $account } is the Account's name.
settings-skills-in-account = В аккаунте { $account }

# Skills pane, tooltip of the button that moves a Skill to another Account.
settings-skills-move = Переместить в аккаунт…

# Skills pane, tooltip of the button that edits a Skill.
settings-skills-edit = Изменить

# Skills pane, tooltip of the button that deletes a Skill. The dots mean a question follows.
settings-skills-delete = Удалить…

# Skills pane, the editor's line under its title. name: and description: are the SKILL.md front matter keys, which stay as they are.
settings-skills-editor-line = Весь файл SKILL.md. Ключ name: во вводной части задаёт название навыка, а description: говорит, когда агенту стоит его использовать.

# Skills pane, the editor's label before the Account picker.
settings-skills-account = Аккаунт

# Skills pane, editor button that saves the Skill; keep it short.
settings-skills-save = Сохранить

# Skills pane, editor button that closes the editor without saving; keep it short.
settings-skills-cancel = Отмена

# Skills pane, the confirm button of the dialog that deletes a Skill; keep it short.
settings-skills-delete-confirm = Удалить

# Storage pane, shown when measuring failed, before the reason.
settings-storage-waiting-failed = Не удалось измерить, сколько места занимает Concierge на диске

# Storage pane, shown while the daemon measures.
settings-storage-waiting-loading = Измеряю, сколько места занимает Concierge на диске…

# Storage pane, label of the measure-again button while it measures; keep it short.
settings-storage-measuring = Измерение…

# Storage pane, label of the button that measures again; keep it short.
settings-storage-refresh = Обновить

# Storage pane, button that hides the notices after a move to the trash; keep it short.
settings-storage-dismiss = Скрыть

# Storage pane, warning heading over the files the daemon kept. { $what } is a count with its noun, such as "2 files".
settings-storage-stayed = Остались на месте: { $what }

# Storage pane, the cleanup row's description when no deleted Task has files left.
settings-storage-nothing-to-clean = Очищать нечего.

# Storage pane, button that opens the question about cleaning up deleted Tasks; keep it short.
settings-storage-clean-up = Очистить…

# Storage pane, label of the cleanup row.
settings-storage-deleted-files = Файлы удалённых задач

# Storage pane, heading of the cleanup section.
settings-storage-cleanup-title = Очистка удалённых задач

# Storage pane, button that opens the question about removing every orphan; keep it short.
settings-storage-remove-all = Удалить все…

# Storage pane, title of the question about removing every orphan.
settings-storage-remove-orphans-title = Удалить все ничейные файлы?

# Storage pane, heading of the orphans section.
settings-storage-orphans-title = Ничейные файлы

# Storage pane, heading of the speech model section.
settings-storage-speech-title = Речевые модели

# Storage pane, title of the question about cleaning up deleted Tasks.
settings-storage-cleanup-question = Очистить удалённые задачи?

# Storage pane, tooltip of the button that opens a file or folder.
settings-storage-open = Открыть

# Storage pane, tooltip of the button that shows a file or folder in the file manager.
settings-storage-show = Показать в файловом менеджере

# Storage pane, tooltip of the button that moves a file or folder to the trash.
settings-storage-move-to-trash = Переместить в корзину

# Storage pane, title of the question before moving one file or folder to the trash. { $name } is its name.
settings-storage-move-question = Переместить «{ $name }» в корзину?

# Storage pane, button that opens the question about deleting the picked Tasks; keep it short.
settings-storage-delete = Удалить…

# Storage pane, heading of the totals section.
settings-storage-on-disk = На диске

# Storage pane, small text after the total size, as in "1.2 GB in total".
settings-storage-in-total = всего

# Storage pane, the confirm button of the question about moving files to the trash; keep it short.
settings-storage-confirm-trash = В корзину

# Storage pane, the confirm button of the question about deleting the picked Tasks; keep it short.
settings-storage-confirm-delete = Удалить

# Storage pane, beside a Task in the delete question when the Task is already deleted.
settings-storage-deleted-already = Уже удалена

# Storage pane, under the list in the trash questions. { $summary } is a count and a size, such as "3 items, 2.1 MB".
settings-storage-total = Итого: { $summary }

# Storage pane, shown in the Tasks list when the filters match no Task.
settings-storage-no-match = Подходящих задач нет.

# Storage pane, shown in the Tasks list when the Tasks that remain keep no files.
settings-storage-no-files = Ни одна задача не хранит ничего на диске.

# Storage pane, shown in the Tasks list when there are no Tasks.
settings-storage-no-tasks = Задач пока нет.

# Storage pane, heading of the Tasks section.
settings-storage-tasks-title = Задачи

# Storage pane, label before the sort buttons.
settings-storage-sort-by = Сортировка

# Storage pane, button on a deleted Task that removes it from the Sync server.
settings-storage-remove-from-server = Удалить с сервера

# Storage pane, the confirm button of the question about removing a Task from the Sync server; keep it short.
settings-storage-remove = Удалить

# Storage pane, small mark beside a deleted Task's title; keep it short.
settings-storage-deleted = Удалена

# Storage pane, shown under an open Task that keeps no files.
settings-storage-nothing-on-disk = На диске ничего нет.

# Settings, the line under the Ensemblr Bridge page's title.
settings-view-ensemblr-intro = Позволяет задачам здесь запускать агентов в Ensemblr и управлять ими, а этим агентам — писать в ответ.

# Settings, tooltip of the Back button in the narrow header. (Esc) is the key that does the same.
settings-view-back-tip = Назад (Esc)

# Settings, the word before the section's name in the narrow header; keep it short.
settings-view-title = Настройки

# Settings, the Back button at the top of the section list; keep it short.
settings-view-back = Назад

## Settings, General pane: the Language section (ADR 0212).

# General pane, heading of the Language section.
settings-language-title = Язык

# General pane, the label of the row that picks the language.
settings-language-row = Язык

# General pane, the line under the Language row's label.
settings-language-description = Язык интерфейса Concierge.

# General pane, first choice of the language picker: follow the computer's language. Other choices are language names in their own language and are not translated.
settings-language-system = Как в системе

# Settings panes, the failure line: what failed, then why. $what is the pane's own sentence, $reason the daemon's words.
# Same as English.
settings-parts-failed-with-reason = { $what }: { $reason }

# General pane, heading of the dictation section.
settings-dictation-title = Диктовка

# General pane, label of the row that picks the speech model dictation uses.
settings-dictation-model = Речевая модель
