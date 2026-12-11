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
# Menu and palette label: opens a GitHub Project.
settings-command-open-github-project = Открыть проект с GitHub…
# Menu and palette label: opens a GitLab Project.
settings-command-open-gitlab-project = Открыть проект с GitLab…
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
# The pane of Machines (Environments).
settings-pane-environments = Окружения
settings-pane-diagnostics = Диагностика
settings-pane-shortcuts = Горячие клавиши
settings-pane-experimental = Экспериментальные
settings-pane-secrets = Секреты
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
settings-failure-publish-failed = GitHub не создал репозиторий, поэтому ничего не создано.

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
settings-root-forbidden = Эта папка принадлежит Ensemblr 0.2 или Concierge. Выберите другую.

# A notice: why a new Project wasn't published to GitHub.
settings-notice-publish-gh-missing = Проект пока остаётся в этой системе: gh не установлен.
settings-notice-publish-gh-signed-out = Проект пока остаётся в этой системе: в gh не выполнен вход.
# A notice: why a new Project wasn't published to GitLab.
settings-notice-publish-glab-missing = Проект пока остаётся в этой системе: glab не установлен.
settings-notice-publish-glab-signed-out = Проект пока остаётся в этой системе: в glab не выполнен вход.
settings-notice-publish-owner-refused = Проект пока остаётся в этой системе: этот владелец не принимает новые репозитории.
settings-notice-publish-failed = Проект пока остаётся в этой системе: GitHub отказался его создавать.
# A notice after the root moved. $count is the number of repositories in the new root's repos folder that aren't Projects yet.
settings-notice-unregistered-clones = { $count ->
    [one] Один репозиторий в папке repos нового корня ещё не стал проектом. Добавьте его через «Открыть проект…».
    [few] { $count } репозитория в папке repos нового корня ещё не стали проектами. Добавьте их через «Открыть проект…».
    [many] { $count } репозиториев в папке repos нового корня ещё не стали проектами. Добавьте их через «Открыть проект…».
   *[other] { $count } репозитория в папке repos нового корня ещё не стали проектами. Добавьте их через «Открыть проект…».
}

## Open GitLab project and Quick start's forge choice (phase 28).

# Open GitLab project's title.
settings-gitlab-title = Клонировать репозиторий GitLab
# The label above its address field.
settings-gitlab-address = Адрес репозитория
# Its address field's placeholder. Say that a host, a group path or a URL all work.
settings-gitlab-filter = Найдите репозиторий или вставьте group/project или URL
# The label above its host select. Shown when the user is signed in to more than one GitLab host.
settings-gitlab-host = Хост GitLab
# The label above its list.
settings-gitlab-recent = Недавние репозитории
# What the list says when nothing matches the address.
settings-gitlab-no-projects = Подходящих репозиториев нет. Вставьте host/group/project или URL, чтобы клонировать.
# The pill of a project only the host's signed-in users see. Keep it short.
settings-gitlab-internal = Внутренний
# What the list says when the user isn't signed in to any GitLab host.
settings-gitlab-signed-out = Выполните вход через glab, чтобы увидеть список ваших репозиториев GitLab. Можно и вставить адрес, чтобы клонировать репозиторий.
# Quick start: the label above the forge choice.
settings-quick-start-forge = Опубликовать в
# Quick start: a forge and the host it is on, in the forge menu. $forge is `github`, `gitlab` or `other`; $host is the host.
# Same as English.
settings-forge-choice = { $forge ->
    [github] GitHub
    [gitlab] GitLab · { $host }
   *[other] { $host }
}
# Quick start's owner label when the forge is GitLab.
settings-quick-start-gitlab-owner = Группа GitLab
# The owner select while `glab` is asked for the groups.
settings-quick-start-gitlab-loading = Запрашиваем у GitLab ваши группы…
# Quick start's note when GitLab has no namespace to publish under.
settings-quick-start-gitlab-local-only = Остаётся на этом компьютере: в GitLab не выполнен вход.
# A GitLab namespace the user owns, among the owners. $path is the namespace.
settings-quick-start-gitlab-you = { $path } (вы)
