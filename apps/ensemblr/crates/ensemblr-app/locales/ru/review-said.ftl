## What a review action says once it is done, in a quiet toast; a refusal.

# The Session was busy and the Workspace holds follow-ups back.
review-said-refused-while-busy = Агент занят, а это рабочее пространство удерживает дополнительные сообщения до конца его хода.

# Nothing was unresolved to attach.
review-said-nothing-to-attach = Нет нерешённых тредов для прикрепления.

# Nothing conflicts, so there was nothing to resolve.
review-said-nothing-conflicts = Конфликтов нет.

# A toast: the branch was pushed and its upstream set.
review-said-pushed-with-upstream = Ветка отправлена, upstream настроен.

# A toast: the branch was pushed.
review-said-pushed = Ветка отправлена.

# A toast: the agent was asked to commit and push.
review-said-asked-commit-and-push = Агента попросили сделать коммит и push.

# A toast: the agent was asked to open a draft pull request.
review-said-asked-create-draft-pr = { $forge ->
    [gitlab] Агента попросили открыть черновик запроса на слияние.
   *[other] Агента попросили открыть черновик pull request.
}

# A toast: the agent was asked to open the pull request.
review-said-asked-create-pr = { $forge ->
    [gitlab] Агента попросили открыть запрос на слияние.
   *[other] Агента попросили открыть pull request.
}

# A toast: the agent was asked to update the pull request.
review-said-asked-update-pr = { $forge ->
    [gitlab] Агента попросили обновить запрос на слияние.
   *[other] Агента попросили обновить pull request.
}

# A toast: the agent was asked to resolve the conflicts.
review-said-asked-resolve-conflicts = Агента попросили разрешить конфликты.

# A toast: the agent was asked to fix the failing checks.
review-said-asked-fix-errors = Агента попросили исправить непройденные проверки.

# A toast: a review of the changes was started.
review-said-asked-review = Ревью изменений запущено.

# A toast: Add all to chat took ten threads. $of is how many were unresolved.
review-said-capped = Прикреплены первые 10 из { $of } нерешённых тредов.

# A toast: a discard found nothing to discard.
review-said-discarded-nothing = Отменять нечего.

# A toast: tracked files were reverted. $count is how many.
review-said-discarded-reverted = { $count ->
    [one] Возвращён { $count } файл
    [few] Возвращены { $count } файла
    [many] Возвращено { $count } файлов
   *[other] Возвращено { $count } файла
}.

# A toast: untracked files were deleted. $count is how many.
review-said-discarded-deleted = { $count ->
    [one] Удалён { $count } файл
    [few] Удалены { $count } файла
    [many] Удалено { $count } файлов
   *[other] Удалено { $count } файла
}.

# A toast: some files were reverted and others deleted. $tracked and $untracked are the counts.
review-said-discarded-both = { $tracked ->
    [one] Возвращён { $tracked } файл
    [few] Возвращены { $tracked } файла
    [many] Возвращено { $tracked } файлов
   *[other] Возвращено { $tracked } файла
}, { $untracked ->
    [one] удалён { $untracked } файл
    [few] удалены { $untracked } файла
    [many] удалено { $untracked } файлов
   *[other] удалено { $untracked } файла
}.
