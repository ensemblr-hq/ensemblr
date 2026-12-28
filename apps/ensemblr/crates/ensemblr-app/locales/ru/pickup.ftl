## Issue pickup in Repository → Scripts (ADR 0275): its rows, its Add and Edit dialog, the ready marker's menu and a run's record. Tracker names, branches, Workspace names, spans and file names stay as written.

# The section's title.
pickup-title = Подхват задач
# What the section is for.
pickup-intro = Запускает агентов для готовых задач.
pickup-empty = Этот проект не подхватывает задачи.
pickup-loading = Чтение правил подхвата…
# Button that opens the dialog for a new pickup.
pickup-add = Добавить подхват
pickup-edit = Изменить
# Menu item of a row.
pickup-remove = Удалить…
# Menu item on a pickup the Workspace removes: puts the block back.
pickup-keep = Оставить
# Button that opens the menu of statuses and labels.
pickup-choose = Выбрать
# Tooltip of a row's ⋯ button.
pickup-more = Ещё
# A refused write: somebody else changed settings.toml meanwhile.
pickup-file-changed = Файл изменился после чтения, поэтому ничего не сохранено. Повторите изменение.
pickup-file-unwritable = Ничего не сохранено. При записи часть settings.toml пропала бы, поэтому измените файл вручную.

# The card of teams and projects whose issues are picked up.
pickup-scope-title = Задачи из
pickup-scope-linear-teams = Команды Linear
pickup-scope-linear-teams-hint = Также определяет, какие задачи Linear показывает здесь бэклог.
pickup-scope-linear-teams-all = Все команды этих проектов
pickup-scope-linear-projects = Проекты Linear
pickup-scope-linear-projects-all = Все проекты этих команд
pickup-scope-kaneo-projects = Проекты Kaneo
# A list of teams or projects with nothing in it. $tracker is Linear or Kaneo.
pickup-scope-none = Нет: задачи из { $tracker } не подхватываются
pickup-scope-add-team = Добавить команду
pickup-scope-add-linear-project = Добавить проект Linear
pickup-scope-add-kaneo-project = Добавить проект Kaneo
# Tooltip of a chip's × button. $name is the team or project.
pickup-scope-remove-tip = Удалить { $name }
# Under a list that the Workspace changes. $entries is the list on the base branch.
pickup-scope-merged = На базовой ветке: { $entries }
pickup-scope-merged-none = На базовой ветке: нет
# Under a list of the file that isn't used, because the user picked links for the tracker in Repository → Issues. $tracker is Linear or Kaneo.
pickup-scope-picked = Не используется: вместо этого действует выбор для { $tracker } в разделе «{ settings-pane-issues }».
pickup-scope-from-app = Выбрано в разделе «{ settings-pane-issues }».
# Tooltip of a chip no connected account knows.
pickup-scope-unknown = Ни одному подключённому аккаунту этот элемент не известен.
pickup-scope-repository = Репозиторий

# Before the ready status or label of a row, which follows it.
pickup-row-marked = Задачи с отметкой
# $active is how many picked-up Sessions are at work, $limit how many are allowed.
pickup-row-at-work = В работе { $active } из { $limit }
# $limit is the most Sessions at once, 1 to 10.
pickup-row-at-most = Не более { $limit } одновременно
pickup-row-batched = Одна сессия на все готовые задачи
pickup-row-unbatched = Отдельная сессия на каждую задачу
# $ago is a span such as 4m. $started and $left are counts of issues.
pickup-row-latest = Последний запуск { $ago } назад: начато { $started }, пропущено { $left }
# $ago is a span such as 4m.
pickup-row-latest-none = Последний запуск { $ago } назад: готовых задач не было
pickup-row-latest-checked = Последний запуск { $ago } назад: проверка перед архивацией
pickup-row-changed = Статус или промпт изменился после включения. Проверьте и включите снова.
# Under a pickup that is off because what is picked under Repository → Issues is no longer what it was when the user turned it on.
pickup-row-links-changed = Выбор в разделе «{ settings-pane-issues }» изменился после включения. Проверьте его и включите снова.
pickup-repository-changed = При включении задачи брались из { $approved }. Теперь они берутся из { $now }. Включите снова, чтобы использовать его.
pickup-repository-gone = При включении задачи брались из { $approved }. Теперь ни один репозиторий не читается. Включите снова.
pickup-repository-new = При включении ни один репозиторий не читался. Теперь задачи берутся из { $now }. Включите снова, чтобы использовать его.
pickup-row-not-merged = Merge не выполнен
# Over the keys the Workspace changes. $branch is the Workspace's branch.
pickup-row-after-merge = После merge ветки { $branch }:
# A pickup the Workspace removes. $branch is its branch.
pickup-row-removed = Ветка { $branch } удаляет это правило. До её merge оно продолжает работать.
# Tooltip of the switch of a pickup that isn't merged.
pickup-row-switch-not-merged = Сначала выполните merge: работает только то, что есть на базовой ветке.

pickup-skip-linear = Задачи Linear не подхватываются: укажите хотя бы одну команду или один проект.
pickup-skip-kaneo = Задачи Kaneo не подхватываются: укажите хотя бы один проект.
# $tracker is Linear or Kaneo. The pick made in Repository → Issues is damaged on that Machine.
pickup-skip-links-unreadable = Задачи из { $tracker } не подхватываются: не удаётся прочитать выбор в разделе «{ settings-pane-issues }».
# $key is a Linear team's key.
pickup-skip-team-ambiguous = Ключ { $key } используется командами в нескольких организациях Linear, поэтому пропущен. Выберите нужную команду из списка.
# $key is a Kaneo project's key.
pickup-skip-project-ambiguous = Ключ { $key } используется проектами в нескольких организациях Kaneo, поэтому пропущен. Выберите нужный проект из списка.
pickup-forge-unknown = Не удалось определить forge репозитория. Если вы используете только Linear или Kaneo, задайте git.forge = "none".
pickup-skip-unknown-link = Ни в одной подключённой учётной записи { $tracker } нет { $name }, поэтому задачи оттуда не подхватываются.
pickup-skip-unknown-marker = Метки или открытого статуса с названием { $marker } нет ({ $trackers }), поэтому готовых задач нет.

pickup-form-add-title = Добавить подхват задач
# $name is the pickup.
pickup-form-edit-title = Изменить { $name }
pickup-form-name = Имя
pickup-form-status = Статус готовности
pickup-form-label = Метка готовности
pickup-form-status-or-label = Статус или метка готовности
pickup-form-prompt = Промпт
pickup-form-prompt-hint = Ссылка на задачу добавляется после него.
# Field label: how often it looks for issues.
pickup-form-every = Каждые
# Field label: the most Sessions at once.
pickup-form-at-most = Не более
# After the At most field.
pickup-form-at-most-unit = задач одновременно
pickup-form-at-most-unit-batched = сессий одновременно
pickup-form-batch = Брать готовые задачи вместе
pickup-form-batch-help = Одна сессия берёт все готовые задачи, не более { $count } за раз.
# $workspace is the Workspace whose settings.toml is written.
pickup-form-saved-in = Сохраняется в { $workspace }. Применяется после merge этой ветки.
pickup-form-turns-off = После merge отключается, пока вы не включите снова.
pickup-form-stale = Файл изменился после открытия этого окна. Закройте его и откройте снова.
pickup-form-add = Добавить
pickup-form-save = Сохранить
pickup-form-saving = Сохранение…

pickup-problem-name = Используйте буквы, цифры и дефисы, не более 64 символов.
pickup-problem-name-taken = У другой автоматизации уже есть это имя.
pickup-problem-marker = Введите статус или метку.
pickup-problem-prompt = Введите промпт.
pickup-problem-goal = Промпт не может быть командой /goal. Цель задаёте только вы.
pickup-problem-every = Введите целое число и s, m или h, например 15m.
pickup-problem-every-short = Минимальный интервал — 1m.
pickup-problem-at-most = Введите число от 1 до 10.

# A group of the ready marker's menu. $forge is GitHub or GitLab.
pickup-choices-labels = Метки { $forge }
pickup-choices-reading = Чтение статусов…
pickup-choices-reading-labels = Чтение меток…
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-choices-failed = Сейчас не удаётся прочитать { $tracker }. Имя всё равно можно ввести вручную.
pickup-choices-no-team = Сначала укажите команду.
pickup-choices-no-project = Сначала укажите проект.
# $tracker is Linear or Kaneo. Every link was removed under Repository → Issues, which counts instead of the file.
pickup-choices-none-picked = Задачи из { $tracker } не подхватываются: в разделе «{ settings-pane-issues }» ничего не выбрано.
pickup-choices-no-status = В { $tracker } нет открытого статуса с таким именем.
pickup-choices-no-label = В { $tracker } нет метки с таким именем.
# $teams is a list of team or project keys.
pickup-choices-partly = Есть не во всех командах: отсутствует в { $teams }.
pickup-choices-partly-projects = Есть не во всех проектах: отсутствует в { $projects }.

pickup-remove-title = Удалить { $name }?
# $workspace is the Workspace whose settings.toml is written.
pickup-remove-body = Будет удалено из settings.toml рабочего пространства { $workspace }. Подхват работает до merge этой ветки.
pickup-remove-body-unmerged = Будет удалено из settings.toml рабочего пространства { $workspace }.
pickup-remove-ok = Удалить

pickup-run-show = Показать запуск
# $name is the pickup.
pickup-run-title = Последний запуск { $name }
pickup-run-started = Начато
pickup-run-left-out = Пропущено
# A reason issues were left out; their identifiers follow it.
pickup-run-taken = Уже есть рабочее пространство
pickup-run-over-limit = Превышен лимит
# $reason says why.
pickup-run-not-created = Рабочее пространство не создано: { $reason }
pickup-run-interrupted = Остановлено до запуска
# After the first identifiers of a long list.
pickup-run-more = и ещё { $count }
pickup-run-more-left-out = { $count ->
        [one] Пропущена ещё { $count } задача.
        [few] Пропущены ещё { $count } задачи.
        [many] Пропущено ещё { $count } задач.
       *[other] Пропущено ещё { $count } задачи.
    }
pickup-run-none-ready = Готовых задач не было.
pickup-run-archive-check = Проверено, можно ли архивировать завершённые рабочие пространства. Новые задачи ждут следующего интервала.
pickup-run-looking = Поиск готовых задач…
# After an issue whose agent never started. $reason says why.
pickup-run-not-started = Агент не запустился: { $reason }
pickup-run-starting = Запуск агента…
# Where an issue's Workspace name would be once it is gone.
pickup-run-gone = Рабочее пространство удалено
pickup-run-archived = { $workspace } (в архиве)
pickup-run-not-connected = Там не выполнен вход в { $tracker }.
pickup-run-truncated = В { $tracker } больше задач, чем читается за один запуск.
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-run-unread = Не удалось прочитать { $tracker }.
# $tool is gh or glab.
pickup-run-unread-missing = Не удалось прочитать { $tracker }: { $tool } не установлен.
pickup-run-unread-signed-out = Не удалось прочитать { $tracker }: вход в { $tool } не выполнен.
pickup-run-unread-limited = Не удалось прочитать { $tracker }: сервис ограничивает запросы.