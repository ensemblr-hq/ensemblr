## Builder A's words (phase 11): the Plan and AFK toggles and their tooltips, the review bar, the Plan card, and the compute queue's panel.

# The Plan Mode toggle.
agent-modes-plan = Режим плана
# The AFK toggle.
# Same as English.
agent-modes-afk = AFK
# What Plan Mode does, in the toggle's tooltip (Ensemblr 0.2 ADR 0060: name the behaviour).
agent-modes-plan-does = Читает и планирует. Ничего не записывается, пока вы не одобрите.
# What AFK does.
agent-modes-afk-does = Работает, не спрашивая вас. Открывает pull request или запрос на слияние, но не делает merge.
# The review bar while a plan waits.
agent-modes-plan-ready-titled = План готов к проверке · { $title }
# Why the draft can't be sent while a plan waits, and what happens to it.
agent-modes-locked = Отправка ждёт вашего решения. Написанное уйдёт вместе с одобрением.
# The review bar while the user refines the plan.
agent-modes-refining = План дорабатывается; отправьте свои правки
# Opens the plan.
agent-modes-open-plan = Открыть план
# Open plan's tooltip.
agent-modes-open-plan-does = Показать весь план
# Approves the plan.
agent-modes-approve = Одобрить
# Approve's tooltip.
agent-modes-approve-does = Режим плана выключится, и агент выполнит план
# Asks for changes.
agent-modes-refine = Доработать
# Refine's tooltip.
agent-modes-refine-does = Напишите, что изменить; агент перепишет весь план
# Hands the plan to a new chat.
agent-modes-hand-off = Передать
# Hand off's tooltip.
agent-modes-hand-off-does = Новый чат в этом рабочем пространстве выполнит план
# Hand off on this chat's model.
agent-modes-same-model = Та же модель
# The Plan card's revision.
agent-modes-revision = Версия { $revision }
# Under a cut plan.
agent-modes-show-more = Развернуть
# Under an opened plan.
agent-modes-show-less = Свернуть
# The timeline's line for a decision on the plan. Case: approved.
agent-modes-decided-approved = Вы одобрили план
# The timeline's line for a decision on the plan. Case: refining.
agent-modes-decided-refining = Вы попросили изменить план
# The timeline's line for a decision on the plan. Case: handed-off.
agent-modes-decided-handed-off = Вы передали план новому чату
# The timeline's line for a decision on the plan. Case: dismissed.
agent-modes-decided-dismissed = Режим плана выключен; план отложен
# The compute queue's panel.
agent-modes-queue = Очередь вычислений
# The panel's count badge, as the screen reader says it.
agent-modes-jobs = { $count ->
        [one] { $count } задание
        [few] { $count } задания
        [many] { $count } заданий
       *[other] { $count } задания
    }
# A job that waits for a slot.
agent-modes-queued = В очереди №{ $position }
# Runs a queued job now, past the slots.
agent-modes-start-now = Запустить сейчас
# Cancels a job.
agent-modes-cancel = Отмена
# Opens a job's log.
agent-modes-open-log = Открыть лог
# A job's Workspace, `place`, on the Machine `machine` whose queue it is in, while the app has several Environments.
agent-modes-on-machine = { $place } · { $machine }
# Show Compute Queue with nothing in it.
agent-modes-queue-empty = Очередь вычислений пуста.
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-workspace = Это { $path } в его рабочем пространстве.
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-place = Это { $path } в «{ $place }».

# A mode toggle's tooltip while the mode is on: its name, then what it does.
agent-modes-toggle-tip-on = { $name }: включён. { $does }
# A mode toggle's tooltip while the mode is off: its name, then what it does.
agent-modes-toggle-tip-off = { $name }: выключен. { $does }

# The review bar while a plan waits and has no title.
agent-modes-plan-ready-untitled = План готов к проверке

# The job card the compute queue's rows open on hover.
# The job card's label for who queued the job.
agent-modes-card-queued-by = Поставил в очередь
# Who queued a job the user put in the queue themselves.
agent-modes-card-you = Вы
# The job card's label for when the job was queued.
agent-modes-card-queued = В очереди с
# The job card's label for the job's Workspace.
agent-modes-card-workspace = Рабочее пространство
# Who queued a job an automation started, in the job card's Queued by row.
agent-modes-card-automation = Автоматизация
# The job card's label for what an automation's job belongs to, which is no Workspace.
agent-modes-card-belongs-to = Принадлежит
# The job card's label for where the job runs: a Child worktree and a folder in it.
agent-modes-card-runs-in = Где выполняется
# The job card's label for the job's log file.
agent-modes-card-log = Лог
# The job card's label for the latest earlier run of the command.
agent-modes-card-last-run = Прошлый запуск
# The job card's label for what the job's processes use.
agent-modes-card-usage = Нагрузка
# When a job that runs was queued, `time`, and how long it waited for a slot, `waited`.
agent-modes-card-queued-waited = { $time } · ожидание { $waited }
# The folder `folder` a job runs in, inside the Child worktree `worktree`.
agent-modes-card-runs-in-both = { $worktree } › { $folder }
# The latest earlier run exited with 0 after `duration`, `ago` ago.
agent-modes-card-last-passed = Успех за { $duration } · { $ago }
# The latest earlier run exited with the code `code` after `duration`, `ago` ago.
agent-modes-card-last-failed = Сбой через { $duration } (код { $code }) · { $ago }
# The latest earlier run was ended by a signal after `duration`, `ago` ago.
agent-modes-card-last-signal = Остановлен сигналом через { $duration } · { $ago }
# The latest earlier run was cancelled after `duration`, `ago` ago.
agent-modes-card-last-cancelled = Отменён через { $duration } · { $ago }
# What a job's processes use: CPU, `cpu`, resident memory, `memory`, and how many processes there are.
agent-modes-card-usage-cpu = ЦП { $cpu } · { $memory } · { $processes ->
        [one] { $processes } процесс
        [few] { $processes } процесса
       *[other] { $processes } процессов
    }
# What a job's processes use before a CPU reading exists: resident memory, `memory`, and how many processes there are.
agent-modes-card-usage-idle = { $memory } · { $processes ->
        [one] { $processes } процесс
        [few] { $processes } процесса
       *[other] { $processes } процессов
    }
# A CPU share in whole percent of one core.
agent-modes-card-percent = { $percent } %
# The job card's status line for a running job: how long it has run, `elapsed`, of the typical duration, `typical`.
agent-modes-card-status-progress = { $elapsed } из { $typical }
# The job card's status line for a running job past the typical duration: how long it has run, `elapsed`, and by how much it is over, `over`.
agent-modes-card-status-over = { $elapsed } из { $typical } · на { $over } дольше
# The job card's status line for a queued job: its place in line, `position`, from 1, and how long it has waited, `waited`.
agent-modes-card-status-queued = № { $position } в очереди · ждёт { $waited }
# The job card's status line for a running job with no earlier run to measure against: how long it has run, `elapsed`.
agent-modes-card-status-running = Выполняется { $elapsed }
# The job card's status line for a queued job whose command ran before: place in line `position`, wait `waited`, and the typical duration `typical`.
agent-modes-card-status-queued-usually = № { $position } в очереди · ждёт { $waited } · обычно { $typical }
# The job card's history line when the command never ran before.
agent-modes-card-no-history = Прежних запусков нет
