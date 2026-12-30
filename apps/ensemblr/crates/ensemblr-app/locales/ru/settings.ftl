## Phase 15's command labels, Settings pane names, theme names, and what a
## settings refusal or notice says.

# Menu and palette label: opens the Settings window.
settings-command-open-settings = Настройки…
# Menu and palette label: closes the Settings window.
settings-command-close-settings = Закрыть настройки
# Menu and palette label: opens Repository Settings.
settings-command-open-repo-settings = Настройки репозитория…
# Menu and palette label: opens the command palette.
settings-command-show-palette = Палитра команд…
# Menu and palette label: runs the setup wizard.
settings-command-run-setup-wizard = Мастер настройки…
# Menu and palette label: checks the setup again.
settings-command-recheck-setup = Проверить настройку снова
# Menu and palette label: copies the diagnostics bundle to the clipboard.
settings-command-copy-diagnostics = Скопировать пакет диагностики
# Menu and palette label: opens the file config.json; keep config.json as it is.
settings-command-open-config-file = Открыть config.json
# Menu and palette label: opens the Workspace in the user's primary editor.
settings-command-open-in-primary = Открыть в редакторе
# Menu and palette label: opens the Open in menu.
settings-command-open-in-menu = Открыть в…
# Palette label for opening in a specific app.
settings-command-open-in-target = Открыть в
# Menu and palette label: copies the Workspace's path.
settings-command-copy-path = Копировать путь
# Menu and palette label: opens a repository from GitHub, GitLab or any git address as a Project.
settings-command-open-hosted-project = Открыть репозиторий…
# Menu and palette label: starts a Quick Start Project.
settings-command-quick-start = Быстрый старт…

# View's submenu of Settings panes.
settings-submenu-settings = Настройки
# View's submenu of themes.
settings-submenu-appearance = Оформление

# A Settings pane's name, in the nav and after "Settings:" in the palette.
settings-pane-about = О программе
settings-pane-general = Основные
settings-pane-models = Модели
settings-pane-harnesses = Харнессы
# The panes of environment variables. Not "Environments", so they don't read as the Environments pane of Machines.
settings-pane-variables = Переменные
# Same as English.
settings-pane-git = Git
settings-pane-appearance = Оформление
settings-pane-integrations = Интеграции
# The app menu's item that opens the Integrations pane.
settings-pane-integrations-menu = Интеграции…
# The pane of Machines (Environments).
settings-pane-environments = Окружения
settings-pane-diagnostics = Диагностика
settings-pane-shortcuts = Горячие клавиши
settings-pane-experimental = Экспериментальные
settings-pane-secrets = Секреты

# The Repository pane that says which Linear and Kaneo issues belong to the repository.
settings-pane-issues = Задачи
settings-pane-scripts = Скрипты
settings-pane-settings-file = Файл настроек
settings-pane-actions = Действия
settings-pane-security = Безопасность

# A theme's name. "Match System" follows the operating system's light or dark setting.
settings-theme-system = Как в системе
settings-theme-light = Светлая
settings-theme-dark = Тёмная

# A refusal, shown in a toast or under the row it is about.
settings-failure-locked = Эта настройка управляется за вас, поэтому её нельзя изменить здесь.
settings-failure-invalid = Это значение не подходит для настройки, поэтому осталось прежнее.
settings-failure-not-writable = Агенты не могут менять эту настройку. Вы можете, в настройках.
settings-failure-config-changed = config.json менялся во время сохранения в Ensemblr, поэтому ничего не сохранено. Повторите.
# $variable is the name of an environment variable.
settings-failure-root-from-environment = { $variable } задаёт корневую папку, поэтому её нельзя изменить здесь.
settings-failure-unknown-open-target = Этого приложения больше нет. Обновите список и выберите другое.
settings-failure-launch-failed = Приложение не запустилось.
# $status is the exit status number.
settings-failure-launch-exited = Приложение не запустилось: оно завершилось со статусом { $status }.
settings-failure-preview-stale = Настройки изменились после предпросмотра. Повторите предпросмотр слияния.
# $count is the number of conflicts.
settings-failure-merge-conflicted = { $count ->
    [one] В слиянии { $count } конфликт, поэтому ни один файл не изменён. Разрешите его вручную.
    [few] В слиянии { $count } конфликта, поэтому ни один файл не изменён. Разрешите их вручную.
    [many] В слиянии { $count } конфликтов, поэтому ни один файл не изменён. Разрешите их вручную.
   *[other] В слиянии { $count } конфликта, поэтому ни один файл не изменён. Разрешите их вручную.
}
settings-failure-root-settings-staged = В settings.toml проекта есть проиндексированные или конфликтующие изменения, поэтому он не восстановлен.
# $forge is github, gitlab or other: the forge of the owner the repository was created under.
settings-failure-publish-failed = { $forge ->
    [github] GitHub не создал репозиторий, поэтому ничего не создано.
    [gitlab] GitLab не создал репозиторий, поэтому ничего не создано.
   *[other] Сервис не создал репозиторий, поэтому ничего не создано.
}

# Why a file wasn't written. $path is the file's path.
settings-write-permission-denied = У Ensemblr нет прав на запись в { $path }.
settings-write-no-space = Диск заполнен, поэтому { $path } не записан.
settings-write-read-only = { $path } находится на диске только для чтения.
settings-write-other = Ensemblr не смог записать { $path }. Причина в его логе.

# Why a folder can't be the root.
settings-root-relative = Укажите папку полным путём.
settings-root-not-a-directory = Это файл, а не папка.
settings-root-not-writable = Ensemblr не может писать в эту папку.
# $entries is the number of other items in the folder.
settings-root-unmanaged-content = { $entries ->
    [one] В этой папке уже есть { $entries } посторонний элемент. Выберите пустую папку или ту, которую раньше использовал Ensemblr.
    [few] В этой папке уже есть { $entries } посторонних элемента. Выберите пустую папку или ту, которую раньше использовал Ensemblr.
    [many] В этой папке уже есть { $entries } посторонних элементов. Выберите пустую папку или ту, которую раньше использовал Ensemblr.
   *[other] В этой папке уже есть { $entries } посторонних элемента. Выберите пустую папку или ту, которую раньше использовал Ensemblr.
}
settings-root-forbidden = Эта папка принадлежит другому приложению, например Concierge. Выберите другую.

# A notice: why a new Project wasn't published to GitHub.
settings-notice-publish-gh-missing = Проект пока остаётся в этой системе: gh не установлен.
settings-notice-publish-gh-signed-out = Проект пока остаётся в этой системе: в gh не выполнен вход.
# A notice: why a new Project wasn't published to GitLab.
settings-notice-publish-glab-missing = Проект пока остаётся в этой системе: glab не установлен.
settings-notice-publish-glab-signed-out = Проект пока остаётся в этой системе: в glab не выполнен вход.
settings-notice-publish-owner-refused = Проект пока остаётся в этой системе: этот владелец не принимает новые репозитории.
# $forge is github, gitlab or other: the forge of the owner the repository was created under.
settings-notice-publish-failed = { $forge ->
    [github] Проект пока остаётся в этой системе: GitHub отказался его создавать.
    [gitlab] Проект пока остаётся в этой системе: опубликовать его на GitLab до конца не удалось. Репозиторий там мог уже появиться; проверьте его, прежде чем пробовать снова.
   *[other] Проект пока остаётся в этой системе: сервис отказался его создавать.
}
# A notice after the root moved. $count is the number of repositories in the new root's repos folder that aren't Projects yet.
settings-notice-unregistered-clones = { $count ->
    [one] Один репозиторий в папке repos нового корня ещё не стал проектом. Добавьте его через «Открыть проект…».
    [few] { $count } репозитория в папке repos нового корня ещё не стали проектами. Добавьте их через «Открыть проект…».
    [many] { $count } репозиториев в папке repos нового корня ещё не стали проектами. Добавьте их через «Открыть проект…».
   *[other] { $count } репозитория в папке repos нового корня ещё не стали проектами. Добавьте их через «Открыть проект…».
}
# Open repository's title.
settings-open-title = Открыть репозиторий
# The label above its address field.
settings-open-address = Адрес репозитория
# Its address field's placeholder. Say that owner/name, a group path, a host path or any git URL all work.
settings-open-filter = Найдите репозиторий или вставьте адрес
# The label above its list, which holds the repositories of every forge the user is signed in to.
settings-open-recent = Ваши репозитории
# What the list says while the forges answer.
settings-open-loading = Загружаем ваши репозитории…
# What the list says when nothing matches the address.
settings-open-no-results = Подходящих репозиториев нет. Вставьте адрес, чтобы клонировать.

## Open GitLab project and Quick start's forge choice (phase 28).

# The pill of a project only the host's signed-in users see. Keep it short.
settings-gitlab-internal = Внутренний
# What the list says when the user isn't signed in to any forge. Calm, never an error: gh and glab are the tools.
settings-open-signed-out = Выполните вход через gh или glab, чтобы увидеть список ваших репозиториев. Можно и вставить адрес, чтобы клонировать репозиторий.
# Quick start: the label above the owner select, which lists the owners of every forge the user is signed in to.
settings-quick-start-owner = Владелец
# Same as English.
settings-forge-mark = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] Git
} · { $host }
# The owner select while a forge is asked for its owners. $forge is `github` or `gitlab`.
settings-quick-start-loading = { $forge ->
    [gitlab] Запрашиваем у GitLab ваши группы…
   *[github] Запрашиваем у GitHub ваши аккаунты…
}
# The owner select's only choice when no forge is signed in.
settings-quick-start-this-computer = Только этот компьютер
# Quick start's note under it. Neither forge is signed in; `gh` and `glab` are the commands.
settings-quick-start-local-only = Выполните вход через gh или glab, и быстрый старт сможет опубликовать и проект.
# A GitLab namespace the user owns, among the owners. $path is the namespace.
settings-quick-start-gitlab-you = { $path } (вы)
settings-command-open-repo-automations = Автоматизации репозитория…

# A Settings page: what agents remember.
settings-pane-memory = Память
