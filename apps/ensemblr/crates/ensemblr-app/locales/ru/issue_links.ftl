## Repository › Issues: which Linear and Kaneo issues belong to a repository.

# The Linear section's title: the product's name, never translated.
# Same as English.
issue-links-linear = Linear

# The Kaneo section's title: the product's name, never translated.
# Same as English.
issue-links-kaneo = Kaneo

# Button beside a section's title: opens a search dialog that adds a link.
issue-links-add = Добавить

# Button on a link's row: the repository stops taking issues from it.
issue-links-remove = Убрать

# The Linear section when nothing is linked.
issue-links-everything-linear = Бэклог показывает все задачи Linear. Подхват не берёт ни одной.

# The Kaneo section when nothing is linked.
issue-links-everything-kaneo = Бэклог показывает все задачи Kaneo. Подхват не берёт ни одной.

# The Linear section when no Linear account is connected, beside a button that opens Integrations.
issue-links-unconnected-linear = Ни один аккаунт Linear не подключён.

# The Kaneo section when no Kaneo account is connected, beside a button that opens Integrations.
issue-links-unconnected-kaneo = Ни один аккаунт Kaneo не подключён.

# Under the links when the repository's settings file names them. The part in backticks is a file name.
issue-links-from-file = Из `settings.toml`, общего для всех, кто работает с этим репозиторием. Изменение здесь создаст ваш список { $tracker }, а файл останется прежним.

# Under the links the user picked, which count instead of what the repository's settings file names, if anything. The part in backticks is a file name.
issue-links-over-file = Ваш список на всех ваших системах. `settings.toml` не используется.

# Button beside the line above: drops the user's own choice, so the file's list counts again. A file name, so no backticks.
issue-links-use-file = Взять из settings.toml

# Under a link that no connected account has any more.
issue-links-missing = Не найдено в подключённых здесь аккаунтах. Задачи отсюда не поступают.

# Under a linked Linear project's name: what it is, and its organization.
issue-links-project-of = Проект · { $organization }

# Under a linked Linear team's name: what it is, and its organization.
issue-links-team-of = Команда · { $organization }

# Under a linked Linear project's name while its organization isn't known.
issue-links-project = Проект

# Under a linked Linear team's name while its organization isn't known.
issue-links-team = Команда

# Under a Linear project that the settings file narrows to some teams. $about is its kind and its organization, such as Project · Acme. $teams is a list of team keys.
issue-links-in-teams = { $about } · только { $teams }

issue-links-count = { $count ->
        [one] { $count } привязка
        [few] { $count } привязки
        [many] { $count } привязок
       *[other] { $count } привязки
    }

# Under a linked Kaneo project's name: the prefix of its issue keys, and its organization.
issue-links-kaneo-project-of = { $key } · { $organization }

# The name of a linked project when nothing says what it is called.
issue-links-unknown-project = Неизвестный проект

# The name of a linked Linear team when nothing says what it is called.
issue-links-unknown-team = Неизвестная команда

# The dialog's search field for Linear.
issue-links-search-linear = Поиск команд и проектов Linear

# The dialog's search field for Kaneo.
issue-links-search-kaneo = Поиск проектов Kaneo

# The dialog's list when nothing matches the search.
issue-links-nothing-typed = Ничего не найдено.

# The dialog's list when the connected Linear accounts have nothing in them.
issue-links-nothing-linear = Нет команд и проектов Linear, которые можно добавить.

# The dialog's list when the connected Kaneo accounts have nothing in them.
issue-links-nothing-kaneo = Нет проектов Kaneo, которые можно добавить.

# One account's teams and projects couldn't be read. $reason is a whole sentence, or `issue-links-reconnect`.
issue-links-unread = Не удалось прочитать { $account }: { $reason }

# The reason in the message above when the account's sign-in no longer works. Integrations is a Settings page.
issue-links-reconnect = Переподключите аккаунт в разделе «{ settings-pane-integrations }».

# Under the dialog's list when Linear gave as many projects as it gives at once.
issue-links-cut-short = Показаны только первые 250 проектов Linear.

# A section whose saved choice is damaged on this Machine, beside the Use settings.toml button, the one thing that replaces it.
issue-links-unreadable = Не удаётся прочитать, что выбрано для этого репозитория, поэтому задачи сюда не поступают.

# Under a link that is a key several Kaneo projects have. The Add button is at the top of the section.
issue-links-ambiguous = Этот ключ есть у нескольких проектов Kaneo, поэтому задачи отсюда не поступают. Добавьте нужный проект.

# What a screen reader calls the Add button of the Linear section.
issue-links-add-linear = Добавить команду или проект Linear

# What a screen reader calls the Add button of the Kaneo section.
issue-links-add-kaneo = Добавить проект Kaneo

# What a screen reader calls the Use settings.toml button of the Linear section.
issue-links-use-file-linear = Взять из settings.toml для Linear

# What a screen reader calls the Use settings.toml button of the Kaneo section.
issue-links-use-file-kaneo = Взять из settings.toml для Kaneo

# What a screen reader calls a link's Remove button. $name is a team or project.
issue-links-remove-named = Убрать: { $name }

# The same when more is known. $about is its kind and its organization, such as Team · Acme.
issue-links-remove-of = Убрать: { $name }, { $about }

# What a screen reader calls a row of the dialog: a team or project, then its kind and its organization.
issue-links-choice = { $name }, { $about }

# The same for one that is linked already, which the row shows with a check.
issue-links-choice-linked = { $name }, { $about }, уже добавлено

# Under a section's links that were picked before the repository had a git remote, beside the Share button.
issue-links-this-clone = Ваш список только для этого клона. `settings.toml` не используется.

# Button beside the line above: gives those links to every clone of the repository and to the whole Fleet.
issue-links-share = Поделиться

# What a screen reader calls the Share button. $tracker is Linear or Kaneo.
issue-links-share-of = Поделиться привязками { $tracker }
issue-links-over-file-here = Ваш список на этой системе. `settings.toml` не используется.
issue-links-remove-last-title = Убрать последнюю связь?
issue-links-remove-last-body = Бэклог покажет все задачи { $tracker }, а подхват не возьмёт из { $tracker } ни одной.
issue-links-open-automations = Открыть «Автоматизации»
issue-links-stopped = { $count ->
        [one] Остановлено, так как изменились связи задач: { $names }.
        [few] Остановлены, так как изменились связи задач: { $names }.
        [many] Остановлены, так как изменились связи задач: { $names }.
       *[other] Остановлены, так как изменились связи задач: { $names }.
    }
issue-links-share-tip = Передать эти связи всем клонам репозитория. Их выбрали, пока у него не было удалённого репозитория git.
issue-links-file-at = Эта страница читает копию в `{ $path }`, а не в пространстве.
