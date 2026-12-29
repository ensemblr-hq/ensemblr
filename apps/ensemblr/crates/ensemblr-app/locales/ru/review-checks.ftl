## The Checks tab's words: the pull request and its pill, the sections.

# The Project's remote is on neither GitHub nor GitLab: the Checks tab's first line.
review-checks-no-forge = Нет удалённого репозитория на GitHub или GitLab: нечего отслеживать

# The tab is on its way.
review-checks-loading = Спрашиваем { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] платформу
}…

# The title field.
review-checks-title-placeholder = Название

# The description field.
review-checks-body-placeholder = Описание

# The buttons.
review-checks-create-pr = { $forge ->
    [gitlab] Создать MR
   *[other] Создать PR
}

# The open pull request, with the editor's words.
review-checks-update-pr = { $forge ->
    [gitlab] Обновить запрос на слияние
   *[other] Обновить pull request
}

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

# When the forge last answered; $ago is a time such as "2 min ago".
review-checks-updated = Обновлено { $ago }

# The same place while the forge is being asked.
review-checks-updating = Обновление…

# The same place on neither GitHub nor GitLab, or when neither ever answered.
review-checks-nothing = Здесь нет проверок

review-checks-edit-pr = Изменить название и описание

# The pull request on its forge, as a tooltip and as a menu row. $forge is github, gitlab or other.
review-checks-open-on-forge = Открыть на { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] платформе
}

# The pull request's tooltip: its state, then the way to its forge. $state is the state in words, $forge is github, gitlab or other.
review-checks-state-open-on-forge = { $state } · Открыть на { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] платформе
}

# The status band's menu of the actions its button doesn't show.
review-checks-more-actions = Ещё

# The band's button and its menu's row for Update pull request.
review-checks-short-update-pr = { $forge ->
    [gitlab] Обновить MR
   *[other] Обновить PR
}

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
review-checks-empty-checks = { $forge ->
    [github] GitHub не сообщает о проверках в этом pull request.
    [gitlab] GitLab не сообщает о заданиях конвейера в этом запросе на слияние.
   *[other] Платформа не сообщает о проверках в этом pull request.
}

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

# A check's state in words: it failed but is allowed to fail (a GitLab job with allow_failure).
review-checks-state-warning = Не пройдена, сбой допустим

# A check's state in words: it waits for someone to start it (a GitLab manual job).
review-checks-state-manual = Ждёт запуска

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

# The Checks tally, one part: how many checks failed but are allowed to (GitLab).
review-checks-tally-warning = Сбой допустим: { $count }

# The Checks tally, one part: how many checks wait for someone to start them (GitLab manual jobs).
review-checks-tally-manual = Вручную: { $count }

# A check row's accessible name. $name is the check, $state its state in words.
# Same as English.
review-checks-check-label = { $name }: { $state }

# The pull request's branches line. $number is the pull request number, $head and $base are branch names.
# Same as English.
review-checks-branches = { $forge ->
    [gitlab] !{ $number } · { $head } → { $base }
   *[other] #{ $number } · { $head } → { $base }
}

# The Checks tab when GitHub couldn't be asked: gh isn't installed. $since says since when, such as '4 min ago'.
review-checks-refresh-failed-unavailable = { $forge ->
    [gitlab] Не удаётся спросить GitLab: его CLI glab не установлен или не запускается. Первая ошибка { $since }; показанное может быть устаревшим.
   *[other] Не удаётся спросить GitHub: его CLI gh не установлен или не запускается. Первая ошибка { $since }; показанное может быть устаревшим.
}

# The Checks tab when GitHub couldn't be asked: gh isn't signed in. $since says since when.
review-checks-refresh-failed-not-authenticated = { $forge ->
    [gitlab] Не удаётся спросить GitLab: в glab не выполнен вход; выполните команду ниже. Первая ошибка { $since }; показанное может быть устаревшим.
   *[other] Не удаётся спросить GitHub: в gh не выполнен вход; выполните команду ниже. Первая ошибка { $since }; показанное может быть устаревшим.
}

# The Checks tab when GitHub couldn't be asked: rate limited. $since says since when.
review-checks-refresh-failed-rate-limited = { $forge ->
    [gitlab] Не удаётся спросить GitLab: он ограничивает запросы. Первая ошибка { $since }; показанное может быть устаревшим.
   *[other] Не удаётся спросить GitHub: он ограничивает запросы. Первая ошибка { $since }; показанное может быть устаревшим.
}

# The Checks tab when GitHub couldn't be asked: gh failed. $since says since when.
review-checks-refresh-failed-failed = { $forge ->
    [gitlab] Не удаётся спросить GitLab: glab завершился с ошибкой, причина в логе Ensemblr. Первая ошибка { $since }; показанное может быть устаревшим.
   *[other] Не удаётся спросить GitHub: gh завершился с ошибкой, причина в логе Ensemblr. Первая ошибка { $since }; показанное может быть устаревшим.
}

# The preview chip's tooltip when the link is Vercel's.
review-checks-open-vercel-preview = Открыть предпросмотр Vercel

# The preview chip's tooltip when the link is Netlify's.
review-checks-open-netlify-preview = Открыть предпросмотр Netlify

# A row of the band's overflow menu: create a pull request. Keep it short.
review-checks-menu-create-pr = { $forge ->
    [gitlab] Создать MR
   *[other] Создать PR
}

# A row of the band's overflow menu: create a draft pull request. Keep it short.
review-checks-menu-create-draft-pr = { $forge ->
    [gitlab] Создать черновик MR…
   *[other] Создать черновик PR…
}

# A row of the band's overflow menu: create the pull request on its forge's site. Keep it short. $forge is github, gitlab or other.
review-checks-menu-create-pr-on-forge = { $forge ->
    [github] Создать PR на GitHub
    [gitlab] Создать MR на GitLab
   *[other] Создать PR на платформе
}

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

# A line under the Checks heading: the forge still shows the head from before a push, so these checks are the previous run's.
review-checks-previous-run = Данные предыдущего запуска. Новый запуск ещё не отражён.

# The merge request's approvals: it has all it needs (GitLab).
review-checks-approvals-approved = Одобрено

# The merge request's approvals: how many are missing (GitLab). $count is zero when GitLab says it isn't approved without counting.
review-checks-approvals-missing = { $count ->
    [0] Ещё не одобрено
    [one] Не хватает { $count } одобрения
    [few] Не хватает { $count } одобрений
    [many] Не хватает { $count } одобрений
   *[other] Не хватает { $count } одобрений
}

# The merge request's approvals: GitLab didn't say how many are missing, so it is not known.
review-checks-approvals-unknown = Одобрения: неизвестно

# What GitLab says of a merge request's merge: the source branch has to be rebased.
review-checks-detail-needs-rebase = GitLab: ветке нужен rebase

# What GitLab says of a merge request's merge: it is a draft.
review-checks-detail-draft = GitLab: это черновик

# What GitLab says of a merge request's merge: its pipeline runs.
review-checks-detail-checks-running = GitLab: конвейер выполняется

# What GitLab says of a merge request's merge: the pipeline has to pass first.
review-checks-detail-checks-must-pass = GitLab: сначала конвейер должен пройти

# What GitLab says of a merge request's merge: it needs approvals.
review-checks-detail-not-approved = GitLab: нужны одобрения

# What GitLab says of a merge request's merge: a reviewer asked for changes.
review-checks-detail-changes-requested = GitLab: рецензент запросил изменения

# What GitLab says of a merge request's merge: discussions are unresolved.
review-checks-detail-discussions-unresolved = GitLab: обсуждения не закрыты

# What GitLab says of a merge request's merge: a merge policy or an external check blocks it.
review-checks-detail-policy = GitLab: merge блокируют правила merge или внешняя проверка

# What GitLab says of a merge request's merge: it conflicts with its target.
review-checks-detail-conflict = GitLab: конфликт с целевой веткой

# What GitLab says of a merge request's merge: it is still working it out.
review-checks-detail-checking = GitLab: ещё определяет, возможен ли merge

# What GitLab says of a merge request's merge: it can merge.
review-checks-detail-mergeable = GitLab: merge возможен

# What GitLab says of a merge request's merge, in a status this version doesn't know. $status is GitLab's own spelling.
review-checks-detail-other = GitLab сообщает: { $status }
