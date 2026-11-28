## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = Переход с Ensemblr 0.2

# Closes the review.
cutover-close = Закрыть

# Copies the review as a text report.
cutover-copy-report = Копировать отчёт

# Button that runs the reviewed plan.
cutover-run = Выполнить переход

# Leaves a review with nothing left to run.
cutover-done = Готово

# Shown while the old installation is scanned.
cutover-scanning = Проверка существующей установки…

# Shown while the plan runs.
cutover-applying = Перенос проверенных элементов…

# Headline when the plan is ready.
cutover-ready = Готово к переносу

# Explains the ready plan.
cutover-ready-detail = Проверьте все элементы ниже. «Выполнить переход» применит именно этот план. Если источник изменится, Ensemblr остановится до записи.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Завершите Ensemblr 0.2, прежде чем продолжить.

# Explains the blocked state.
cutover-blocked-detail = Ensemblr проверит ещё раз, когда прежнее приложение и его демон остановятся.

# Headline when there is nothing to move.
cutover-empty = Переносить нечего

# Explains the empty state.
cutover-empty-detail = В папках Ensemblr 0.2 не найдено проектов, рабочих пространств и сессий, которые можно возобновить.

# Headline when the scan failed.
cutover-failed = Ensemblr не смог проверить существующую установку.

# Headline after the plan ran.
cutover-applied = Переход завершён

# Headline when everything was already moved.
cutover-repeated = Всё уже на месте

# Button that scans again.
cutover-try-again = Проверить снова

# Why a ready plan can't run yet, beside its button.
cutover-only-release = Выполнить переход может только релизная сборка.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Ожидание демона Ensemblr.

# How to go back to Ensemblr 0.2 after cutover.
cutover-rollback = Файлы Ensemblr 0.2 остались на месте. Чтобы вернуться, завершите этот Ensemblr и снова откройте 0.2.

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

# The summary's labels, read after their number: "3 will move".
cutover-already-present-count = уже есть

cutover-skipped-count = осталось в 0.2

# The summary's two rows: what the scan found, and what happens to it.
cutover-found = Найдено

cutover-outcome = Итог

cutover-not-migrated-count = не переносится

# The summary's label for moved items, after a run: "3 moved".
cutover-adopt-count-moved = перенесено

# The summary's label for items that will move, before a run: "3 will move".
cutover-adopt-count-will = будет перенесено

# The noun after a number of Projects in the summary; singular.
cutover-project-one = проект

# The noun after a number of Projects in the summary; plural.
cutover-project-other = проектов

# The noun after a number of Workspaces in the summary; singular.
cutover-workspace-one = рабочее пространство

# The noun after a number of Workspaces in the summary; plural.
cutover-workspace-other = рабочих пространств

# The noun after a number of resumable Sessions in the summary; singular.
cutover-session-one = возобновляемая сессия

# The noun after a number of resumable Sessions in the summary; plural.
cutover-session-other = возобновляемых сессий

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

# One kind of data not moved, whose count Ensemblr 0.2 never kept; singular. Shown after a number of kinds.
cutover-not-counted-one = ещё один вид не переносится, количество неизвестно

# The same, plural.
cutover-not-counted-other = ещё видов не переносится, количество неизвестно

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
