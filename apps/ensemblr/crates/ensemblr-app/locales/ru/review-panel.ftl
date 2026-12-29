## The right panel's words: its tabs, All files, Changes and Go to File.

# The source menu's first two items.
review-panel-all-changes = Все изменения

# The uncommitted changes, as the source menu names them.
review-panel-uncommitted = Изменения без коммита

# The source menu's group of commits.
review-panel-commits = Коммиты

# The uncommitted changes, on the strip's chip that leaves them.
review-panel-uncommitted-short = Без коммита

# The source menu's button.
review-panel-choose-source = Выбрать, какие изменения показывать

# The chip that goes back to All changes.
review-panel-show-all = Показать все изменения

# The grouping toggle, while the list is flat.
review-panel-group-by-folder = Группировать по папкам

# The grouping toggle, while the list is by folder.
review-panel-show-as-list = Показать списком

# The Agents tab's toggle, while closed agents are hidden.
review-panel-show-closed-agents = Показать закрытых агентов

# The Agents tab's toggle, while closed agents show.
review-panel-hide-closed-agents = Скрыть закрытых агентов

# The same toggle beside the count of closed agents: hides them.
review-panel-hide = Скрыть

# The same toggle beside the count of closed agents: shows them.
review-panel-show = Показать

# How many of the Workspace's agents are closed.
review-panel-closed-agents = { $count ->
    [0] Нет закрытых агентов
    [one] { $count } закрытый агент
    [few] { $count } закрытых агента
    [many] { $count } закрытых агентов
   *[other] { $count } закрытого агента
}

# What the banner offers.
review-panel-operation-next = Разрешите конфликты, чтобы продолжить, или попросите об этом агента.

# The list is on its way.
review-panel-loading = Чтение изменений…

# A large folder: it doesn't open by itself.
review-panel-large = Большая папка. Откройте, чтобы показать список.

# The worktree's first page is on its way.
review-panel-listing = Составляется список…

# An open folder that holds nothing.
review-panel-empty-folder = Эта папка пуста.

# An empty worktree.
review-panel-empty-worktree = Этот worktree пуст.

# Go to File's field.
review-panel-search-placeholder = Перейти к файлу

# All files' tool, which opens Go to File.
review-panel-go-to-file = Перейти к файлу

# Nothing matched.
review-panel-no-match = Подходящих файлов нет.

# The index is still being built.
review-panel-indexing = Worktree ещё индексируется; скоро может найтись больше.

# The panel with nothing to show: no Workspace.
review-panel-no-workspace = Выберите рабочее пространство, чтобы просмотреть его изменения.

# A row's Viewed toggle on a file already viewed: what clicking it does.
review-panel-mark-not-viewed = Отметить как непросмотренный

# A row's Viewed toggle on a file not yet viewed: what clicking it does.
review-panel-mark-viewed = Отметить как просмотренный

# The heading over the conflicted files.
review-panel-group-conflicts = Конфликты

# The heading over the changed files.
review-panel-group-changes = Изменения

# A file's status as one letter, which carries it without colour: added. Keep it to one character.
review-panel-letter-added = Д

# A file's status as one letter: untracked. Keep it to one character.
review-panel-letter-untracked = Н

# A file's status as one letter: modified. Keep it to one character.
review-panel-letter-modified = И

# A file's status as one letter: deleted. Keep it to one character.
review-panel-letter-deleted = У

# A file's status as one letter: renamed. Keep it to one character.
review-panel-letter-renamed = П

# A file's status as one letter: conflicted. Keep it to one character.
# Same as English.
review-panel-letter-conflicted = !

# A file's status in words, the letter's tooltip and accessible name: added.
review-panel-status-added = Добавлен

# A file's status in words: not tracked by git yet.
review-panel-status-untracked = Не отслеживается

# A file's status in words: modified.
review-panel-status-modified = Изменён

# A file's status in words: deleted.
review-panel-status-deleted = Удалён

# A file's status in words: renamed.
review-panel-status-renamed = Переименован

# A file's status in words: in conflict.
review-panel-status-conflicted = Конфликт

# A Changes row's accessible name. $name is the file, $status its status in words.
# Same as English.
review-panel-file-label = { $name }, { $status }

# The banner shown when a merge stopped on conflicts.
review-panel-operation-merge = Merge остановился из-за конфликтов.

# The banner shown when a rebase stopped on conflicts.
review-panel-operation-rebase = Rebase остановился из-за конфликтов.

# The banner shown when a cherry-pick stopped on conflicts.
review-panel-operation-cherry-pick = Cherry-pick остановился из-за конфликтов.

# The banner shown when a revert stopped on conflicts.
review-panel-operation-revert = Revert остановился из-за конфликтов.

# Why the Changes list isn't the whole of what was asked: there is no base branch.
review-panel-degraded-no-base = Базовая ветка неизвестна, поэтому показаны изменения без коммита.

# Why the Changes list isn't the whole of what was asked: the repository couldn't be read.
review-panel-degraded-unreadable = Ensemblr не смог прочитать репозиторий; это последний полученный список.

# The title of the empty state when the source shown has no changes.
review-panel-no-changes-title = Изменений пока нет

# The line under that title.
review-panel-no-changes-line = Правки появятся здесь по мере внесения.

# The title of the empty state when there are no uncommitted changes.
review-panel-nothing-uncommitted-title = Всё закоммичено

# The line under that title.
review-panel-nothing-uncommitted-line = Все изменения уже в коммитах.

# A folder's unlisted rest. $count is how many entries are not shown.
review-panel-more = Ещё { $count }

# What Go to File's keys do. $open and $attach are key chords such as ↵ and ⌘↵.
review-panel-search-hint = { $open } — открыть · { $attach } — прикрепить к чату
