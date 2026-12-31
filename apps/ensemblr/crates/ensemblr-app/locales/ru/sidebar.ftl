## The sidebar's words: the nav, the rows' accessible names, the footer's health phrases, and the dialogs its rows open (phase 7, Builder B).

# The raised button at the top, and its menu's other two ways to add a Project (Open project… is [`OPEN_PROJECT`]).
sidebar-new-project = Новый проект
# Open repository: clones from GitHub, GitLab or any git address.
sidebar-open-hosted-project = Открыть репозиторий…
# Quick start.
sidebar-quick-start = Быстрый старт…
# The search button's tooltip.
sidebar-search = Поиск проектов и рабочих пространств
# The filter field's placeholder.
sidebar-filter-placeholder = Фильтр проектов и пространств
# The nav's rows.
sidebar-board = Доска
# History.
sidebar-history = История
# The Issues view, while a tracker account is connected.
# Same as English.
sidebar-issues = Задачи
# Needs you.
sidebar-needs-you = Ждут вас
# The pinned group's header.
sidebar-pinned = Закреплённые
# The Projects' header, below the pinned group.
sidebar-projects = Проекты
# A Project header's + button's tooltip, naming the Project it adds to.
sidebar-new-in = Новое рабочее пространство в { $project }
# A row's menu button.
sidebar-row-menu = Ещё
# The empty sidebar.
sidebar-no-projects = Проектов пока нет.
# Its action.
sidebar-open-project = Открыть проект
# New project's menu item that opens a folder.
sidebar-open-project-item = Открыть проект…
# The folder picker's button.
sidebar-open-project-prompt = Открыть
# A filter that matches nothing.
sidebar-no-matches = Подходящих проектов и рабочих пространств нет.
# The footer's help button.
sidebar-shortcuts = Горячие клавиши
# The rename dialog.
sidebar-rename-title = Переименовать рабочее пространство
# Its button.
sidebar-rename = Переименовать
# Its note: what follows the name.
sidebar-rename-note = Ветка, созданная этим рабочим пространством, получит новое имя.
# The archive dialog's title.
sidebar-archive-title = Архивировать «{ $name }»?
# Its body.
sidebar-archive-body = Его worktree будет удалён; история сохранит работу для восстановления. Файлы, которые git игнорирует, будут удалены, кроме .context и тех, что подпадают под «Файлы для копирования».
# Its button.
sidebar-archive = Архивировать
# The delete dialog's title.
sidebar-delete-title = Удалить «{ $name }»?
# Its body.
sidebar-delete-body = Его сохранённые в архиве изменения, worktree и созданная им ветка будут удалены навсегда.
# Its button.
sidebar-delete = Удалить
# A Harness's name. Case: claude-code.
# Same as English.
sidebar-harness-claude-code = Claude Code
# A Harness's name. Case: codex.
# Same as English.
sidebar-harness-codex = Codex
# A Harness's name. Case: pi.
# Same as English.
sidebar-harness-pi = Pi
# Muse Code's name.
# Same as English.
sidebar-harness-muse = Muse Code
# A Harness's name. Case: fake.
sidebar-harness-fake = Тестовый агент
# What a mark says to a screen reader and in its tooltip. Case: idle.
sidebar-mark-name-idle = Бездействует
# What a mark says to a screen reader and in its tooltip. Case: working.
sidebar-mark-name-working = Работает
# What a mark says to a screen reader and in its tooltip. Case: needs-approval.
sidebar-mark-name-needs-approval = Ждёт вас: разрешение
# What a mark says to a screen reader and in its tooltip. Case: needs-answer.
sidebar-mark-name-needs-answer = Ждёт вас: вопрос
# What a mark says to a screen reader and in its tooltip. Case: needs-password.
sidebar-mark-name-needs-password = Ждёт вас: пароль
# What a mark says to a screen reader and in its tooltip. Case: needs-review.
sidebar-mark-name-needs-review = Ждёт вас: план на проверку
# What a mark says to a screen reader and in its tooltip. Case: needs-notification.
sidebar-mark-name-needs-notification = Ждёт вас: сообщение от агента
# What a mark says to a screen reader and in its tooltip. Case: finished.
sidebar-mark-name-finished = Завершено, не прочитано
# A Workspace mark's tooltip for a failed Session: its `session`'s name ahead of what `said` says.
# Same as English.
sidebar-session-failed = { $session }: { $said }
# Where a Workspace's branch and pull request stand, in words.
# Same as English.
sidebar-git-name-number = { $forge ->
    [gitlab] Запрос на слияние !{ $number }
   *[other] Pull request #{ $number }
}
# What a Workspace's pull request is called before its number is known.
# Same as English.
sidebar-git-name-pull-request = { $forge ->
    [gitlab] Запрос на слияние
   *[other] Pull request
}
# Where a Workspace's branch and pull request stand, in words. Case: branch.
sidebar-git-name-branch = { $forge ->
    [gitlab] Запроса на слияние ещё нет
   *[other] Pull request ещё нет
}
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-draft = { $pr } · черновик
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-open = { $pr } открыт
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-checking = { $pr } открыт · проверки выполняются
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-failing = { $pr } открыт · проверки не проходят
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-conflicting = { $pr } открыт · конфликтует с базой
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-ready = { $pr } открыт · готов к merge
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-merged = { $pr } смержен
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-closed = { $pr } закрыт
# Where a Workspace's branch and pull request stand, in words. Case: done.
sidebar-git-name-done = В архиве
# The footer's phrase and each popover line's. Case: ready.
sidebar-health-ready = Готово
# The footer's phrase and each popover line's. Case: checking.
sidebar-health-checking = Проверка агентов
# The footer's phrase and each popover line's. Case: connecting.
sidebar-health-connecting = Подключение
# The footer's phrase and each popover line's. Case: unreachable.
sidebar-health-unreachable = Демон не запущен
# The footer's phrase and each popover line's. Case: incompatible.
sidebar-health-incompatible = Демон нужно перезапустить
# The footer's phrase and each popover line's. Case: no-agent.
sidebar-health-no-agent = Агент не установлен
# The footer's phrase and each popover line's.
sidebar-health-setup = { $setup }: нужно исправить
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-installed = { $harness } не установлен
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-executable = { $harness } не запускается
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-version-unreadable = { $harness } не вернул версию
# The footer's phrase: the Harness is older than Ensemblr can run. harness: its name.
sidebar-health-harness-too-old = Версия { $harness } слишком старая
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-signed-in = В { $harness } не выполнен вход
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-no-models = { $harness } не предлагает моделей
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-timed-out = { $harness } не ответил
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-models-unreadable = Модели { $harness } не читаются
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-installed = Не установлен
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-executable = Не запускается
# A popover line's state for a Harness with a problem.
sidebar-line-state-version-unreadable = Не вернул версию
# A Harness's state beside its name: older than Ensemblr can run.
sidebar-line-state-too-old = Слишком старая версия
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-signed-in = Вход не выполнен
# A popover line's state for a Harness with a problem.
sidebar-line-state-no-models = Нет моделей
# A popover line's state for a Harness with a problem.
sidebar-line-state-timed-out = Не ответил
# A popover line's state for a Harness with a problem.
sidebar-line-state-models-unreadable = Модели не читаются
# What a popover line is about. Case: daemon.
sidebar-line-daemon = Демон
# A popover line's state, after its subject. Case: ready.
sidebar-line-state-ready = Готово
# A popover line's state, after its subject. Case: checking.
sidebar-line-state-checking = Проверка
# A popover line's state, after its subject. Case: connecting.
sidebar-line-state-connecting = Подключение
# A popover line's state, after its subject. Case: unreachable.
sidebar-line-state-unreachable = Не запущен
# A popover line's state, after its subject. Case: incompatible.
sidebar-line-state-incompatible = Другая версия
# A popover line's state, after its subject. Case: no-agent.
sidebar-line-state-no-agent = Ничего не установлено
# A popover line's state, after its subject. Case: setup.
sidebar-line-state-setup = Нужно исправить
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script-port = { $script } работает на :{ $port }
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script = { $script } работает
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-shell = { $command } работает в { $shell }
