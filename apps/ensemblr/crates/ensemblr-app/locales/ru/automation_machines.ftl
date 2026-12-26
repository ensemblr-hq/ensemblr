## Every word about the one Machine that runs a Fleet's automations (ADR 0276): Repository → Scripts, Settings → Environments, the dialogs and the notices.

# The section of Repository → Scripts.
automation-machines-title = Где выполняются автоматизации

# Opens the Fleet section of Settings.
automation-machines-change = Изменить

# Opens the Fleet section while no Machine is chosen.
automation-machines-choose = Выбрать систему

# Over the rows. $machine is the selected Machine.
automation-machines-line-runs = Автоматизации всех репозиториев выполняются на { $machine }.

# Over the rows while the selected Machine waits. $machine is that one, $stopping the names it waits for, $count how many.
automation-machines-line-moving = { $count ->
    [one] Автоматизации перейдут на { $machine }, когда остановится { $stopping }. Начатая там работа выполнится до конца.
   *[other] Автоматизации перейдут на { $machine }, когда остановятся { $stopping }. Начатая там работа выполнится до конца.
}

# Over the rows while nothing is chosen.
automation-machines-line-none = Система не выбрана, поэтому ни одна автоматизация не выполняется.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = Нужно обновление

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = Недоступна

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = Подключение

# A row's pill: the selected Machine lacks the repository.
automation-machines-state-no-repository = Нет репозитория

# A row's pill: the Machine finishes its work before another takes over.
automation-machines-state-stopping = Останавливается

# A row's pill: the selected Machine waits for another to stop.
automation-machines-state-waiting = Ожидает

# A row's pill: the selected Machine hasn't asked its Fleet yet.
automation-machines-state-checking = Проверяет

# Under a row of another version.
automation-machines-note-older = До обновления она всё ещё может выполнять то, что на ней включили.

# Under the selected Machine's row while it can't be reached.
automation-machines-note-nothing-runs = Пока она не вернётся, ничего не выполняется.

# Under an unreachable Machine that hasn't stopped. $machine is the selected one.
automation-machines-note-waits = { $machine } ждёт её.

# Under the selected Machine's row when it lacks the repository.
automation-machines-note-no-repository = Этого репозитория на ней нет. Создайте там рабочее пространство, чтобы клонировать его.

# Under a row that is stopping. $machine takes over.
automation-machines-note-stopping = Нового она не запускает. { $machine } возьмёт всё на себя, когда её работа закончится.

# Under the selected Machine's row while it waits. $stopping are the names.
automation-machines-note-waiting = Ждёт остановки { $stopping }.

# Under the selected Machine's row just after it started or woke.
automation-machines-note-checking = Сначала она спросит Fleet, потом начнёт.

# Under a Machine reached over SSH only.
automation-machines-outside = Вне вашего Fleet: она выполняет то, что на ней включено, какую бы систему вы ни выбрали.

# Over the pane of a Machine outside the Fleet. $machine is it, $selected the selected Machine.
automation-machines-outside-selected = { $machine } не в вашем Fleet и поэтому может выполнять те же автоматизации, что и { $selected }.

# The same while nothing is selected. $machine is it.
automation-machines-outside-alone = { $machine } не в вашем Fleet и поэтому сама выполняет то, что вы включите здесь.

# A Machine lacks a tracker account. $tracker is Linear or Kaneo.
automation-machines-lacks-tracker = Там не выполнен вход в { $tracker }. Подключите его в Настройках, раздел «Интеграции».

# A Machine lacks a forge sign-in. $forge is GitHub or GitLab; the command follows.
automation-machines-lacks-forge = Чтобы брать задачи, нужен вход в { $forge }.

# The label of a Machine's limit picker.
automation-machines-limit-label = Одновременно

# The limit picker's first choice.
automation-machines-limit-as-set = Как задано

# What the first choice means.
automation-machines-limit-as-set-detail = Как указано в каждом репозитории

# Under the rows.
automation-machines-limit-hint = Одновременно: над сколькими задачами одного репозитория работает система. Действует для всех репозиториев на ней и не меняет файлы.

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = { $machine } недоступна.
automation-machines-held-connecting = Подключение к { $machine }.

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = Этого репозитория нет на { $machine }.

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } требует обновления.

# The notice shown once after the upgrade.
automation-machines-notice = Ваши автоматизации остановлены: теперь Fleet выполняет их на одной системе.

# The notice's button.
automation-machines-notice-button = Выбрать систему

# In "Copy settings to…".
automation-machines-copy-note = Какие автоматизации включены и какая система их выполняет, не меняется.

# The Fleet's card.
runs-on-title = Автоматизации выполняются на

# Under it.
runs-on-body = Только эта система выполняет автоматизации и берёт задачи всех репозиториев. Пока она выключена, ничего не выполняется.

# The picker while nothing is chosen.
runs-on-choose = Выбрать систему

# An alert while automations were on and nothing is chosen.
runs-on-stopped = Ваши автоматизации остановлены. Выберите систему, которая будет их выполнять.

# An alert while a reachable Machine hasn't stopped. $machine is it.
runs-on-waiting = Ждём остановки { $machine }. Начатая там работа выполнится до конца.

# The same when it can't be reached.
runs-on-waiting-unreachable = Ждём остановки { $machine }. Она недоступна.
runs-on-waiting-older = Ждём остановки { $machine }. Ей нужно обновление.

# Stops waiting for an unreachable Machine.
runs-on-give-up = Она не вернётся

# An alert about a member on another version. $machine is it.
runs-on-older = На { $machine } другая версия Ensemblr, и она всё ещё может выполнять то, что на ней включили. Правило начнёт действовать после обновления.

# Opens the four limits.
runs-on-limits = Ограничения этого выбора

# A limit of the one-Machine rule.
runs-on-limit-removed = Система, которую вы удалили или перестали ждать, продолжает запускать новые прогоны, пока не узнает об этом. Уже запущенное доработает до конца.

# A limit of the one-Machine rule.
runs-on-limit-apart = Системы, ещё не встречавшиеся друг с другом, работают сами по себе и при встрече заканчивают начатое. Два выбора, сделанные на системах без связи друг с другом, могут действовать оба, пока те не встретятся.

# A limit of the one-Machine rule.
runs-on-limit-again = После переноса снова готовая задача или сессия, возобновлённая на прежней системе, могут привести ко второму запуску.

# A limit of the one-Machine rule.
runs-on-limit-backup = Система, восстановленная из старой резервной копии, может считать себя выбранной, пока не свяжется с Fleet.

# The question's title. $machine is the one given up on.
give-up-title = { $machine } не вернётся?

# Its body. $selected stops waiting for $machine.
give-up-body = { $selected } перестанет её ждать. Если { $machine } где-то ещё включена, она тоже может запускать автоматизации, пока снова не свяжется с вашим Fleet. Уже запущенное доработает до конца.
give-up-body-alone = Ваш Fleet перестанет её ждать. Если { $machine } где-то ещё включена, она тоже может запускать автоматизации, пока снова не свяжется с вашим Fleet. Уже запущенное доработает до конца.

# Its button.
give-up-ok = Больше не ждать

# Members that can't be reached now. $machines are their names.
give-up-unreachable = Сейчас недоступны: { $machines }. Они узнают об этом позже. Пока не выбирайте на них другую систему.

# Added to the removal of the selected Machine. $machine is it.
give-up-remove-selected = Автоматизации выполняются на ней и остановятся, пока вы не выберете другую систему. Если { $machine } где-то ещё включена, она может запускать их, пока снова не свяжется с вашим Fleet. Уже запущенное доработает до конца.

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = Выполнять автоматизации на { $machine }?

# Its first sentence on a move. $machine runs them now.
choose-machine-move = Сначала остановится { $machine }. Начатая там работа выполнится до конца.

# Its first sentence on a first choice.
choose-machine-first = После этого другие системы вашего Fleet не выполняют автоматизации.

# Over the list of automations.
choose-machine-turn-on = Включить там

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = Задачи с отметкой { $marker }

# Repositories the chosen Machine doesn't have. $machine is it, $repositories their names.
choose-machine-missing = Нет на { $machine }: { $repositories }

# The button. $machine is the one chosen.
choose-machine-ok = Выполнять на { $machine }

# The button while it works.
choose-machine-working = Включаем…

# While the automations are read. $machine is the one chosen.
choose-machine-reading = Читаем, что может выполнять { $machine }…

# The Machine declares none. $machine is it.
choose-machine-empty = Ни один репозиторий на { $machine } пока не объявляет автоматизаций.

# The automations couldn't be read. $machine is it.
choose-machine-failed = Не удалось прочитать автоматизации на { $machine }.
choose-machine-selected-unread = Не удалось прочитать, что сейчас выполняется на { $machine }.

# An automation changed while the dialog was open. $name is the automation.
choose-machine-changed = { $name } изменилась, пока окно было открыто. Проверьте её ещё раз.
