## Phase 10's words (Builder C): its commands' labels, its submenus, why a.

# File's submenu of pull request actions.
review-menu-pull-request = Pull request или запрос на слияние

# File's submenu of Changes actions.
review-menu-changes = Изменения

# Mark Viewed's item on a file already viewed.
review-mark-not-viewed = Отметить как непросмотренный

# Keep Preview Tab Open's item in a row's menu, which opens that row.
review-keep-open = Оставить открытым

# The command that signs GitHub's CLI in, shown in the command chip wherever
# gh isn't signed in.
# Same as English.
review-gh-sign-in = gh auth login

# The command that signs GitLab's CLI in to a host, shown in the command chip
# wherever glab isn't signed in. $host is the GitLab host, such as gitlab.com.
# Same as English.
review-glab-sign-in = glab auth login --hostname { $host }

# The command that signs GitLab's CLI in when the host isn't known.
# Same as English.
review-glab-sign-in-any = glab auth login

# The menu item that runs the search files command.
review-label-search-files = Перейти к файлу…

# The menu item that runs the keep preview tab open command.
review-label-keep-preview-tab-open = Оставить вкладку предпросмотра открытой

# The menu item that runs the push branch command.
review-label-push-branch = Push ветки

# The menu item that runs the commit and push command.
review-label-commit-and-push = Коммит и push

# The menu item that runs the create or update pr command.
review-label-create-or-update-pr = Создать или обновить pull request или запрос на слияние…

# The menu item that runs the create draft pr command.
review-label-create-draft-pr = Создать черновик pull request или запроса на слияние…

# The menu item that runs the create pr manually command.
review-label-create-pr-manually = Создать pull request или запрос на слияние на платформе

# The menu item that runs the mark pr ready command.
review-label-mark-pr-ready = Отметить готовым к ревью

# The menu item that runs the merge pr command.
# Same as English.
review-label-merge-pr = Merge…

# The menu item that runs the resolve conflicts command.
review-label-resolve-conflicts = Разрешить конфликты

# The menu item that runs the fix errors command.
review-label-fix-errors = Исправить непройденные проверки

# The menu item that runs the review changes command.
review-label-review-changes = Ревью изменений

# The menu item that runs the refresh checks command.
review-label-refresh-checks = Обновить проверки

# The menu item that runs the discard all uncommitted command.
review-label-discard-all-uncommitted = Отменить все изменения без коммита…

# The menu item that runs the add all comments to chat command.
review-label-add-all-comments-to-chat = Добавить все комментарии в чат

# The menu item that runs the show agents command.
review-label-show-agents = Агенты

# The menu item that runs the show all files command.
review-label-show-all-files = Все файлы

# The menu item that runs the show changes command.
review-label-show-changes = Изменения

# The menu item that runs the show checks command.
review-label-show-checks = Проверки

# The menu item that runs the show uncommitted command.
review-label-show-uncommitted = Изменения без коммита

# The menu item that runs the toggle split command.
review-label-toggle-split = Diff рядом

# The menu item that runs the toggle wrap command.
review-label-toggle-wrap = Переносить строки

# The menu item that runs the toggle hidden chars command.
review-label-toggle-hidden-chars = Показывать скрытые символы

# The menu item that runs the toggle file mode command.
review-label-toggle-file-mode = Показывать весь файл

# The menu item that runs the toggle markdown source command.
review-label-toggle-markdown-source = Показывать исходник Markdown

# The menu item that runs the toggle viewed command.
review-label-toggle-viewed = Отметить как просмотренный

# The menu item that runs the next change command.
review-label-next-change = Следующее изменение

# The menu item that runs the previous change command.
review-label-previous-change = Предыдущее изменение
review-label-next-file = Следующий изменённый файл
review-label-previous-file = Предыдущий изменённый файл

# The menu item that runs the add comment command.
review-label-add-comment = Добавить комментарий

# The menu item that runs the submit comment command.
review-label-submit-comment = Отправить комментарий

# The menu item that runs the open diff command.
review-label-open-diff = Открыть diff

# The menu item that runs the open file command.
review-label-open-file = Открыть файл

# The menu item that runs the attach to chat command.
review-label-attach-to-chat = Прикрепить к чату

# The menu item that runs the attach diff to chat command.
review-label-attach-diff-to-chat = Прикрепить diff к чату

# The menu item that runs the discard file command.
review-label-discard-file = Отменить изменения…

# The menu item that runs the copy path command.
review-label-copy-path = Копировать путь

# The menu item that runs the add comment to chat command.
review-label-add-comment-to-chat = Добавить в чат

# The menu item that runs the resolve comment command.
review-label-resolve-comment = Решить

# The menu item that runs the reply to comment command.
review-label-reply-to-comment = Ответить

# The menu item that runs the delete comment command.
review-label-delete-comment = Удалить комментарий

# The menu item that runs the open on forge command. It is in the app's menus,
# where no Project is chosen, so it names no forge.
review-label-open-on-forge = Открыть на платформе

# Why a review command is disabled: the branch has no pull request.
review-reason-no-pull-request = У этой ветки ещё нет pull request или запроса на слияние.

# Why a review command is disabled: the branch already has an open pull request.
review-reason-pull-request-open = У ветки уже есть открытый pull request или запрос на слияние.

# Why a review command is disabled: the pull request isn't a draft.
review-reason-not-draft = Pull request или запрос на слияние не является черновиком.

# Why a review command is disabled: the pull request is a draft.
review-reason-draft = Pull request или запрос на слияние — черновик. Сначала отметьте его готовым.

# Why a review command is disabled: the pull request is merged or closed.
review-reason-not-open = Pull request или запрос на слияние смержен или закрыт.

# Why a review command is disabled: no check is failing.
review-reason-no-failing-checks = Непройденных проверок нет.

# Why a review command is disabled: the Workspace has no changes.
review-reason-no-changes = В этом рабочем пространстве нет изменений.

# A file's size under 1 KB. $value is the number of bytes.
review-size-bytes = { $value } Б

# A file's size in kilobytes. $value is a number with one decimal.
review-size-kilobytes = { $value } КБ

# A file's size in megabytes. $value is a number with one decimal.
review-size-megabytes = { $value } МБ

# How long ago something happened: under a minute.
review-ago-just-now = только что

# How long ago something happened, in minutes. Keep it short.
review-ago-minutes = { $count } мин назад

# How long ago something happened, in hours. Keep it short.
review-ago-hours = { $count } ч назад

# How long ago something happened: between one and two days.
review-ago-yesterday = вчера

# How long ago something happened, in days.
review-ago-days = { $count ->
    [one] { $count } день назад
    [few] { $count } дня назад
    [many] { $count } дней назад
   *[other] { $count } дня назад
}

# A toast: a path was refused. $why is the reason, one of the review-path-* messages.
review-failure-invalid-path = Этот путь не подходит: { $why }.

# A toast: the path is not a file. $path is the path.
review-failure-not-a-file = { $path } — не файл.

# A toast: the path is not a folder. $path is the path.
review-failure-not-a-directory = { $path } — не папка.

# A toast: a file couldn't be read. $path is the path.
review-failure-file-unreadable = Ensemblr не смог прочитать { $path }.

# A toast: the file changed under the open view.
review-failure-text-gone = Файл изменился. Откройте его снова.

# A toast: the commit isn't on this branch.
review-failure-unknown-commit = Этого коммита нет в этой ветке.

# A toast: the comment no longer exists.
review-failure-unknown-comment = Этого комментария больше нет.

# A toast: the todo no longer exists.
review-failure-unknown-todo = Этого пункта больше нет.

# A toast: a comment with no text was submitted.
review-failure-empty-body = Сначала что-нибудь напишите.

# A toast: a comment is too long. $max is the limit in characters.
review-failure-body-too-long = Уложитесь в { $max } символов.

# A toast: too many comments at once. $max is the limit.
review-failure-too-many-comments = Добавляйте не больше { $max } комментариев за раз.

# A toast: a comment's line is no longer in the file.
review-failure-line-out-of-range = Этой строки в файле больше нет.

# A toast: the files changed between the preview and the discard.
review-failure-discard-stale = Файлы изменились с момента просмотра. Проверьте ещё раз, что будет отменено.

# A toast: the remote isn't GitHub.
review-failure-not-github = Ensemblr не может определить этот remote. Используйте известный хост или выберите этот репозиторий по умолчанию в gh.

# A notice: GitHub's CLI isn't signed in. A command to run sits beside it.
review-failure-gh-not-authenticated = { $forge ->
    [gitlab] В GitLab CLI не выполнен вход в { $host }. Выполните это в терминале и повторите.
   *[other] В GitHub CLI не выполнен вход. Выполните это в терминале и повторите.
}

# A toast: GitHub is limiting requests.
review-failure-gh-rate-limited = { $forge ->
    [gitlab] GitLab ограничивает запросы. Ensemblr скоро попробует снова.
   *[other] GitHub ограничивает запросы. Ensemblr скоро попробует снова.
}

# A toast: the branch has no pull request.
review-failure-no-pull-request = { $forge ->
    [gitlab] У этой ветки ещё нет запроса на слияние.
   *[other] У этой ветки ещё нет pull request.
}

# A toast: the pull request is a draft.
review-failure-pull-request-is-draft = { $forge ->
    [gitlab] Запрос на слияние — черновик. Сначала отметьте его готовым.
   *[other] Pull request — черновик. Сначала отметьте его готовым.
}

# A toast: the pull request isn't open.
review-failure-pull-request-not-open = { $forge ->
    [gitlab] Запрос на слияние не открыт.
   *[other] Pull request не открыт.
}

# A toast: new commits arrived after the merge summary was made.
review-failure-head-moved = После составления сводки появились новые коммиты, поэтому merge не выполнен. Посмотрите снова.

# A toast: checks are failing or still running.
review-failure-checks-block-merge = { $forge ->
    [gitlab] Проверки не проходят или ещё выполняются.
   *[other] Проверки не проходят или ещё выполняются. Делайте merge всё равно, только если это намеренно.
}

# A toast: the pull request conflicts with its base.
review-failure-merge-conflicts = { $forge ->
    [gitlab] Запрос на слияние конфликтует с целевой веткой. Сначала разрешите конфликты.
   *[other] Pull request конфликтует с базой. Сначала разрешите конфликты.
}

# A toast: the branch has no upstream.
review-failure-no-upstream = У ветки нет upstream. Включите его установку при push или задайте вручную.

# A toast: there is nothing to push.
review-failure-nothing-to-push = Новых изменений для push нет.

# A toast: a git command failed.
review-failure-git = Git завершился с ошибкой. Причина в логе Ensemblr.

# A toast: GitHub's CLI failed.
review-failure-gh = GitHub CLI завершился с ошибкой. Причина в логе Ensemblr.

# A toast: GitLab's CLI isn't installed or won't start.
review-failure-glab-unavailable = GitLab CLI, glab, не установлен или не запускается.

# A toast: GitLab's CLI failed.
review-failure-glab = GitLab CLI завершился с ошибкой. Причина в логе Ensemblr.

# Why a path was refused, after "That path won't do:": it is empty.
review-path-empty = он пуст

# Why a path was refused: it starts at the root.
review-path-absolute = он начинается с корня

# Why a path was refused: it contains . or .. segments.
review-path-relative = в нём есть . или ..

# Why a path was refused: it reaches into the .git folder.
review-path-git-dir = он ведёт в .git

# Why a path was refused: a part of it starts with a dash.
review-path-dash = одна из его частей начинается с -

# Why a path was refused: it has a backslash or a NUL character.
review-path-character = в нём есть обратная косая черта или NUL

# Why a path was refused: it is too long.
review-path-too-long = он слишком длинный

# Why GitHub refused a merge: the branch rules.
review-merge-refused-policy = { $forge ->
    [gitlab] Правила merge GitLab отклонили merge.
   *[other] Правила веток GitHub отклонили merge.
}

# Why GitHub refused a merge: the account's permissions.
review-merge-refused-permissions = { $forge ->
    [gitlab] Ваш аккаунт GitLab не может выполнить merge этого запроса на слияние.
   *[other] Ваш аккаунт GitHub не может выполнить merge этого pull request.
}

# Why GitHub refused a merge: the merge queue.
review-merge-refused-queue = { $forge ->
    [gitlab] Merge train отклонил запрос на слияние.
   *[other] Очередь merge отклонила pull request.
}

# Why GitHub refused a merge: no known reason.
review-merge-refused-other = { $forge ->
    [gitlab] GitLab отклонил merge. Причина в логе Ensemblr.
   *[other] GitHub отклонил merge. Причина в логе Ensemblr.
}

# Why the remote refused a push: it has commits this branch hasn't.
review-push-rejected-non-fast-forward = В remote есть коммиты, которых нет в этой ветке. Сначала сделайте pull или rebase.

# Why the remote refused a push: a hook.
review-push-rejected-hook = Хук на remote отклонил push.

# Why the remote refused a push: credentials.
review-push-rejected-auth = Удалённый репозиторий не принял ваши учётные данные.

# Why the remote refused a push: the branch is protected.
review-push-rejected-protected = Ветка защищена на remote.

# Why the remote refused a push: no known reason.
review-push-rejected-other = Удалённый репозиторий отклонил push. Причина в логе Ensemblr.
