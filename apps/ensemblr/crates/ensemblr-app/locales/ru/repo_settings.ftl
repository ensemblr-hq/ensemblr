## The Repository Settings panes: Git, Scripts, Actions, Security and the layers behind each value.

# Shown when no Project is picked in the Repository Settings list.
repo-settings-no-project = Выберите проект в списке слева, чтобы увидеть его настройки.
# Shown while the Project's settings load.
repo-settings-loading = Чтение настроек проекта…
# Over a pane, when the values come from a Workspace's branch. $branch is the branch name. Keep the `backticks` and the file name.
repo-settings-reading-branch = Значения берутся из `.ensemblr/settings.toml` в `{ $branch }`, ваших личных настроек для этого проекта и config.json.
# Over a pane, when the values come from the Project's checkout. Keep the `backticks` and the file name.
repo-settings-reading-checkout = Значения берутся из `.ensemblr/settings.toml` в рабочей копии проекта, ваших личных настроек для этого проекта и config.json.
# Shown when the Project has no committed settings file. Keep the `backticks` and the file name.
repo-settings-no-file = В проекте нет закоммиченного `.ensemblr/settings.toml`, поэтому значения берутся из ваших личных настроек для этого проекта и config.json.
# Shown when settings.toml doesn't parse. $line and $column say where. Keep the `backticks` and the file name.
repo-settings-unparseable = `.ensemblr/settings.toml` не разбирается (строка { $line }, столбец { $column }), поэтому его значения игнорируются, а запись в него невозможна, пока он не исправлен.

# A layer's name, as a row says where its value comes from. Keep file names as they are.
# Same as English.
repo-settings-source-worktreeinclude = .worktreeinclude
# Same as English.
repo-settings-source-committed = settings.toml
repo-settings-source-personal = ваше значение
repo-settings-source-user-rule = правило config.json
# Same as English.
repo-settings-source-user-default = config.json
repo-settings-source-built-in = значение по умолчанию

# Where a layered row's effective value comes from, in "In effect: value · from".
repo-settings-in-effect-default = по умолчанию
repo-settings-in-effect-override = ваше переопределение
# What a layered row leads with. $value is the value in effect, $from where it comes from.
repo-settings-in-effect = Действует: { $value } · { $from }

# The small label over the user's own field on a layered row.
repo-settings-your-override = Ваше переопределение
# Over a Setup or Archive field: it edits the file the repository shares.
repo-settings-script-shared = Общее, в settings.toml
# The disclosure that hides the list of layers of a key.
repo-settings-layers-hide = Скрыть источники
# The disclosure that lists every layer of a key. $count is the number of layers.
repo-settings-layers-show = { $count ->
    [one] Задано в { $count } месте
    [few] Задано в { $count } местах
    [many] Задано в { $count } местах
   *[other] Задано в { $count } местах
}
# A layer's own name in the list of layers.
repo-settings-layer-yours = Ваше
# One layer in that list. $source is the layer's name, $value its value.
# Same as English.
repo-settings-layer-line = { $source }: { $value }
# The layer whose value is in effect, in that list.
repo-settings-layer-line-winning = { $source }: { $value }, действует

# A setting's value shown as a word.
repo-settings-value-on = Вкл.
repo-settings-value-off = Выкл.
# An empty list of values.
repo-settings-value-nothing = ничего
# How many variables a setting holds. $count is the number.
repo-settings-variables = { $count ->
    [one] { $count } переменная
    [few] { $count } переменные
    [many] { $count } переменных
   *[other] { $count } переменной
}

# Section titles of the Git pane.
repo-settings-branches = Ветки
repo-settings-archive-and-merge = Архивация и merge
repo-settings-upstream = Push и задачи
repo-settings-new-workspaces = Новые рабочие пространства

# Git pane rows: each setting's label, then the line under it.
repo-settings-git-branch-from = Создавать ветку от
repo-settings-git-branch-from-hint = Новые рабочие пространства ответвляются от этой ветки.
repo-settings-git-branch-prefix = Префикс веток
repo-settings-git-branch-prefix-hint = С него начинается имя каждой ветки, которую создаёт рабочее пространство.
repo-settings-git-remote = Удалённый репозиторий
repo-settings-git-remote-hint = Удалённый репозиторий, из которого рабочие пространства делают fetch и в который делают push.
repo-settings-git-delete-branch = Удалять ветку при архивации
repo-settings-git-delete-branch-hint = Архивация рабочего пространства удаляет созданную им локальную ветку. Ветка в remote остаётся.
repo-settings-git-archive-after-merge = Архивировать после merge
repo-settings-git-archive-after-merge-hint = Рабочее пространство, чей pull request или запрос на слияние смержен, архивируется.
# The Git pane's forge row: its label, then the line under it. Say that the host decides when it is left on automatic.
repo-settings-git-forge = Платформа
repo-settings-git-forge-hint = На какой платформе находится этот репозиторий, когда это не видно по хосту. Для GitLab Self-Managed здесь нужен GitLab или вход через glab.
# The forge row's choices: the name, then the line under it. Keep each short.
repo-settings-git-forge-auto = Автоматически
repo-settings-git-forge-auto-line = Определяется по хосту
# Same as English.
repo-settings-git-forge-github = GitHub
repo-settings-git-forge-github-line = Pull request, через gh
# Same as English.
repo-settings-git-forge-gitlab = GitLab
repo-settings-git-forge-gitlab-line = Запросы на слияние, через glab
repo-settings-git-forge-none = Нет
repo-settings-git-forge-none-line = Без pull request и запросов на слияние
# The forge section's title in the Git pane.
repo-settings-forge = Платформа
repo-settings-git-update-base = Обновлять базу после merge
repo-settings-git-update-base-hint = После merge локальная базовая ветка перематывается вперёд. Ветка со своими коммитами остаётся нетронутой.
repo-settings-git-set-upstream = Задавать upstream при push
repo-settings-git-set-upstream-hint = Обычный git push из нового рабочего пространства задаёт upstream его ветки.
repo-settings-git-upstream-issues = Задачи из upstream
repo-settings-git-upstream-issues-hint = В форке задачи берутся из репозитория, от которого он ответвлён.
repo-settings-git-files-to-copy = Файлы для копирования
repo-settings-git-files-to-copy-hint = Игнорируемые файлы, которые новое рабочее пространство получает из рабочей копии. Шаблоны разделяйте запятыми.

# What a text field shows while it is empty and has nothing to fall back to.
repo-settings-not-set = Не задано
# Branch from's first choice. $branch is the branch the layers below set.
repo-settings-branch-from-default = По умолчанию ({ $branch })
repo-settings-branch-from-default-hint = Берёт ветку из settings.toml или config.json.
repo-settings-branch-from-project-default = Ветка проекта по умолчанию
repo-settings-branch-from-project-default-hint = Ветка, которую remote называет основной.
# The first choice of a switch a layer below may decide.
repo-settings-follow-on = По умолчанию (вкл.)
repo-settings-follow-off = По умолчанию (выкл.)
repo-settings-follow = По умолчанию
repo-settings-follow-hint = Берёт значение из settings.toml, config.json или по умолчанию.
# A switch's own choices.
repo-settings-switch-on = Вкл.
repo-settings-switch-off = Выкл.
repo-settings-switch-hint = Для этого проекта, что бы ни говорил config.json.
repo-settings-committed-switch-hint = Записывается в settings.toml рабочего пространства.

# The Scripts pane: the row that names the Workspace written to, then its line.
repo-settings-writes-to = Запись в
repo-settings-writes-to-hint = Рабочее пространство, чей settings.toml принимает ваши изменения. Они попадут в проект при merge его ветки.

# A Workspace picker with none chosen.
repo-settings-choose-workspace = Выберите рабочее пространство
# The default run script picker with none set.
repo-settings-no-default-script = Нет
# A Workspace in that picker. $branch is its branch name; a long one is cut to 30 characters, so keep this short.
repo-settings-on-branch = В ветке { $branch }
# Title shown when there is no live Workspace to write scripts onto.
repo-settings-no-workspace-title = Нет рабочего пространства для записи
# Why there is no Workspace to write to. Keep the `backticks` and the file name.
repo-settings-no-workspace = Скрипты сохраняются в `.ensemblr/settings.toml` рабочего пространства и попадают в проект при merge этой ветки. Ensemblr никогда не пишет в собственную рабочую копию проекта.
# Button: make a Workspace and stay here to write to it.
repo-settings-new-workspace = Создать рабочее пространство для скриптов
# The same button while the Workspace is being made.
repo-settings-creating-workspace = Создание…
# Section title for the lifecycle scripts.
repo-settings-lifecycle = Жизненный цикл
# The setup script's row: label, then the line under it.
repo-settings-setup = Настройка
repo-settings-setup-hint = Запускается при открытии рабочего пространства, если изменились данные, от которых зависит скрипт.
# The archive script's row: label, then the line under it.
repo-settings-archive = Архивация
repo-settings-archive-hint = Запускается перед архивацией рабочего пространства.
# A command field's empty text.
repo-settings-no-command = Нет команды
# The run mode row: label, then the line under it.
repo-settings-run-mode = Запуск скриптов в
repo-settings-run-mode-hint = Может ли скрипт запуска работать в нескольких рабочих пространствах одновременно.
# A run mode's name, then the line under it.
repo-settings-run-mode-concurrent = Нескольких рабочих пространствах сразу
repo-settings-run-mode-concurrent-hint = Запуск скрипта не останавливает его в других местах.
repo-settings-run-mode-nonconcurrent = Одном рабочем пространстве за раз
repo-settings-run-mode-nonconcurrent-hint = Запуск скрипта останавливает скрипты запуска в других рабочих пространствах проекта.
# The "run after setup" row: label, then the line under it.
repo-settings-auto-run = Запуск после настройки
repo-settings-auto-run-hint = Запускает скрипт запуска по умолчанию, когда настройка завершится.

# Section title of the Run scripts list.
repo-settings-run-scripts = Скрипты запуска
# The line under that title. "Run tab" is the Dock's tab of that name.
repo-settings-run-scripts-line = Команды, которые запускает вкладка «Запуск» дока.
# Shown when the Project has no run script yet.
repo-settings-no-run-scripts = Скриптов запуска пока нет.
# A run script's line when it is the default and has places. $places is a comma-separated list of places.
repo-settings-run-script-default-available = Скрипт по умолчанию. Доступен: { $places }.
# A run script's line when it is the default.
repo-settings-run-script-default = Скрипт по умолчанию.
# A run script's line. $places is a comma-separated list of places.
repo-settings-run-script-available = Доступен: { $places }.
# The default script's row: label, then the line under it.
repo-settings-default-script = Скрипт по умолчанию
repo-settings-default-script-hint = Тот, что док запускает первым и который запускается после настройки.
# The icon picker's tooltip. $icon is the icon's name, such as "Shield check".
repo-settings-icon-tip = Значок: { $icon }
# Remove a run script (a button's accessible label). $name is the script's name.
repo-settings-remove = Удалить «{ $name }»
# The question before removing a run script. $name is the script's name.
repo-settings-remove-question = Удалить «{ $name }»?
# The remove button.
repo-settings-remove-button = Удалить
# Shown when a new script has no name.
repo-settings-needs-name = Дайте скрипту имя.
# Shown when a new script has no command.
repo-settings-needs-command = Укажите команду для запуска скрипта.
# Shown when a new script's name is already used.
repo-settings-name-taken = Скрипт запуска с таким именем уже есть.
# Shown when a request is made while the computer that holds the Project isn't connected.
repo-settings-not-connected = Система с этим проектом не подключена, поэтому ничего не прочитано и не сохранено.
# Shown when the settings file changed since it was read.
repo-settings-scripts-changed = Файл изменился после чтения, поэтому ничего не сохранено. Внесите изменение ещё раз.
# The line under the question before removing a run script. Keep the file name.
repo-settings-remove-script-line = Он будет удалён из settings.toml этого проекта. Добавьте его снова, чтобы вернуть.
# The new script's name field label.
repo-settings-new-name = Имя
# The new script's command field label.
repo-settings-new-command = Команда
# The button that adds the new script.
repo-settings-add = Добавить
# The new script's row: label, then the line under it. "dev" is an example script name.
repo-settings-add-script = Добавить скрипт запуска
repo-settings-add-script-hint = Имя, например dev, и команда, которую он выполняет.

# Settings file pane: the section about edits made in the checkout.
repo-settings-stranded-section = Правки в рабочей копии
# The checkout's file has edits that are on no branch. Keep the `backticks` and the file name.
repo-settings-stranded = В `.ensemblr/settings.toml` рабочей копии есть правки, которых нет ни в одной ветке. Опубликуйте их в рабочее пространство, и они попадут в проект при merge его ветки.
# Nothing is stranded in the checkout. Keep the `backticks` and the file name.
repo-settings-not-stranded = `.ensemblr/settings.toml` рабочей копии совпадает с последним коммитом: публиковать нечего.
# The Workspace picker's row here: label, then the line under it.
repo-settings-publish-to = Опубликовать в
repo-settings-publish-to-hint = Рабочее пространство, чей settings.toml принимает правки из рабочей копии.
# Button: preview the merge.
repo-settings-preview = Предпросмотр merge

# Button: publish the checkout's edits onto a Workspace. $workspace is its name.
repo-settings-publish = Опубликовать в «{ $workspace }»
# What the preview's diff is. $workspace is the Workspace's name. Keep the file name.
repo-settings-preview-heading = Эти строки изменятся в settings.toml рабочего пространства «{ $workspace }»:
# The merge changes nothing. $workspace is the Workspace's name.
repo-settings-nothing-to-merge = Сливать нечего: в «{ $workspace }» уже есть эти настройки.
# The merge conflicts. $count is the number of conflicts, $workspace the Workspace's name.
repo-settings-conflicted = { $count ->
    [one] В слиянии { $count } конфликт, поэтому ни один файл не изменён. Отредактируйте файл «{ $workspace }» вручную.
    [few] В слиянии { $count } конфликта, поэтому ни один файл не изменён. Отредактируйте файл «{ $workspace }» вручную.
    [many] В слиянии { $count } конфликтов, поэтому ни один файл не изменён. Отредактируйте файл «{ $workspace }» вручную.
   *[other] В слиянии { $count } конфликта, поэтому ни один файл не изменён. Отредактируйте файл «{ $workspace }» вручную.
}
# Published, with where the old file is. $workspace is the Workspace's name, $path where its file from before is kept. Keep the `backticks`.
repo-settings-published = Опубликовано в «{ $workspace }». Его прежний файл лежит в `{ $path }`.
# The restore row: label, then the line under it.
repo-settings-restore = Восстановить копию рабочей копии
repo-settings-restore-hint = Возвращает файл рабочей копии к последнему коммиту, когда правки надёжно лежат в ветке.
# The restore button.
repo-settings-restore-button = Восстановить
# The question before restoring. Keep the `backticks` and the file name.
repo-settings-restore-question = Вернуть `.ensemblr/settings.toml` рабочей копии к последнему коммиту? Копия отредактированного файла сначала сохранится.
# The restore dialog's confirm button.
repo-settings-restore-confirm = Восстановить
# The restore dialog's cancel button.
repo-settings-cancel = Отмена
# Restored, with where the edited copy is. $path is that copy's path. Keep the `backticks`.
repo-settings-restored = Восстановлено. Версия файла с вашими правками сохранена в `{ $path }`.

# Actions pane: the line over the prompts. Keep the file name.
repo-settings-actions-line = Ваш текст направляет каждое действие только для вас. Команда получает общий текст из settings.toml.
# Actions pane: the prompts' section title.
repo-settings-prompts = Промпты действий
# A prompt's label, then the line under it.
repo-settings-prompt-code-review = Ревью кода
repo-settings-prompt-code-review-hint = Направляет кнопку ревью.
repo-settings-prompt-create-pr = Создание pull request или запроса на слияние
repo-settings-prompt-create-pr-hint = Направляет создание pull request или запроса на слияние.
repo-settings-prompt-fix-errors = Исправление ошибок
repo-settings-prompt-fix-errors-hint = Направляет исправление ошибок.
repo-settings-prompt-resolve-conflicts = Разрешение конфликтов
repo-settings-prompt-resolve-conflicts-hint = Направляет разрешение конфликтов.
repo-settings-prompt-branch-rename = Имена веток
repo-settings-prompt-branch-rename-hint = Направляет имена, которые агенты дают веткам.
repo-settings-prompt-general = Каждый новый чат
repo-settings-prompt-general-hint = Идёт перед первым сообщением каждого нового чата в этом проекте.
# The committed text's label. Keep the file name.
repo-settings-shared = Общий текст в settings.toml
# The chip of a prompt whose committed text applies. Keep the file name.
repo-settings-from-settings-toml = Из settings.toml
# Where the shared text comes from instead, when it isn't committed. $source is a layer's name.
repo-settings-shared-from = Из: { $source }
# Shown when a prompt has no shared text.
repo-settings-no-shared = Общего текста нет.

# The user's own text's label.
repo-settings-yours-label = Ваш текст
# The user's own text's empty field.
repo-settings-yours-placeholder = Ваш собственный текст для этого действия
# Says that the user's own text wins over the shared text.
repo-settings-yours-wins = Ваш текст заменяет общий только для вас.

# Security pane: the section title.
repo-settings-permission-mode = Режим разрешений
# The line under it.
repo-settings-permission-line = Что агенты этого проекта могут делать без подтверждения в этой системе. Настройка отдельного рабочего пространства имеет приоритет.
# The choice that follows the lower layers. Keep the file name.
repo-settings-follow-config = Как в config.json
# The same choice naming the mode it gives now. $mode is a Permission mode's name.
repo-settings-follow-config-mode = Как в config.json: { $mode }
repo-settings-follow-config-hint = Режим, который config.json задаёт этому проекту.
# A Permission mode's name, then the line under it.
repo-settings-mode-workspace-trusted = Доверие рабочему пространству
repo-settings-mode-workspace-trusted-hint = Работа внутри рабочего пространства идёт свободно; выход за его пределы сначала спрашивает.
repo-settings-mode-approval-required = Нужно подтверждение
repo-settings-mode-approval-required-hint = Каждая запись сначала спрашивает.
repo-settings-mode-read-only = Только чтение
repo-settings-mode-read-only-hint = Агенты ничего не меняют.

# Environment pane: the variables in effect.
repo-settings-variables-in-effect = Действуют
# The line under them.
repo-settings-variables-in-effect-line = Что получают агенты, скрипты запуска и терминалы этого проекта и откуда берётся каждая переменная.
# Shown when the Project has no variables.
repo-settings-no-variables = У этого проекта нет переменных.
# A variable that is the user's own.
repo-settings-variable-yours = Ваша
# A variable's source. $source is a layer's name.
repo-settings-variable-from = Из: { $source }
# A variable's source when a higher layer hides the user's own. $from is the text of the source above.
repo-settings-variable-shadowed = { $from }, поверх вашей
# The user's own variables, as a section title.
repo-settings-yours = Ваши
# The line under them. Keep NAME=value and the file names as they are.
repo-settings-yours-line = По одному NAME=value в строке, для этого проекта в этой системе. settings.toml перекрывает их по именам; они перекрывают config.json.
# A line that isn't NAME=value. $line is its number. Keep NAME=value as it is.
repo-settings-bad-variable = Строка { $line } не в виде NAME=value с именем из букв, цифр и _, поэтому ничего не сохранено.
