## The merge and discard dialogs, and what a merge did.

# The summary's labels.
review-dialogs-checks = Проверки

# Unresolved comments.
review-dialogs-comments = Комментарии

# Open todos.
review-dialogs-todos = Список дел

# What follows.
review-dialogs-after = После merge

# The branches.
review-dialogs-branch = Ветка

# Deleting a comment.
review-dialogs-delete-comment-title = Удалить этот комментарий?

# What goes with it.
review-dialogs-delete-comment-body = Ответы на него тоже будут удалены. Это нельзя отменить.

# How.
review-dialogs-method = Способ

# The merge dialog's Method row on GitLab: the project's merge method, which no per-merge choice changes. $method is merge-commit, semi-linear (a merge commit, only after a rebase) or fast-forward.
review-dialogs-gitlab-method = { $method ->
    [merge-commit] Merge-коммит
    [semi-linear] Merge-коммит, сначала rebase
   *[fast-forward] Fast-forward
}

# The merge dialog's squash toggle (GitLab): squash the commits into one.
review-dialogs-squash = Объединить коммиты (squash)

# Beside the squash toggle when the project's settings make it always squash.
review-dialogs-squash-always = В этом репозитории всегда выполняется squash.

# Beside the squash toggle when the project's settings never allow a squash.
review-dialogs-squash-never = В этом репозитории squash не выполняется.

# The card's step.
review-dialogs-card-done = Карточка перейдёт в «Готово».

# The override, with its warning.
review-dialogs-override = Всё равно выполнить merge; GitHub может отказать

# Merge.
# Same as English.
review-dialogs-merge = Merge

# While it merges.
review-dialogs-merging = Выполняется merge…

# The discard confirm while the discard runs.
review-dialogs-discarding = Отмена изменений…

# The summary is on its way.
review-dialogs-preparing = Спрашиваем { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] платформу
}, что сделает merge…

# The discard dialog's title once it couldn't ask: the daemon is gone.
review-dialogs-discard-failed = Не удалось отменить изменения

# The discard dialog's button while it asks for the counts; keep it short.
review-dialogs-discard = Отменить изменения

# The merge dialog's title once its summary couldn't be made.
review-dialogs-merge-failed = Не удалось подготовить merge

# The same, leading the reason under Merge… in Checks.
review-dialogs-merge-failed-line = Не удалось подготовить merge.

# The files changed between the preview and the confirm.
review-dialogs-stale = Файлы изменились с момента открытия. Вот что отмена сделает сейчас.

# The merge dialog's title. $number is the pull request's number.
# Same as English.
review-dialogs-merge-title = { $forge ->
    [gitlab] Merge MR !{ $number }
   *[other] Merge pull request #{ $number }
}

# A merge method in the dialog: squash the commits into one.
# Same as English.
review-dialogs-method-squash = Squash

# A merge method in the dialog: a merge commit.
review-dialogs-method-merge = Merge-коммит

# A merge method in the dialog: rebase.
# Same as English.
review-dialogs-method-rebase = Rebase

# The merge summary's Comments row when no comment is unresolved.
review-dialogs-comments-none = Нерешённых нет

# The merge summary's Comments row. $count is the number of unresolved comments.
review-dialogs-comments-count = Нерешённых: { $count }

# The merge summary's Todos row when every todo is done.
review-dialogs-todos-none = Всё выполнено

# The merge summary's Todos row. $count is the number of open todos.
review-dialogs-todos-count = Осталось выполнить: { $count }

# Why a pull request can't merge: it is a draft.
review-dialogs-blocker-draft = Это черновик. Сначала отметьте его готовым.

# Why a pull request can't merge: checks fail. $names is a comma-separated list of check names.
review-dialogs-blocker-checks-failing = Не проходят: { $names }.

# Why a pull request can't merge: checks are still running. $count is how many.
review-dialogs-blocker-checks-pending = { $count ->
    [one] { $count } проверка ещё выполняется.
    [few] { $count } проверки ещё выполняются.
    [many] { $count } проверок ещё выполняются.
   *[other] { $count } проверки ещё выполняются.
}

# Why a pull request can't merge: it conflicts with its base.
review-dialogs-blocker-conflicts = Он конфликтует с { $forge ->
    [gitlab] целевой веткой; GitLab не выполнит merge.
    [github] базой; GitHub не выполнит merge.
   *[other] базой; платформа не выполнит merge.
}

# Why a pull request can't merge: it isn't open.
review-dialogs-blocker-not-open = Он не открыт.

# A line in the merge summary: the issue the pull request closes. $url is the issue's address.
review-dialogs-closes = Закрывает { $url }.

# A line in the merge summary: further issues the merge also closes. $names is a comma-separated list of issue keys.
review-dialogs-closing-closes = Также закрывает { $names }.

# A sentence in the post-merge toast: the further issues that were closed. $names is a comma-separated list of issue keys.
review-dialogs-closing-closed = Также закрыты: { $names }.

# The merge summary and toast: further issues that were completed or canceled already. $names is a comma-separated list.
review-dialogs-closing-already-done = Уже выполнены: { $names }.

# The merge summary and toast: further issues left open because the repository's Issue links don't take them. $names is a comma-separated list.
review-dialogs-closing-out-of-scope = Не входят в выбранное в разделе «{ settings-pane-issues }» для этого репозитория и остаются открытыми: { $names }.

# The merge summary and toast: further issues past the limit. $limit is the limit, $names a comma-separated list.
review-dialogs-closing-over-limit = Сверх лимита задач ({ $limit }), поэтому остаются открытыми: { $names }.

# The merge summary and toast: keys more than one connected account knows. $names is a comma-separated list.
review-dialogs-closing-ambiguous = Есть в нескольких подключённых аккаунтах и остаются открытыми: { $names }.

# The merge summary and toast: keys or pages no connected account knows. $names is a comma-separated list.
review-dialogs-closing-not-found = Не найдены в подключённых аккаунтах: { $names }.

# The merge summary: further issues that couldn't be checked before the merge. $names is a comma-separated list, $reason says why.
review-dialogs-closing-unread = Не удалось проверить, поэтому остаются открытыми: { $names }. { $reason ->
    [not-connected] Им не соответствует ровно один подключённый аккаунт.
    [sign-in] Войдите в учётную запись трекера снова.
    [refused] Трекер отказал в доступе.
    [rate-limited] Трекер ограничивает запросы.
    [unreachable] Не удалось связаться с трекером.
    [rejected] Трекер не принял изменение.
    [no-done-state] Нет состояния «готово», в которое их перевести.
    [timed-out] Время вышло.
   *[other] Причина в логе Ensemblr.
}

# A sentence in the post-merge toast: further issues that couldn't be closed. $names is a comma-separated list, $reason says why.
review-dialogs-closing-failed = Не удалось закрыть: { $names }. { $reason ->
    [not-connected] Им не соответствует ровно один подключённый аккаунт.
    [sign-in] Войдите в учётную запись трекера снова.
    [refused] Трекер отказал в доступе.
    [rate-limited] Трекер ограничивает запросы.
    [unreachable] Не удалось связаться с трекером.
    [rejected] Трекер не принял изменение.
    [no-done-state] Нет состояния «готово», в которое их перевести.
    [timed-out] Время вышло.
   *[other] Причина в логе Ensemblr.
}

# The merge summary and toast: how many further issues past the named ones stay open. $count is the number.
review-dialogs-closing-unnamed = { $count ->
    [one] Ещё { $count } задача остаётся открытой.
    [few] Ещё { $count } задачи остаются открытыми.
    [many] Ещё { $count } задач остаются открытыми.
   *[other] Ещё { $count } задачи остаются открытыми.
}

# The merge summary on the local base branch: it will be fast-forwarded. $base is the branch name.
review-dialogs-base-fast-forward = Локальная { $base } будет перемотана вперёд (fast-forward).

# The merge summary on the local base branch: already up to date. $base is the branch name.
review-dialogs-base-up-to-date = Локальная { $base } уже актуальна.

# The merge summary on the local base branch: it has its own commits. $base is the branch name.
review-dialogs-base-diverged = В локальной { $base } есть собственные коммиты; её не трогают.

# The merge summary on the local base branch: checked out in another worktree. $base is the branch name.
review-dialogs-base-checked-out-elsewhere = Локальная { $base } открыта в другом worktree; её не трогают.

# The merge summary on the local base branch: the setting is off. $base is the branch name.
review-dialogs-base-disabled = Локальная { $base } остаётся как есть (настройки).

# The merge summary on the local base branch: it has no upstream. $base is the branch name.
review-dialogs-base-no-upstream = У локальной { $base } нет upstream, за которым можно следовать.

# The merge summary on the local base branch: not known until the merge. $base is the branch name.
review-dialogs-base-unknown = Сможет ли локальная { $base } догнать, станет ясно после merge.

# The merge dialog's line, and a toast sentence: the Workspace is archived.
review-dialogs-archive-yes = Рабочее пространство будет заархивировано.

# The merge dialog's line: the Workspace stays open.
review-dialogs-archive-no = Рабочее пространство останется открытым.

# A toast: the pull request joined the merge queue. $number is its number.
review-dialogs-merged-queued = { $forge ->
    [gitlab] Запрос на слияние !{ $number } встал в merge train. Остальное произойдёт после merge.
   *[other] Pull request #{ $number } встал в очередь merge. Остальное произойдёт после merge.
}

# The first sentence of the toast after a merge. $number is the pull request's number. Later sentences are appended after a space.
review-dialogs-merged = { $forge ->
    [gitlab] Выполнен merge !{ $number }.
   *[other] Выполнен merge #{ $number }.
}

# A sentence in the post-merge toast: the linked issue was closed.
review-dialogs-issue-closed = Его задача закрыта.

# A sentence in the post-merge toast: the linked issue was already done.
review-dialogs-issue-already-done = Его задача уже была выполнена.

# A sentence in the post-merge toast: the issue stayed open, with no reason on record (an old merge).
review-dialogs-issue-deferred = Его задача осталась открытой.

# A sentence in the post-merge toast: the Linear issue stayed open because its account isn't connected.
review-dialogs-issue-unconnected-linear = Его задача в Linear осталась открытой: для неё не подключён аккаунт Linear.

# A sentence in the post-merge toast: the Kaneo issue stayed open because no account, or more than one, matches it.
review-dialogs-issue-unconnected-kaneo = Его задача в Kaneo осталась открытой: ей не соответствует ровно один подключённый аккаунт Kaneo.

# A sentence in the post-merge toast: the issue couldn't be closed.
review-dialogs-issue-failed = Его задачу не удалось закрыть; причина в логе Ensemblr.

# A sentence in the post-merge toast: the local base was fast-forwarded.
review-dialogs-local-base-fast-forwarded = Локальная база перемотана вперёд.

# A sentence in the post-merge toast: the local base has its own commits.
review-dialogs-local-base-diverged = В локальной базе есть собственные коммиты, поэтому её не трогали.

# A sentence in the post-merge toast: the base's checkout has changes.
review-dialogs-local-base-blocked = Локальную базу не удалось перемотать: в её рабочей копии есть изменения.

# A sentence in the post-merge toast: the base is checked out elsewhere.
review-dialogs-local-base-elsewhere = Локальная база открыта в другом месте, поэтому её не трогали.

# A sentence in the post-merge toast: the base couldn't be updated.
review-dialogs-local-base-unavailable = Локальную базу не удалось обновить; причина в логе Ensemblr.

# A sentence in the post-merge toast: the base has no upstream.
review-dialogs-local-base-no-upstream = У локальной базы нет upstream, за которым можно следовать.

# The discard dialog's title for every uncommitted change.
review-dialogs-discard-title-all = Отменить все изменения без коммита?

# The discard dialog's title for one file. $file is its path.
review-dialogs-discard-title-file = Отменить изменения в { $file }?

# The discard dialog's body when there is nothing to discard.
review-dialogs-discard-body-nothing = Отменять нечего.

# The discard dialog's body: tracked files go back to the last commit. $count is how many.
review-dialogs-discard-body-tracked = { $count ->
    [one] Вернёт { $count } файл
    [few] Вернёт { $count } файла
    [many] Вернёт { $count } файлов
   *[other] Вернёт { $count } файла
} к последнему коммиту. Это нельзя отменить.

# The discard dialog's body: untracked files are deleted. $count is how many.
review-dialogs-discard-body-untracked = { $count ->
    [one] Удалит { $count } файл
    [few] Удалит { $count } файла
    [many] Удалит { $count } файлов
   *[other] Удалит { $count } файла
}, которые git не отслеживает. Это нельзя отменить.

# The discard dialog's body: tracked files revert, untracked ones are deleted. $tracked and $untracked are the counts.
review-dialogs-discard-body-both = { $tracked ->
    [one] Вернёт { $tracked } файл
    [few] Вернёт { $tracked } файла
    [many] Вернёт { $tracked } файлов
   *[other] Вернёт { $tracked } файла
} к последнему коммиту и удалит { $untracked ->
    [one] { $untracked } файл
    [few] { $untracked } файла
    [many] { $untracked } файлов
   *[other] { $untracked } файла
}, которые git не отслеживает. Это нельзя отменить.

# The agents that work in the Workspace while a discard is asked. $count is how many.
review-dialogs-running = { $count ->
    [one] В этом рабочем пространстве работает агент, и он может снова что-то записать.
    [few] В этом рабочем пространстве работают { $count } агента, и они могут снова что-то записать.
    [many] В этом рабочем пространстве работают { $count } агентов, и они могут снова что-то записать.
   *[other] В этом рабочем пространстве работают { $count } агента, и они могут снова что-то записать.
}

# The discard dialog's confirm button. $count is the number of files.
review-dialogs-discard-button = { $count ->
    [one] Отменить { $count } файл
    [few] Отменить { $count } файла
    [many] Отменить { $count } файлов
   *[other] Отменить { $count } файла
}
