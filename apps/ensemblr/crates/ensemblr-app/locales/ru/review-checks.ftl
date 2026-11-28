## The Checks tab's words: the pull request and its pill, the sections.

# The repository isn't on GitHub: the Checks tab's first line.
review-checks-not-github = Не на GitHub: нет PR для отслеживания

# The tab is on its way.
review-checks-loading = Спрашиваем GitHub…

# The title field.
review-checks-title-placeholder = Название

# The description field.
review-checks-body-placeholder = Описание

# The buttons.
review-checks-create-pr = Создать PR

# The open pull request, with the editor's words.
review-checks-update-pr = Обновить pull request

# Out of draft.
review-checks-mark-ready = Отметить готовым

# The merge dialog.
# Same as English.
review-checks-merge = Merge

# The failing checks, to the agent: the band says they fail beside it.
review-checks-fix = Исправить

# The conflicts, to the agent.
review-checks-resolve = Разрешить конфликты

# Ask GitHub now.
review-checks-refresh = Обновить

review-checks-edit-pr = Изменить название и описание

# The pull request on GitHub, as a tooltip and as a menu row.
review-checks-open-on-github = Открыть на GitHub

# The status band's menu of the actions its button doesn't show.
review-checks-more-actions = Ещё

# The band's button and its menu's row for Update pull request.
review-checks-short-update-pr = Обновить PR

# The spinner in the action's place while the Workspace's agents work.
review-checks-agents-working = Агенты работают: merge ждёт их

# A merged PR's first action (ADR 0156).
review-checks-continue = Продолжить

# Continue, in its tooltip.
review-checks-continue-tip = Продолжить работу здесь, в новой ветке от обновлённой базы

# The comments, to the chat.
review-checks-add-all = Добавить все в чат

# Push.
# Same as English.
review-checks-push = Push

# Commit and push.
review-checks-commit-push = Коммит и push

# The deployment preview.
review-checks-preview = Предпросмотр

# The preview's link.
review-checks-open-preview = Открыть предпросмотр

# The new todo's field.
review-checks-todo-placeholder = Добавить пункт

# A todo's toggle, while it isn't done.
review-checks-todo-done = Отметить выполненным

# A todo's toggle, once it is done.
review-checks-todo-undone = Отметить невыполненным

# A todo's remove button.
review-checks-remove-todo = Удалить

# An outdated comment's pill.
review-checks-outdated = Устарел

# A resolved thread's pill.
review-checks-resolved = Решён

# A pull request's pill: draft.
review-checks-pill-draft = Черновик

# A pull request's pill: open.
review-checks-pill-open = Открыт

# A pull request's pill: checking.
review-checks-pill-checking = Проверки идут

# A pull request's pill: failing.
review-checks-pill-failing = Проверки не проходят

# A pull request's pill: conflicting.
review-checks-pill-conflicting = Конфликты

# A pull request's pill: ready.
review-checks-pill-ready = Готов к merge

# A pull request's pill: merged.
review-checks-pill-merged = Смержен

# A pull request's pill: closed.
review-checks-pill-closed = Закрыт

# The band's words over what is left: uncommitted.
review-checks-band-uncommitted = Изменения без коммита

# The band's words over what is left: unpushed.
review-checks-band-unpushed = Изменения не отправлены

# The band's words over what is left: conflicts.
review-checks-band-conflicts = Конфликты

# A Checks section's heading: checks.
review-checks-section-checks = Проверки

# A Checks section's heading: comments.
review-checks-section-comments = Комментарии

# A Checks section's heading: todos.
review-checks-section-todos = Ваш список дел

# A Checks section's heading: branch.
review-checks-section-branch = Статус git

# A Checks section's heading: conflicts.
review-checks-section-conflicts = Конфликты

# What an empty Checks section says: checks.
review-checks-empty-checks = GitHub не сообщает о проверках в этом pull request.

# What an empty Checks section says: comments.
review-checks-empty-comments = Комментариев пока нет. Нажмите на номер строки в diff, чтобы оставить комментарий.

# What an empty Checks section says: todos.
review-checks-empty-todos = Список пока пуст.

# What an empty Checks section says: conflicts.
review-checks-empty-conflicts = Конфликтов нет.

# A check's state in words: pass.
review-checks-state-pass = Пройдена

# A check's state in words: fail.
review-checks-state-fail = Не пройдена

# A check's state in words: pending.
review-checks-state-pending = Выполняется

# A check's state in words: skipped.
review-checks-state-skipped = Пропущена

# A check's state in words: cancelled.
review-checks-state-cancelled = Отменена

# The Checks tally, one part: how many checks fail. Parts are joined with ' · '.
review-checks-tally-failing = Не проходят: { $count }

# The Checks tally, one part: how many checks are running.
review-checks-tally-running = Выполняются: { $count }

# The Checks tally, one part: how many checks passed.
review-checks-tally-passed = Пройдено: { $count }

# The Checks tally, one part: how many checks were skipped.
review-checks-tally-skipped = Пропущено: { $count }

# A check row's accessible name. $name is the check, $state its state in words.
# Same as English.
review-checks-check-label = { $name }: { $state }

# The pull request's branches line. $number is the pull request number, $head and $base are branch names.
# Same as English.
review-checks-branches = #{ $number } · { $head } → { $base }

# The Checks tab when GitHub couldn't be asked: gh isn't installed. $since says since when, such as '4 min ago'.
review-checks-refresh-failed-unavailable = Не удаётся спросить GitHub: его CLI gh не установлен или не запускается. Первая ошибка { $since }; показанное может быть устаревшим.

# The Checks tab when GitHub couldn't be asked: gh isn't signed in. $since says since when.
review-checks-refresh-failed-not-authenticated = Не удаётся спросить GitHub: в gh не выполнен вход; выполните команду ниже. Первая ошибка { $since }; показанное может быть устаревшим.

# The Checks tab when GitHub couldn't be asked: rate limited. $since says since when.
review-checks-refresh-failed-rate-limited = Не удаётся спросить GitHub: он ограничивает запросы. Первая ошибка { $since }; показанное может быть устаревшим.

# The Checks tab when GitHub couldn't be asked: gh failed. $since says since when.
review-checks-refresh-failed-failed = Не удаётся спросить GitHub: gh завершился с ошибкой, причина в логе Ensemblr. Первая ошибка { $since }; показанное может быть устаревшим.

# The preview chip's tooltip when the link is Vercel's.
review-checks-open-vercel-preview = Открыть предпросмотр Vercel

# The preview chip's tooltip when the link is Netlify's.
review-checks-open-netlify-preview = Открыть предпросмотр Netlify

# A row of the band's overflow menu: create a pull request. Keep it short.
review-checks-menu-create-pr = Создать PR

# A row of the band's overflow menu: create a draft pull request. Keep it short.
review-checks-menu-create-draft-pr = Создать черновик PR…

# A row of the band's overflow menu: create the pull request on GitHub's site. Keep it short.
review-checks-menu-create-pr-on-github = Создать PR на GitHub

# The branch facts: nothing is uncommitted.
review-checks-uncommitted-none = Всё закоммичено

# The branch facts: how many files are uncommitted.
review-checks-uncommitted = { $count ->
    [one] { $count } файл без коммита
    [few] { $count } файла без коммита
    [many] { $count } файлов без коммита
   *[other] { $count } файла без коммита
}

# The merge summary when files conflict. $count is how many.
review-checks-merge-blocked-conflicts = { $count ->
    [one] Блокирует { $count } конфликтующий файл
    [few] Блокируют { $count } конфликтующих файла
    [many] Блокируют { $count } конфликтующих файлов
   *[other] Блокируют { $count } конфликтующих файла
}

# The merge summary when checks fail. $count is how many.
review-checks-merge-blocked-failing = { $count ->
    [one] Блокирует { $count } непройденная проверка
    [few] Блокируют { $count } непройденные проверки
    [many] Блокируют { $count } непройденных проверок
   *[other] Блокируют { $count } непройденные проверки
}

# The merge summary while checks run. $count is how many.
review-checks-merge-waiting = { $count ->
    [one] Ждём { $count } выполняющуюся проверку
    [few] Ждём { $count } выполняющиеся проверки
    [many] Ждём { $count } выполняющихся проверок
   *[other] Ждём { $count } выполняющиеся проверки
}

# The merge summary when nothing blocks. $count is the commits ahead, $base the base branch.
review-checks-merge-merges = { $count ->
    [one] В { $base } вольётся { $count } коммит
    [few] В { $base } вольются { $count } коммита
    [many] В { $base } вольются { $count } коммитов
   *[other] В { $base } вольются { $count } коммита
}

# One item of the merge summary's second line: open todos. The items are joined with ' · ' and the first letter of the line is capitalised.
review-checks-merge-open-todos = { $count ->
    [one] { $count } невыполненный пункт
    [few] { $count } невыполненных пункта
    [many] { $count } невыполненных пунктов
   *[other] { $count } невыполненного пункта
}

# One item of the merge summary's second line: unresolved comments.
review-checks-merge-unresolved-comments = { $count ->
    [one] { $count } нерешённый комментарий
    [few] { $count } нерешённых комментария
    [many] { $count } нерешённых комментариев
   *[other] { $count } нерешённого комментария
}

# The branch facts: the branch was never pushed.
review-checks-unpushed-never = Ещё не отправлена

# The branch facts: nothing to push. $upstream is the upstream branch.
review-checks-unpushed-up-to-date = Совпадает с { $upstream }

# The branch facts: commits not pushed. $count is how many, $upstream the upstream branch.
review-checks-unpushed = { $count ->
    [one] { $count } коммит не отправлен в { $upstream }
    [few] { $count } коммита не отправлены в { $upstream }
    [many] { $count } коммитов не отправлены в { $upstream }
   *[other] { $count } коммита не отправлены в { $upstream }
}

# The branch against its base. $ahead and $behind are commit counts, $base is the base branch.
review-checks-against = Впереди { $base } на { $ahead }, позади на { $behind }

# A conflict's kind after its file: a merge or rebase is in progress.
review-checks-conflict-unmerged = Не слито

# A conflict's kind after its file: it conflicts with the base branch.
review-checks-conflict-with-base = Конфликт с базой

# Who wrote a comment: the user.
review-checks-author-you = Вы

# Who wrote a comment: an agent whose Session has no name.
review-checks-author-agent = Агент

# The Comments heading's count of unresolved threads.
review-checks-unresolved = Нерешённых: { $count }

# A fold's count row for checks that passed or were skipped.
review-checks-fold-passed = Пройдено или пропущено: { $count }

# A fold's count row for resolved threads.
review-checks-fold-resolved = { $count ->
    [one] { $count } решённый тред
    [few] { $count } решённых треда
    [many] { $count } решённых тредов
   *[other] { $count } решённого треда
}

# The pull request's tooltip: its state, then the way to GitHub. $state is the state in words.
review-checks-state-open-on-github = { $state } · Открыть на GitHub
