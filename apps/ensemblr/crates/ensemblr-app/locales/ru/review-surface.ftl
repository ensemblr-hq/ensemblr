## The code surface's words: its toolbar, its notices, a gap's buttons.

# The toolbar's toggles.
review-surface-unified = Единый

# Side by side.
review-surface-split = Рядом

# Why split is off.
review-surface-split-narrow = Для режима «Рядом» нужна ширина 900 px. Расширьте окно или закройте панель.

# The wrap toggle's tooltip: long lines wrap.
review-surface-wrap = Переносить длинные строки

# The hidden characters toggle's tooltip.
review-surface-hidden = Показывать скрытые символы

# The whole file toggle's tooltip: the whole file around the changes.
review-surface-whole = Показать весь файл

# The file is viewed.
review-surface-viewed = Просмотрено

# The menu that holds wrap, hidden characters and whole file on a narrow
# surface.
review-surface-view = Вид

# Its items, in Title Case as menu items are.
review-surface-menu-wrap = Переносить строки

# Hidden characters, in the View menu.
review-surface-menu-hidden = Показывать скрытые символы

# The whole file, in the View menu.
review-surface-menu-whole = Показывать весь файл

# A Markdown file's source.
review-surface-source = Исходник

# A Markdown file's preview.
review-surface-preview = Просмотр

# A file outside the worktree: read-only.
review-surface-outside = Вне рабочего пространства

# A gap's buttons.
# Same as English.
review-surface-gap-up = ↑ 20

# From its bottom.
# Same as English.
review-surface-gap-down = ↓ 20

# The document is on its way.
review-surface-loading = Открывается…

# Nothing changed in it.
review-surface-no-diff = В этом файле нет изменений.

# A picture whose file couldn't be read from its Machine.
review-surface-picture-unfetched = Не удалось загрузить это изображение.

# An empty file.
review-surface-empty-file = Этот файл пуст.

# The composer.
review-surface-composer-placeholder = Оставить комментарий

# Its send button.
review-surface-post = Комментировать

# Its cancel button.
review-surface-cancel = Отмена

# While it sends.
review-surface-posting = Отправка…

# A comment on the whole file.
review-surface-on-file = К файлу

# A thread's actions.
review-surface-resolve = Решить

# Open it again.
review-surface-reopen = Открыть снова

# Answer it.
review-surface-reply = Ответить

# The reply field, empty.
review-surface-reply-placeholder = Напишите ответ…

# To the chat.
review-surface-to-chat = Добавить в чат

# The file's diff, from a thread.
review-surface-open-diff = Открыть diff

# Gone.
review-surface-delete = Удалить

# A thread's action: open it on its forge. $forge is github, gitlab or other.
review-surface-on-forge = Открыть на { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] платформе
}

# The row menu's copy items.
review-surface-copy-line = Копировать строку

# The whole hunk.
review-surface-copy-hunk = Копировать hunk

# A comment on the line.
review-surface-comment-here = Комментировать строку

# Its one action.
review-surface-ask-agent = Попросить агента решить

# A dialog that couldn't load: asks again.
review-surface-try-again = Повторить

# A notice: a side is over the display limit. $lines is the side's line count, already formatted with separators.
review-surface-truncated = Показаны первые 20 000 из { $lines } строк; остальное слишком велико для показа здесь.

# A binary file's line. $old and $new are the sizes before and after, such as 14.2 KB.
review-surface-binary-changed = Бинарный файл: было { $old }, стало { $new }.

# A binary file's line when it is new. $size is its size.
review-surface-binary-added = Бинарный файл, { $size }.

# A binary file's line when it was deleted. $size is its former size.
review-surface-binary-deleted = Бинарный файл, { $size }, удалён.

# A binary file's line with no sizes.
review-surface-binary = Бинарный файл.

# A gap's button when one line is hidden.
review-surface-gap-all-one = Показать 1 скрытую строку

# A gap's button for all of its hidden lines. $lines is the count, formatted with separators.
review-surface-gap-all = Показать скрытые строки: { $lines }

# The reply dialog's title when the user answers their own comment.
review-surface-reply-to-you = Ответ на ваш комментарий

# The reply dialog's title. $author is whoever wrote the comment, such as @mkovacs.
review-surface-reply-to = Ответ для { $author }

# A resolved thread, collapsed. $by is who resolved it.
review-surface-resolved-by = Кто отметил как решённое: { $by }

# The conflict view's line during a merge or rebase, with the sides next to each other.
review-surface-conflict-in-progress-split = Не слито: наша версия слева, их версия справа.

# The conflict view's line during a merge or rebase, with one side above the other.
review-surface-conflict-in-progress = Не слито: сначала наша версия, затем их.

# The conflict view's line for a branch that would conflict with its base, sides next to each other.
review-surface-conflict-against-base-split = Конфликтовала бы с базой: эта ветка слева, база справа.

# The conflict view's line for a branch that would conflict with its base, one side above the other.
review-surface-conflict-against-base = Конфликтовала бы с базой: сначала эта ветка, затем база.
