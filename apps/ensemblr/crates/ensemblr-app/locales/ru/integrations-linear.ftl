## Linear's view, account and failure words.

# What `failure` says. Case: linear-client-id-missing.
integrations-linear-failure-linear-client-id-missing = В этой сборке не настроено приложение Linear.
# What `failure` says. Case: linear-not-connected.
integrations-linear-failure-linear-not-connected = Подключите Linear, чтобы видеть его задачи.
# What `failure` says. Case: linear-reconnect-required.
integrations-linear-failure-linear-reconnect-required = Войдите в этот аккаунт Linear снова.
# What `failure` says. Case: linear-ambiguous-account.
integrations-linear-failure-linear-ambiguous-account = Эта задача есть в нескольких организациях. Выберите организацию.
# What `failure` says.
integrations-linear-failure-linear-not-found = В Linear нет задачи { $issue }.
# What `failure` says. Case: linear-rate-limited.
integrations-linear-failure-linear-rate-limited = Linear ограничивает запросы. Повторите чуть позже.
# What `failure` says. Case: linear-permission-denied.
integrations-linear-failure-linear-permission-denied = Linear не разрешил это изменение.
# What `failure` says. Case: linear-unreachable.
integrations-linear-failure-linear-unreachable = Не удалось связаться с Linear.
# What `failure` says. Case: linear-sign-in-timed-out.
integrations-linear-failure-linear-sign-in-timed-out = Время входа в Linear истекло.
# What `failure` says. Case: linear-sign-in-denied.
integrations-linear-failure-linear-sign-in-denied = Вход в Linear отклонён.
# What `failure` says. Case: linear-sign-in-canceled.
integrations-linear-failure-linear-sign-in-canceled = Вход в Linear отменён.
# What `failure` says. Case: linear-sign-in-ports-busy.
integrations-linear-failure-linear-sign-in-ports-busy = Нет свободного локального порта обратного вызова для входа в Linear.
# What `failure` says. Case: linear-asset-host-refused.
integrations-linear-failure-linear-asset-host-refused = Это изображение загружено не с хоста загрузок Linear.
# Why an organization's issues didn't load, as the clause after its name. Case: reconnect-required.
integrations-linear-why-reconnect-required = войдите снова в настройках
# Why an organization's issues didn't load, as the clause after its name. Case: rate-limited.
integrations-linear-why-rate-limited = Linear ограничивает запросы
# Why an organization's issues didn't load, as the clause after its name. Case: permission-denied.
integrations-linear-why-permission-denied = Linear отказал в доступе
# Why an organization's issues didn't load, as the clause after its name. Case: unreachable.
integrations-linear-why-unreachable = не удалось связаться с Linear
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
# Same as English.
integrations-linear-narrowed-account = { $organization } ({ $why })
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
integrations-linear-narrowed = Не удалось загрузить новые задачи из { $who }. Показаны ранее загруженные задачи.
# Loads the list again after some organizations failed.
integrations-linear-retry = Повторить
# What `notice` says. Case: linear-narrowed.
integrations-linear-notice-linear-narrowed = Не удалось загрузить новые задачи из всех организаций. Показаны ранее загруженные задачи.
# What `notice` says. Case: linear-revoke-failed.
integrations-linear-notice-linear-revoke-failed = Аккаунт удалён здесь, но Linear не подтвердил отзыв доступа.
# What `notice` says. Case: linear-close-out-skipped.
integrations-linear-notice-linear-close-out-skipped = Связанная задача не перемещена, потому что её организация здесь не подключена.
# Issues.
integrations-linear-issues = Задачи
# Reset filters.
integrations-linear-reset-filters = Сбросить фильтры
# Refresh's tooltip: what it reloads.
integrations-linear-refresh = Перезагрузить задачи
# The search box's placeholder: what it searches.
integrations-linear-search = Поиск по названию или номеру
# While Linear's search answers and the loaded issues hold no match.
integrations-linear-searching = Поиск задач…
# The empty search's way out.
integrations-linear-clear-search = Очистить поиск
# The list's words when `query` matches no issue.
integrations-linear-no-match = Нет задач по запросу «{ $query }».
# Connect.
integrations-linear-connect = Подключить Linear
# Disconnect.
integrations-linear-disconnect = Отключить
# The question before a Linear organization is disconnected.
integrations-linear-disconnect-title = Отключить эту организацию Linear?
# What disconnecting removes.
integrations-linear-disconnect-body = Её токен и кэшированные задачи будут удалены с этого компьютера.
# Reconnect.
integrations-linear-reconnect = Подключить снова
# The open issue's Edit, beside its title.
integrations-linear-edit-issue = Изменить задачу
# The open issue's way to its page on Linear, beside Edit.
integrations-linear-open-in-linear = Открыть в Linear
# Loading.
integrations-linear-loading = Загрузка задач…
# Empty.
integrations-linear-empty = Нет задач, подходящих под эти фильтры.
# Above the open issue when it replaces the list in a narrow window.
integrations-linear-back = Назад к задачам
# Pick.
integrations-linear-pick = Выберите задачу, чтобы прочитать подробности.
# Comments.
integrations-linear-comments = Комментарии
# Description.
integrations-linear-description = Описание
# Priority.
integrations-linear-priority = Приоритет
# Accounts.
# Same as English.
integrations-linear-accounts = Linear
# Accounts line.
integrations-linear-accounts-line = Подключённые организации. Какие их задачи относятся к репозиторию, выберите в разделе { settings-rows-repository } › { settings-pane-issues }.
# The connect row's name while no account is listed.
integrations-linear-not-connected = Ни один аккаунт Linear не подключён
# All organizations.
integrations-linear-all-organizations = Все организации
# Organization.
# All teams.
integrations-linear-all-teams = Все команды
# Team.
integrations-linear-team = Команда
# Any assignee.
integrations-linear-any-assignee = Любой исполнитель
# Assigned to me.
integrations-linear-assigned-to-me = Назначено мне
# Unassigned.
integrations-linear-unassigned = Без исполнителя
# State.
integrations-linear-state = Статус
# The state filter with none chosen.
integrations-linear-all-states = Все статусы
# A workflow type's name, where Linear's own state name isn't known. Case: triage.
integrations-linear-state-triage = Разбор
# A workflow type's name, where Linear's own state name isn't known. Case: backlog.
integrations-linear-state-backlog = Бэклог
# A workflow type's name, where Linear's own state name isn't known. Case: unstarted.
integrations-linear-state-unstarted = Не начато
# A workflow type's name, where Linear's own state name isn't known. Case: started.
integrations-linear-state-started = Начато
# A workflow type's name, where Linear's own state name isn't known. Case: completed.
integrations-linear-state-completed = Завершено
# A workflow type's name, where Linear's own state name isn't known. Case: canceled.
integrations-linear-state-canceled = Отменено
# A workflow type's name, where Linear's own state name isn't known. Case: open.
integrations-linear-state-open = Открыто
# Assignee.
integrations-linear-assignee = Исполнитель
# No states.
integrations-linear-no-states = Статусы неизвестны
# Title.
integrations-linear-title = Название
# Writes the title and the description, then leaves editing.
integrations-linear-save = Сохранить
# Leaves editing, dropping what wasn't saved.
integrations-linear-cancel = Отмена
# The issue window's label. Case: window.
integrations-linear-scope-window = Недавние
# The issue window's label. Case: started.
integrations-linear-scope-started = Начатые
# The issue window's label. Case: unstarted.
integrations-linear-scope-unstarted = Не начатые
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-urgent = Срочный
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-high = Высокий
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-medium = Средний
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-low = Низкий
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-no-priority = Без приоритета
# An issue with no description.
integrations-linear-no-description = Описания нет.
# No comments.
integrations-linear-no-comments = Комментариев пока нет.
# An issue in no Linear project.
integrations-linear-no-project = Нет проекта Linear
# Why Connect Linear is off with no OAuth app.
integrations-linear-no-client-id = В этой сборке нет приложения Linear для входа. Добавьте client ID вашего OAuth-приложения Linear как app.linear.clientId в config.json.
# The Connect button while the sign-in starts.
integrations-linear-starting = Запуск…
# Why Connect Linear is off with no secret store.
integrations-linear-store-first = Сначала выберите хранилище секретов выше.
# An organization whose token lapsed.
integrations-linear-reconnect-required = Нужно подключить снова
# An account that signs in fine.
integrations-linear-connected = Подключено
# Stops a sign-in under way.
integrations-linear-cancel-sign-in = Отменить вход
# An organization's line: who is signed in, and its state.
integrations-linear-signed-in-as = Вход выполнен как { $viewer } · { $state }
# An account row's line: who signed in, its state, and why Reconnect is off when it is.
integrations-linear-account-line-blocked = Вход выполнен как { $viewer } · { $state }. { $why }
# The Settings row's title: Linear's Work on issue → Custom script opening an issue here.
integrations-linear-script-title = Работа над задачей из Linear
# The row's words while Linear's coding tools file is read.
integrations-linear-script-checking = Чтение файла инструментов кодинга Linear…
# The row's words when Linear's file has no Work on issue command.
integrations-linear-script-missing = Настройте Work on issue → Custom script в Linear, чтобы открывать задачу здесь, в новом пространстве с задачей в черновике.
# The row's words when Linear's file runs this install.
integrations-linear-script-ensemblr = Скрипт установлен.
# The row's words when Linear's file runs an Ensemblr at another path.
integrations-linear-script-other-ensemblr = Custom script в Linear запускает Ensemblr по пути { $path }. Обновите его, чтобы он запускал этот.
# The row's words when Linear's file runs another program's command.
integrations-linear-script-other = Custom script в Linear запускает { $path }. Замените его, чтобы задачи открывались здесь.
# The row's words when Linear's file can't be read as JSON.
integrations-linear-script-unreadable = Файл инструментов кодинга Linear по пути { $path } не читается как JSON, поэтому Ensemblr его не трогает. Исправьте или удалите его и снова откройте настройки.
# The note that Custom script is also a switch in Linear's settings.
integrations-linear-script-turn-on = Включите Custom script в настройках Linear.
# The link to Linear's coding tools settings.
integrations-linear-script-open-linear = Открыть настройки Linear
# The row's button when Linear's file has no entry.
integrations-linear-script-set-up = Настроить
# The row's button when the entry runs an Ensemblr at another path.
integrations-linear-script-update = Обновить
# The row's button when the entry runs another command, and the confirmation's button.
integrations-linear-script-replace = Заменить
# The row's button while the file is written.
integrations-linear-script-working = Запись…
# The question before another command is replaced.
integrations-linear-script-replace-title = Заменить custom script в Linear?
# What replacing copies first and what it keeps.
integrations-linear-script-replace-body = Custom script в Linear запускает { $path }. Ensemblr сначала копирует файл Linear в coding-tools.json.bak, а затем меняет только команду Work on issue, остальное в файле остаётся.
# A toast: no connected organization has the issue Linear passed.
integrations-linear-script-refused-not-found = Ни в одной подключённой организации Linear нет { $identifier }.
# A toast: the issue is in more than one connected organization.
integrations-linear-script-refused-ambiguous = { $identifier } есть в нескольких подключённых организациях Linear. В разделе «Задачи» выберите организацию задачи, затем нажмите «{ integrations-linear-new-workspace }».
# A toast: no Project fits the issue.
integrations-linear-script-refused-no-project = Для { $identifier } не нашлось проекта. Выберите в Linear папку проекта, который принимает задачу, или добавьте её команду или проект в Настройки › { settings-rows-repository } › { settings-pane-issues }.
# A toast: several Projects fit the issue, named.
integrations-linear-script-refused-several-projects = { $identifier } подходит нескольким проектам: { $projects }. Выберите в Linear папку одного из них.
# A toast: several Projects fit the issue.
integrations-linear-script-refused-several-projects-unnamed = { $identifier } подходит нескольким проектам. Выберите в Linear папку одного из них.
# A toast: Linear's coding tools file can't be read and was left alone.
integrations-linear-script-refused-unreadable = Ensemblr не может прочитать файл инструментов кодинга Linear по пути { $path } и оставил его как есть.
# A toast: another program's command is in Linear's file and was left alone.
integrations-linear-script-refused-other-command = Custom script в Linear запускает { $path }, поэтому Ensemblr оставил его как есть. Замените его в настройках › Интеграции › Linear.

integrations-linear-open-integrations = Открыть интеграции
integrations-linear-new-workspace = Новое рабочее пространство
# The Issues view's button when a live Workspace already holds the issue.
integrations-linear-open-workspace = Открыть рабочее пространство
integrations-linear-apply-immediately = Изменения применяются сразу
integrations-linear-open-in-view = Открыть в разделе «Задачи»
integrations-linear-open-in-browser = Открыть в браузере
integrations-linear-another-organization = Другая организация
integrations-linear-waiting-for-organization = Выберите { $organization } в браузере, чтобы восстановить подключение.
integrations-issues-view-refused-project = Выберите рабочее пространство проекта, который принимает { $identifier }, и повторите попытку здесь. Какие задачи принимает проект, выбирается в Настройки › { settings-rows-repository } › { settings-pane-issues }.
integrations-issues-view-refused-several-projects = { $identifier } подходит нескольким проектам: { $projects }. Выберите рабочее пространство одного из них и повторите попытку здесь.

integrations-linear-waiting = Ожидает Fleet

integrations-linear-waiting-line = Linear отклонил этот вход, а система вашего Fleet, у которой может быть более новый, не ответила.

integrations-linear-connect-again = Подключить снова

integrations-linear-why-waiting = ожидает Fleet

integrations-linear-disconnect-body-fleet = Её токен и кэшированные задачи будут удалены со всех систем вашего Fleet.
integrations-linear-state-closed = Закрыто
integrations-issues-all-repositories = Все репозитории
integrations-issues-all-containers = Все команды и репозитории
integrations-issues-capped-one = { $repository }: показаны 100 недавно обновлённых открытых задач. Остальные найдёт поиск.
integrations-issues-capped-many = { $count ->
    [one] { $count } репозиторий показывает только 100 недавно обновлённых открытых задач. Остальные найдёт поиск.
    [few] { $count } репозитория показывают только по 100 недавно обновлённых открытых задач. Остальные найдёт поиск.
    [many] { $count } репозиториев показывают только по 100 недавно обновлённых открытых задач. Остальные найдёт поиск.
   *[other] { $count } репозитория показывают только по 100 недавно обновлённых открытых задач. Остальные найдёт поиск.
}
integrations-issues-read-only = Вы не можете изменить эту задачу.
integrations-issues-picture = Изображение
integrations-issues-repositories = { $count ->
    [one] { $count } репозиторий
    [few] { $count } репозитория
    [many] { $count } репозиториев
   *[other] { $count } репозитория
}
integrations-issues-saving = Сохранение…
integrations-issues-stale = Соединение прервалось, поэтому задачу нельзя изменить, пока она не прочитана заново. Введённый текст сохранён.
integrations-issues-replaced = По этому адресу теперь другая задача, поэтому эту нельзя ни открыть, ни изменить здесь.
integrations-issues-switched = С тех пор как вы открыли эту задачу, учётная запись сменилась. Вернитесь к прежней, чтобы изменить задачу, или откройте её заново.
integrations-issues-switched-editing = С тех пор как вы открыли эту задачу, учётная запись сменилась. Вернитесь к прежней, чтобы сохранить черновик, или нажмите «Отмена», чтобы начать заново.
integrations-issues-search-capped-one = { $repository }: совпадений больше, чем показано. Добавьте слова, чтобы сузить поиск.
integrations-issues-search-capped-many = { $count ->
    [one] В { $count } репозитории совпадений больше, чем показано. Добавьте слова, чтобы сузить поиск.
    [few] В { $count } репозиториях совпадений больше, чем показано. Добавьте слова, чтобы сузить поиск.
    [many] В { $count } репозиториях совпадений больше, чем показано. Добавьте слова, чтобы сузить поиск.
   *[other] В { $count } репозиториях совпадений больше, чем показано. Добавьте слова, чтобы сузить поиск.
}
integrations-issues-conflict-title = Кто-то другой изменил название. Ваш черновик сохранён; повторное сохранение заменит чужую правку.
integrations-issues-conflict-description = Кто-то другой изменил описание. Ваш черновик сохранён; повторное сохранение заменит чужую правку.
integrations-issues-conflict-both = Кто-то другой изменил название и описание. Ваш черновик сохранён; повторное сохранение заменит чужие правки.
integrations-issues-current-title = { $forge ->
    [gitlab] Название на GitLab сейчас
   *[other] Название на GitHub сейчас
}
integrations-issues-current-description = { $forge ->
    [gitlab] Описание на GitLab сейчас
   *[other] Описание на GitHub сейчас
}
integrations-issues-dropped = { $field ->
    [title] Новое название не принято.
    [description] Новое описание не принято.
    [state] Изменение статуса не принято.
   *[assignee] Изменение исполнителей не принято.
}
integrations-issues-failure-unknown-repository = Эта задача не относится к репозиторию ни одного здешнего проекта.
integrations-issues-failure-not-found = Этой задачи больше нет.
integrations-issues-failure-not-an-issue = Это не задача.
integrations-issues-failure-denied = Вам не разрешено изменять эту задачу.
integrations-issues-failure-sign-in-changed = С тех пор как вы открыли эту задачу, учётная запись сменилась.
integrations-issues-failure-unread-missing = { $forge ->
    [gitlab] glab не установлен.
   *[other] gh не установлен.
}
integrations-issues-failure-unread-signed-out = { $forge ->
    [gitlab] В glab не выполнен вход.
   *[other] В gh не выполнен вход.
}
integrations-issues-failure-unread-limited = { $forge ->
    [gitlab] GitLab ограничивает запросы. Повторите позже.
   *[other] GitHub ограничивает запросы. Повторите позже.
}
integrations-issues-failure-unread-failed = { $forge ->
    [gitlab] Ошибка glab. Причина указана в его журнале.
   *[other] Ошибка gh. Причина указана в его журнале.
}
