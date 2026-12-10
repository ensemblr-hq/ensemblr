## Builder C's words (ADR 0115): the Backlog's and the Workspaces from issues' codes, the Board's issue cards and toolbar, and the new Workspace dialog's Issues tab.

# What `failure` says. Case: no-linked-issue.
integrations-trackers-failure-no-linked-issue = Это рабочее пространство создано не из задачи.
# What `failure` says. Case: issue-not-taken.
integrations-trackers-failure-issue-not-taken = В [linear] teams этого репозитория нет команды этой задачи. Выберите другой репозиторий или добавьте команду в .ensemblr/settings.toml.
# What `notice` says.
integrations-trackers-notice-team-key-ambiguous = Ключ команды { $key } используется в { $organizations }. Укажите команду по id в [linear] teams.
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
# One banner: the sources folded, and why they couldn't be read. Case: gh-missing.
integrations-trackers-banner-gh-missing = Не удалось прочитать { $what }: gh не установлен. Показаны последние загруженные задачи.
# One banner: the sources folded, and why they couldn't be read. Case: gh-not-authenticated.
integrations-trackers-banner-gh-not-authenticated = Не удалось прочитать { $what }: вход в gh не выполнен. Показаны последние загруженные задачи.
# One banner: the sources folded, and why they couldn't be read. Case: gh-rate-limited.
integrations-trackers-banner-gh-rate-limited = Не удалось прочитать { $what }: GitHub ограничивает запросы. Повторите позже. Показаны последние загруженные задачи.
# One banner: the sources folded, and why they couldn't be read. Case: gh-failed.
integrations-trackers-banner-gh-failed = Не удалось прочитать { $what }: gh завершился с ошибкой. Причина в его логе. Показаны последние загруженные задачи.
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
integrations-trackers-no-trackers = Задач пока нет. Подключите Linear в настройках или добавьте репозиторий GitHub.
# Where a card's issue comes from: its tracker, then its Linear project, else its team's key, or its GitHub repository's name, short enough to stay whole on a narrow card.
integrations-trackers-origin = { $tracker } · { $place }
# The card menu's.
integrations-trackers-open-in-linear = Открыть в Linear
# The card menu's.
integrations-trackers-open-in-github = Открыть в GitHub
# The card menu's.
integrations-trackers-create-workspace = Создать рабочее пространство из задачи…
# The card menu's.
integrations-trackers-dismiss = Скрыть из бэклога
# How to start work on a Board issue.
integrations-trackers-issue-card-tip = Перетащите карточку в «{ board-column-in-progress }» или выберите «{ integrations-trackers-create-workspace }» в её меню.
# A card waiting for its Workspace.
integrations-trackers-creating = Создаётся рабочее пространство…
# The repository choice's title.
integrations-trackers-choose-repository = Для какого репозитория?
# The Issues dialog's title.
integrations-trackers-picker-title = Новое рабочее пространство из задачи
# Its search field's placeholder.
integrations-trackers-picker-search = Поиск задач
# Its repository picker's label.
integrations-trackers-picker-repository = Репозиторий
# Its button.
integrations-trackers-picker-create = Создать рабочее пространство
# Its cancel button.
integrations-trackers-picker-cancel = Отмена
# Its list with nothing in it.
integrations-trackers-picker-empty = В этом репозитории нет задач, ожидающих начала работы. Начатые задачи можно открыть в представлении Linear.
# Its list when the search matches nothing.
integrations-trackers-picker-no-match = В этом репозитории нет подходящих задач, ожидающих начала работы. Начатые задачи можно открыть в представлении Linear.
# Its list with no Project yet.
integrations-trackers-picker-no-project = Сначала откройте проект.
# How many issues the picker lists.
integrations-trackers-picker-count = { $count ->
        [one] { $count } задача
        [few] { $count } задачи
        [many] { $count } задач
       *[other] { $count } задачи
    }

# The chip of a linked issue from a tracker the app has no name for; keep it short.
integrations-trackers-linked-issue-label = Задача

# The toolbar's Refresh tooltip with when the issues were last refreshed. $stamp says it.
integrations-trackers-refresh-stamped = Обновить задачи · { $stamp }
