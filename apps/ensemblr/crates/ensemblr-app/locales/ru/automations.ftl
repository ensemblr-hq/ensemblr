## Every word of a Project's automations (ADR 0250): the section's rows, their refusals and the lines that name an automation elsewhere.

# The Automations section's title.
automations-title = Автоматизации

# What the section is for, under its title.

# The Project declares no automation.

# The automations are on their way.
automations-loading = Чтение автоматизаций…

# An automation that has no run to show yet.
automations-never-ran = Ещё не запускалась

# An automation's command changed while the section was open. $name is the automation.
automations-notice-changed = { $name } изменилась, пока страница была открыта. Показано, что она выполняет теперь; проверьте, прежде чем включать.

# The Project's automation checkout couldn't be updated. $reason is the daemon's reason.
automations-fetch-error = Не удалось получить последние настройки из удалённого репозитория git: { $reason }. Пока это не удастся, ничего нового не запустится. В строках показана последняя прочитанная версия.

# How often an automation fires. $every is a span such as 15m.
automations-every = Каждые { $every }

# How long a run may take before it is stopped. $timeout is a span such as 1h.
automations-timeout = Останавливается через { $timeout }

# State chip: the automation is off.

# State chip: the automation is on.

# State chip: the declared command is not the one that was turned on.

# State chip: the latest run failed.

# Why a changed automation does not run.

# When the next run is due. $span is the time from now, such as 12m.

# A run's outcome: waiting in the Compute queue.
automations-outcome-queued = В очереди

# A run's outcome: running now.
automations-outcome-running = Выполняется

# A run's outcome: it succeeded.
automations-outcome-succeeded = Успешно

# A run's outcome: it failed.
automations-outcome-failed = Сбой

# A run's outcome: it ran out of time.
automations-outcome-timed-out = Время вышло

# A run's outcome: it was cancelled.
automations-outcome-cancelled = Отменён

# A run's outcome: the checkout couldn't be fetched, so nothing ran.
automations-outcome-fetch-failed = Не удалось получить код

# The latest run. $outcome is its outcome, $span how long ago, such as 3h.
automations-last-run = { $outcome } { $span } назад

# The latest run, with the code its command exited with. $outcome, $span, $code.
automations-last-run-exit = { $outcome } { $span } назад · код { $code }

# The switch's label and tooltip. $name is the automation.
automations-switch = Запускать { $name } с её интервалом

# Opens the latest run's log.

# Runs an automation now.
automations-run-now = Запустить сейчас

# Run now's tooltip while it can run.

# Run now's tooltip while the automation is off.

# Run now's tooltip while the command changed.

# Run now's tooltip while a run holds the Project.
automations-run-now-busy = Проект занят запуском. Дождитесь его конца.

# The log is on its way.
automations-log-loading = Чтение журнала…

# The run wrote nothing.
automations-log-empty = Запуск ничего не записал.

# Only the end of the log is shown.
automations-log-truncated = Журнал обрезан: показан только его конец.

# Closes the log panel.
automations-log-close = Закрыть

# What a Session an automation's run started says of its start. $name is the automation.
automations-started-by = Запущено автоматизацией { $name }

# What a compute-queue job of an automation is for, in place of a Workspace's name.
automations-job-place = автоматизация { $project }/{ $automation }

# The title of a compute-queue job of an automation, in place of the label a Workspace job carries.
automations-job-title = автоматизация { $automation }

# The daemon refused: no such automation. $name.
automations-failure-unknown = Автоматизация { $name } не объявлена.

# The daemon refused: the automation checkout isn't ready. $reason.
automations-failure-no-checkout = Копия автоматизаций проекта не готова: { $reason }

# The daemon refused: the command changed since it was shown. $name.
automations-failure-command-changed = { $name } изменилась с тех пор, как её показали.
automations-failure-repository-unknown = Автоматизация { $name } не включена: не удаётся определить, какой репозиторий она будет читать. { $reason }

# The daemon refused: the automation is off. $name.
automations-failure-off = { $name } выключена. Сначала включите её.

# The daemon refused: the command changed since it was turned on. $name.
automations-failure-changed = То, что выполняет { $name }, изменилось с тех пор, как её включили. Включите снова.

# The daemon refused: a run holds the Project. $running is the automation that runs.
automations-failure-busy = Проект занят запуском { $running }. Дождитесь его конца.

# The daemon refused: no such run.
automations-failure-unknown-run = Такого запуска больше нет.

# The daemon refused: its store of automations failed.
automations-failure-store-failed = Ensemblr не смог прочитать или записать состояние автоматизаций.

# Run now's tooltip and refusal: another Machine runs automations. $machine is it.
automations-held-elsewhere = Выполняется только на { $machine }.
automations-held-repository-unreadable = На { $machine } не удаётся прочитать удалённый репозиторий git для этого репозитория. Проверьте клон там.
automations-held-unknown-work = На { $machine } всё ещё открыто пространство { $workspace }, созданное подхватом, и там нельзя прочитать, какие задачи оно держит. Заархивируйте это пространство или снова клонируйте его репозиторий, если его нет.

# The same, and a switch's tooltip: no Machine is chosen.
automations-held-none = Сначала выберите систему, которая выполняет автоматизации.

# Run now's tooltip and refusal: the selected Machine waits. $stopping are the names.
automations-held-waiting = Ждёт остановки { $stopping }.

# Run now's tooltip and refusal: the Machine hasn't asked its Fleet yet.
automations-held-asking = Сначала она спросит Fleet. Повторите чуть позже.

# Run now's tooltip and refusal: the Machine is leaving its Fleet.
automations-held-leaving = Эта система покидает свой Fleet.

# Run now's tooltip and refusal, the selected Machine's row and the Fleet's card: members don't admit it. $machine is the selected one, $machines the members.
automations-held-turned-away = { $machines }: подключение { $machine } там не принимают, поэтому автоматизации на { $machine } не запускаются. Проверьте там, не удалена ли система { $machine } из Fleet. Систему, которая больше не вернётся, можно удалить из Fleet.

# The daemon refused: the selection changed while the question was open.
automations-failure-selection-changed = Выбор тем временем изменился, поэтому ничего не сделано.

# The daemon refused: the key names no member.
automations-failure-not-a-member = Этой системы больше нет в вашем Fleet.

# Why nothing starts: $repository, on $machine, takes the same issues. $source is the kind of what they share and $name its name.
automations-held-shared = { $source ->
        [linear-team] Репозиторий { $repository } на { $machine } берёт задачи из той же команды Linear, { $name }. Оба должны выполняться на одной системе.
        [linear-project] Репозиторий { $repository } на { $machine } берёт задачи из того же проекта Linear, { $name }. Оба должны выполняться на одной системе.
        [kaneo] Репозиторий { $repository } на { $machine } берёт задачи из того же проекта Kaneo, { $name }. Оба должны выполняться на одной системе.
       *[forge] Репозиторий { $repository } на { $machine } тоже берёт задачи из { $name }. Оба должны выполняться на одной системе.
    }
