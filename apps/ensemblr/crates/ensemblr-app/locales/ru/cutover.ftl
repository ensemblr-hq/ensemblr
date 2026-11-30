## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = Переход с Ensemblr 0.2

# Closes the review.
cutover-close = Не сейчас

# Copies the review as a text report.
cutover-copy-report = Копировать отчёт

# Button that runs the reviewed plan.
cutover-run = Применить

# Leaves a review with nothing left to run.
cutover-done = Готово

# Shown while the old installation is scanned.
cutover-scanning = Проверка существующей установки…

# Shown while the plan runs.
cutover-applying = Добавление…

# Headline when the plan is ready.
cutover-ready = Готово к добавлению

# Explains the ready plan.
cutover-ready-detail = Проверьте план перед применением. Если что-то изменится, сначала проверьте новый план.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Ensemblr 0.2 всё ещё работает

# Explains the blocked state.
cutover-blocked-detail = Закройте Ensemblr 0.2 и повторите проверку.

# Headline when there is nothing to move.
cutover-empty = Нечего добавлять

# Explains the empty state.
cutover-empty-detail = Чтобы завершить проверку этой папки, можно применить этот план.

# Headline when the scan failed.
cutover-failed = Ensemblr не удалось завершить проверку

# Headline after the plan ran.
cutover-applied = Проверка завершена

# Headline when everything was already moved.
cutover-repeated = Новые проекты, рабочие пространства и сессии не добавлены.

# Button that scans again.
cutover-try-again = Проверить снова

# Why a ready plan can't run yet, beside its button.
cutover-only-release = Это можно сделать только в установленной копии Ensemblr.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Ожидание демона Ensemblr.

# Summary row label.
cutover-projects = Проекты

# Summary row label.
cutover-workspaces = Рабочие пространства

# Summary row label.
cutover-sessions = Возобновляемые сессии

# Summary row label: items left behind.
cutover-skipped = Остались в Ensemblr 0.2

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = Не включено

# A row's verdict before a run: the item will be moved.
cutover-adopt = Будет добавлено

# A row's verdict once cutover ran.
cutover-adopted = Добавлено

# A row's verdict: the item is already here.
cutover-already-present = Уже есть

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = Добавлено { $projects } { $projects ->
        [one] проект
        [few] проекта
        [many] проектов
       *[other] проекта
    }, { $workspaces } { $workspaces ->
        [one] рабочее пространство
        [few] рабочих пространства
        [many] рабочих пространств
       *[other] рабочих пространства
    } и { $sessions } { $sessions ->
        [one] возобновляемая сессия
        [few] возобновляемые сессии
        [many] возобновляемых сессий
       *[other] возобновляемой сессии
    }.

# A kind of data cutover doesn't move.
cutover-not-migrated-board = Колонки доски и их порядок
cutover-not-migrated-pins = Закреплённые рабочие пространства
cutover-not-migrated-chat-tabs = Открытые вкладки чатов и их порядок
cutover-not-migrated-ui-preferences = Настройки окна и интерфейса

# A row's count when Ensemblr 0.2 kept none.
cutover-observed-unknown = Не учитывалось в Ensemblr 0.2

# A row's count in Ensemblr 0.2. { $count } is a number.
cutover-observed-count = найдено в Ensemblr 0.2: { $count }

# Why an item is left in Ensemblr 0.2.
cutover-skip-unsafe-path = Небезопасный путь
cutover-skip-missing = Путь больше не существует
cutover-skip-not-directory = Ожидалась папка
cutover-skip-not-repository = Нет поддерживаемого репозитория Git
cutover-skip-broken-worktree = Повреждённый worktree Git
cutover-skip-branch-collision = Ветка уже используется другим рабочим пространством
cutover-skip-session-collision = Сессия уже принадлежит другому рабочему пространству
cutover-skip-malformed-config = Не удалось безопасно прочитать конфигурацию

# A Harness's name; product names, keep as is.
# Same as English.
cutover-harness-claude-code = Claude Code
# Same as English.
cutover-harness-codex = Codex
# Same as English.
cutover-harness-pi = Pi
cutover-harness-fake = Тестовый агент

# A skipped item 0.2's files don't name.
cutover-unreadable-item = Нечитаемый элемент

# Heading for confirming the suggested root folder.
cutover-root-title = Подтвердите корневую папку

# Why the folder needs confirmation.
cutover-root-detail = Подтвердите папку, которую использует Ensemblr 0.2. Если выбрать другую папку, версия 0.2 продолжит использовать прежнюю.

# Explains why the folder picker is unavailable.
cutover-environment-root = Эта папка задана переменной окружения.

# What Apply changes and what to close before continuing.
cutover-before-apply = Изменения начнутся после нажатия «Применить». Ensemblr не меняет базу данных 0.2 и файлы ваших рабочих пространств. Перед продолжением закройте Ensemblr 0.2.

# Explains which root Ensemblr uses after Apply.
cutover-root-after-apply = После применения плана Ensemblr будет использовать эту папку как корневую, даже если импортировать нечего.
cutover-fixed-root-recovery = Ensemblr не может использовать эту корневую папку. Измените задающую её переменную окружения и перезапустите Ensemblr и его демон.

# Confirms the proposed folder and checks it.
cutover-confirm-root = Подтвердить папку

# Opens the folder picker.
cutover-change-root = Выбрать другую папку

# Returns to the root selection step.
cutover-review-root = Изменить папку

# The proposed folder does not exist.
cutover-root-missing = Ensemblr не нашёл эту папку. Восстановите её перед подтверждением.

# The confirmed folder was replaced during Apply.
cutover-root-changed = Во время применения плана папка была заменена.

# Some evidence about the old installation could not be read.
cutover-evidence = Ensemblr не удалось проверить часть установки 0.2. Подтвердите папку, чтобы узнать, что можно добавить.

# Recovery when some of the requested changes may already be in place.
cutover-review-again = Некоторые изменения могли уже вступить в силу. Можно безопасно повторить проверку и просмотреть новый план.
cutover-root-interrupted = Некоторые изменения уже могли вступить в силу. Подтвердите папку и проверьте новый план. Перед продолжением закройте Ensemblr 0.2. Его база данных и файлы ваших рабочих пространств останутся нетронутыми.

# Opens the confirmation for turning off future offers.
cutover-decline = Больше не предлагать

# Heading of the permanent decline confirmation.
cutover-decline-title = Больше не предлагать эту проверку?

# Explains how to open the review manually after declining.
cutover-decline-detail = Её по-прежнему можно открыть командой «Перейти с Ensemblr 0.2…» в меню приложения или палитре команд.

# Turns off future offers.
cutover-decline-confirm = Больше не предлагать

# Closes the permanent decline confirmation.
cutover-cancel = Отмена

# Heading of the settings section.
cutover-settings = Настройки

# The same settings file is already in use.
cutover-settings-shared = Обе версии используют один файл настроек. Ваши настройки уже действуют.
cutover-settings-source = Файл настроек Ensemblr 0.2
cutover-settings-destination = Файл настроек этой версии

# Explains why imported executable settings need review.
cutover-settings-run-later = Импортированные скрипты, команды и исполняемые файлы по указанным путям могут запускаться позже. Проверьте значения перед применением.

# Heading for settings that will be imported.
cutover-settings-imported = Настройки для импорта

# Heading for settings already set in the destination.
cutover-settings-kept = Уже заданные настройки

# Heading for settings the plan will skip.
cutover-settings-skipped = Пропускаемые настройки

# A managed setting needs separate setup.
cutover-settings-managed = Управляемая настройка. Задайте её отдельно в этой версии.

# This version cannot use the value.
cutover-settings-invalid = Эта версия не поддерживает это значение.

# An existing setting conflicts with the proposed value.
cutover-settings-conflict = Конфликтует с действующей настройкой.

# Counts of Projects, Workspaces and resumable Sessions found.
cutover-found-summary = { $projects } { $projects ->
        [one] проект
        [few] проекта
       *[other] проектов
    } · { $workspaces } { $workspaces ->
        [one] рабочее пространство
        [few] рабочих пространства
       *[other] рабочих пространств
    } · { $sessions } { $sessions ->
        [one] возобновляемая сессия
        [few] возобновляемые сессии
       *[other] возобновляемых сессий
    }

# Counts by outcome before or after Apply.
cutover-outcome-summary = { $adopt } { $tense ->
        [applied] добавлено
       *[review] будет добавлено
    } · { $present } уже есть · { $skipped } осталось в 0.2 · { $omitted } не включено{ $unknown ->
        [0] { "" }
        [one] { " · " }{ $unknown } вид не включён, количество неизвестно
        [few] { " · " }{ $unknown } вида не включены, количество неизвестно
       *[other] { " · " }{ $unknown } видов не включены, количество неизвестно
    }

# Heading for settings imported by Apply.
cutover-settings-imported-done = Импортированные настройки

# Heading for settings skipped by Apply.
cutover-settings-skipped-done = Пропущенные настройки
