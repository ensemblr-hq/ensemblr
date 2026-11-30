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
cutover-applying = Перенос проверенных элементов…

# Headline when the plan is ready.
cutover-ready = Готово к переносу

# Explains the ready plan.
cutover-ready-detail = Проверьте план перед применением. Если что-то изменится, сначала проверьте новый план.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Ensemblr 0.2 всё ещё работает

# Explains the blocked state.
cutover-blocked-detail = Закройте Ensemblr 0.2 и остановите его демон, затем повторите проверку.

# Headline when there is nothing to move.
cutover-empty = Переносить нечего

# Explains the empty state.
cutover-empty-detail = Чтобы завершить проверку этой папки, можно применить этот план.

# Headline when the scan failed.
cutover-failed = Ensemblr не удалось завершить проверку

# Headline after the plan ran.
cutover-applied = Переход завершён

# Headline when everything was already moved.
cutover-repeated = Новые проекты, рабочие пространства и сессии не добавлены.

# Button that scans again.
cutover-try-again = Проверить снова

# Why a ready plan can't run yet, beside its button.
cutover-only-release = Выполнить переход может только релизная сборка.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Ожидание демона Ensemblr.

# The place items move from; a product name.
# Same as English.
cutover-source = Ensemblr 0.2

# The place items move to: this Release build; a channel name.
# Same as English.
cutover-destination = Release

# Summary row label.
cutover-projects = Проекты

# Summary row label.
cutover-workspaces = Рабочие пространства

# Summary row label.
cutover-sessions = Возобновляемые сессии

# Summary row label: items left behind.
cutover-skipped = Остались в Ensemblr 0.2

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = Не переносится

# A row's verdict before a run: the item will be moved.
cutover-adopt = Будет перенесено

# A row's verdict once cutover ran.
cutover-adopted = Перенесено

# A row's verdict: the item is already here.
cutover-already-present = Уже есть

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = Перенесено: { $projects } { $projects ->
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

cutover-root-title = Подтвердите папку рабочих пространств

cutover-root-detail = Подтвердите папку, которую использует Ensemblr 0.2. Если выбрать другую папку, версия 0.2 продолжит использовать прежнюю.

cutover-environment-root = Эта папка задана переменной окружения.

cutover-before-apply = Изменения начнутся после нажатия «Применить». Ensemblr не меняет базу данных 0.2 и файлы ваших рабочих пространств. Перед продолжением закройте версию 0.2 и остановите её демон.

cutover-linux-settings = В Linux обе версии Ensemblr используют общий файл настроек.

cutover-confirm-root = Подтвердить папку

cutover-change-root = Выбрать другую папку

cutover-review-root = Изменить папку

cutover-root-missing = Ensemblr не нашёл эту папку. Восстановите её перед подтверждением.

cutover-root-changed = Во время применения плана папка была заменена. Подтвердите её заново и проверьте новый план.

cutover-evidence = Ensemblr не удалось проверить часть установки 0.2. Подтвердите папку, чтобы узнать, что можно перенести.

cutover-review-again = Некоторые изменения могли уже вступить в силу. Можно безопасно повторить проверку и просмотреть новый план.

cutover-decline = Больше не предлагать

cutover-decline-title = Больше не предлагать эту проверку?

cutover-decline-detail = Её по-прежнему можно открыть командой «Перейти с Ensemblr 0.2…» в меню приложения или палитре команд.

cutover-decline-confirm = Больше не предлагать

cutover-cancel = Отмена

cutover-settings = Настройки

cutover-settings-shared = Ваши прежние настройки уже действуют.

cutover-settings-run-later = Импортированные скрипты, команды и исполняемые файлы по указанным путям могут запускаться позже. Проверьте значения перед применением.

cutover-settings-imported = Настройки для импорта

cutover-settings-kept = Уже заданные настройки

cutover-settings-skipped = Пропускаемые настройки

cutover-settings-managed = Управляемая настройка. Задайте её отдельно в этой версии.

cutover-settings-invalid = Эта версия не поддерживает это значение.

cutover-settings-conflict = Конфликтует с действующей настройкой.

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

cutover-outcome-summary = { $adopt } { $tense ->
        [applied] перенесено
       *[review] будет перенесено
    } · { $present } уже есть · { $skipped } осталось в 0.2 · { $omitted } не переносится{ $unknown ->
        [0] { "" }
        [one] { " · " }{ $unknown } вид не переносится, количество неизвестно
        [few] { " · " }{ $unknown } вида не переносятся, количество неизвестно
       *[other] { " · " }{ $unknown } видов не переносятся, количество неизвестно
    }

cutover-settings-imported-done = Импортированные настройки

cutover-settings-skipped-done = Пропущенные настройки
