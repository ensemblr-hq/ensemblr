## Builder C's words (ADR 0115): the Backlog's and the Workspaces from issues' codes, the Board's issue cards and toolbar, and the new Workspace dialog's Issues tab.

# What `failure` says. Case: no-linked-issue.
integrations-trackers-failure-no-linked-issue = Это рабочее пространство создано не из задачи.
# What `failure` says. Case: issue-not-taken.
integrations-trackers-failure-issue-not-taken = Эта задача не относится к этому репозиторию. Выберите другой репозиторий или добавьте команду или проект задачи в Настройки › { settings-rows-repository } › { settings-pane-issues }.
integrations-trackers-failure-issue-links-unreadable = Не удаётся прочитать, что выбрано для этого репозитория в Настройки › { settings-rows-repository } › { settings-pane-issues }. Он не принимает задачи, и изменить выбор в этой системе нельзя.
# A change under Repository → Issues was refused, because it would have copied a list the settings file has a mistake in. $key is where, such as linear.projects.
integrations-trackers-failure-issue-links-file-unread = Ничего не изменено: не удаётся прочитать { $key } в .ensemblr/settings.toml. Исправьте это в файле и повторите попытку.
# The same for a settings file that doesn't parse at all.
integrations-trackers-failure-issue-links-file-unparseable = Ничего не изменено: не удаётся прочитать .ensemblr/settings.toml. Исправьте файл и повторите попытку.
# What `notice` says.
integrations-trackers-notice-team-key-ambiguous = Ключ команды { $key } используется в { $organizations }. Выберите нужную команду в Настройки › { settings-rows-repository } › { settings-pane-issues }.
# The toast after a dismissal.
integrations-trackers-dismissed = Задача скрыта из бэклога в этой системе.
# The source facet's choices. Case: all.
integrations-trackers-source-all = Все задачи
# The source facet's choices. Case: linear.
# Same as English.
integrations-trackers-source-linear = Linear
# The source facet's choices. Case: github.
# Same as English.
integrations-trackers-source-github = GitHub
# The source facet's choices. Case: gitlab.
# Same as English.
integrations-trackers-source-gitlab = GitLab
# The sort's choices. Case: priority.
integrations-trackers-sort-priority = Приоритет
# The sort's choices. Case: updated.
integrations-trackers-sort-updated = Последнее обновление
# The Assignee filter with nobody chosen.
integrations-trackers-anyone = Любой
# The Assignee filter's signed-in user.
integrations-trackers-me = Я
# The Assignee filter's nobody.
integrations-trackers-unassigned = Без исполнителя
# The Assignee menu's heading over the people.
integrations-trackers-assignee = Исполнитель
# The issue view menu's heading over its sources.
integrations-trackers-source = Источник
# The issue view menu's heading over its sorts.
integrations-trackers-sort-by = Сортировка
# Refresh, the toolbar's.
integrations-trackers-refresh = Обновить задачи

# The toolbar's Refresh tooltip with when the issues were last refreshed. $stamp says it.
integrations-trackers-refresh-stamped = Обновить задачи · { $stamp }
# The stamp before the sources answered once.
integrations-trackers-never-updated = Ещё не обновлялось
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-stale = Загружено { $ago }
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-fresh = Обновлено { $ago }
# One banner: the sources folded, and why they couldn't be read.
integrations-trackers-banner-sources = { $count ->
    [one] { $count } источник
    [few] { $count } источника
    [many] { $count } источников
   *[other] { $count } источника
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-missing. $forge is github or gitlab; gh and glab are the forges' command-line tools and stay as written.
integrations-trackers-banner-forge-missing = { $forge ->
    [gitlab] { $what }: не удалось прочитать, glab не установлен. Показаны последние полученные задачи.
   *[other] { $what }: не удалось прочитать, gh не установлен. Показаны последние полученные задачи.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-not-authenticated. $forge is github or gitlab.
integrations-trackers-banner-forge-not-authenticated = { $forge ->
    [gitlab] { $what }: не удалось прочитать, в glab не выполнен вход. Показаны последние полученные задачи.
   *[other] { $what }: не удалось прочитать, в gh не выполнен вход. Показаны последние полученные задачи.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-rate-limited. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-banner-forge-rate-limited = { $forge ->
    [gitlab] { $what }: не удалось прочитать, GitLab ограничивает запросы. Повторите позже. Показаны последние полученные задачи.
   *[other] { $what }: не удалось прочитать, GitHub ограничивает запросы. Повторите позже. Показаны последние полученные задачи.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-failed. $forge is github or gitlab.
integrations-trackers-banner-forge-failed = { $forge ->
    [gitlab] { $what }: не удалось прочитать, glab завершился с ошибкой. Причина в его логе. Показаны последние полученные задачи.
   *[other] { $what }: не удалось прочитать, gh завершился с ошибкой. Причина в его логе. Показаны последние полученные задачи.
}
# One banner: the sources folded, and why they couldn't be read. Case: linear.
integrations-trackers-banner-linear = Не удалось прочитать { $what }: Linear не ответил. Показаны последние загруженные задачи.
# A priority's name, Linear's scale.
integrations-trackers-priority-urgent = Срочный
# A priority's name, Linear's scale.
integrations-trackers-priority-high = Высокий
# A priority's name, Linear's scale.
integrations-trackers-priority-medium = Средний
# A priority's name, Linear's scale.
integrations-trackers-priority-low = Низкий
# A priority's name, Linear's scale.
integrations-trackers-priority-no-priority = Без приоритета
# The empty Backlog when no tracker is connected.
integrations-trackers-no-trackers = Пока нет обращений. Подключите аккаунт Linear или Kaneo в настройках либо добавьте репозиторий GitHub или GitLab.
# Where a card's issue comes from: its tracker, then its Linear project, else its team's key, or its GitHub repository's name, short enough to stay whole on a narrow card.
integrations-trackers-origin = { $tracker } · { $place }
# The card menu's.
integrations-trackers-open-in-linear = Открыть в Linear
# The card menu's. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-open-in-forge = { $forge ->
    [gitlab] Открыть в GitLab
   *[other] Открыть в GitHub
}
# The card menu's.
integrations-trackers-create-workspace = Создать рабочее пространство из задачи…
# The card menu's.
integrations-trackers-dismiss = Скрыть из бэклога
# How to start work on a Board issue.
integrations-trackers-issue-card-tip = Дважды щёлкните или перетащите карточку в «{ board-column-in-progress }», чтобы создать рабочее пространство.
# A card waiting for its Workspace.
integrations-trackers-creating = Создаётся рабочее пространство…
# The repository choice's title.
integrations-trackers-choose-repository = Для какого репозитория?
# The Issues dialog's title.
integrations-trackers-picker-title = Новое рабочее пространство из задачи
# Its repository picker's label.
# Its button.
integrations-trackers-picker-create = Создать рабочее пространство
# Its cancel button.
integrations-trackers-picker-cancel = Отмена
# Its list with nothing in it.
integrations-trackers-picker-empty = В этом репозитории нет задач, ожидающих начала работы.
# Its list when the search matches nothing.
integrations-trackers-picker-no-match = В этом репозитории нет подходящих задач, ожидающих начала работы.
# Its list with no Project yet.
integrations-trackers-picker-no-project = Сначала откройте проект.
# Why no Workspace was made on another Machine. $machine is its name.
integrations-trackers-issue-not-signed-in = На «{ $machine }» не выполнен вход в учётную запись этой задачи, поэтому Workspace там не создан. Войдите там и повторите попытку.
# How many issues the picker lists.
integrations-trackers-picker-count = { $count ->
        [one] { $count } задача
        [few] { $count } задачи
        [many] { $count } задач
       *[other] { $count } задачи
    }

# The chip of a linked issue from a tracker the app has no name for; keep it short.
integrations-trackers-linked-issue-label = Задача
# Same as English.
integrations-trackers-source-kaneo = Kaneo
integrations-trackers-open-in-kaneo = Открыть в Kaneo
integrations-trackers-kaneo-column = Колонка
integrations-trackers-kaneo-labels = Метки

integrations-trackers-kaneo-due = Срок
integrations-trackers-kaneo-no-due = Без срока
