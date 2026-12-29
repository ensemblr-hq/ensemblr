## Every word about the Machines that run a Fleet's automations (ADR 0276, 0316): the Default Machine card of You → Automations, Runs on of Repository → Automations and their dialogs.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = Нужно обновление

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = Недоступна

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = Подключение

# The limit picker's first choice.
automation-machines-limit-as-set = Предел каждого подхвата

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = { $machine } недоступна.
automation-machines-held-connecting = Подключение к { $machine }.

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = Этого репозитория нет на { $machine }.

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } требует обновления.

# In "Copy settings to…".
automation-machines-copy-note = Какие автоматизации включены и какая система их выполняет, не меняется.

# The Fleet's card.
runs-on-title = Система по умолчанию

# Under it.
runs-on-body = Выполняет автоматизации всех репозиториев, у которых нет своей системы. Пока она выключена, они не выполняются.

# Over the repositories with a Machine of their own, under the default.
runs-on-except = Кроме

# One of them. $repository is its name, $machine the Machine that runs it.
runs-on-exception = { $repository } на { $machine }

# One of them whose own Machine left the Fleet, a button that opens its page. $repository is its name.
runs-on-exception-removed = { $repository }: выберите систему

# What a sentence calls the repositories without a git remote.
automation-machines-no-remote-repository = репозиторий без удалённого репозитория git

# While a Machine hasn't stopped work of another repository that takes the same issues. $machine is it.
runs-on-waiting-shared = Ждём, пока { $machine } остановит работу над задачами, общими с этим репозиторием.

# The same when it can't be reached.
runs-on-waiting-shared-unreachable = Ждём, пока { $machine } остановит работу над задачами, общими с этим репозиторием. Эта система недоступна.

# The same when it runs another Ensemblr version.
runs-on-waiting-shared-older = Ждём, пока { $machine } остановит работу над задачами, общими с этим репозиторием. Этой системе нужно обновление.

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
runs-on-give-up = Больше не ждать

# An alert about a member on another version. $machine is it.
runs-on-older = На { $machine } другая версия Ensemblr. До обновления она всё ещё может выполнять то, что на ней включили.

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
give-up-title = Больше не ждать { $machine }?

# Its body. $selected stops waiting for it.
give-up-body = Сделайте это, если она не вернётся. { $selected } больше не будет ждать её остановки.
give-up-body-alone = Сделайте это, если она не вернётся. Ваш Fleet больше не будет ждать её остановки.

# After it, a paragraph of its own: what a Machine that is still on does. $machine is it.
give-up-still-on = Если { $machine } где-то ещё включена, она может запускать автоматизации, пока снова не свяжется с вашим Fleet. Уже запущенное доработает до конца.

# Its button.
give-up-ok = Больше не ждать

# Members that can't be reached now. $machines are their names.
give-up-unreachable = Сейчас недоступны: { $machines }. Они узнают об этом позже. Пока не выбирайте на них другую систему.

# Added to the removal of the selected Machine.
give-up-remove-selected = Автоматизации остановятся, пока вы не выберете другую систему.

# Added to the removal of a Machine that repositories chose for themselves. $repositories are their names.
give-up-remove-repositories = Автоматизации репозиториев { $repositories } остановятся, пока вы не выберете для них другую систему.

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = Выполнять автоматизации на { $machine }?

# Its first sentence on a move. $machine runs them now.
choose-machine-move = { $count ->
        [one] { $machine } закончит уже начатую работу для { $repositories }. Остальные ваши репозитории останутся там, где они есть.
        [few] { $machine } закончат уже начатую работу для { $repositories }. Остальные ваши репозитории останутся там, где они есть.
        [many] { $machine } закончат уже начатую работу для { $repositories }. Остальные ваши репозитории останутся там, где они есть.
       *[other] { $machine } закончат уже начатую работу для { $repositories }. Остальные ваши репозитории останутся там, где они есть.
    }

# The title for repositories with a choice of their own. $repository is their names.
choose-machine-title-repository = Запускать автоматизации { $repository } на { $machine }?

# The title when they go by the default again. $machine runs the default.
choose-machine-title-follow = Запускать автоматизации { $repository } на системе по умолчанию, { $machine }?

# The first sentence when the repository keeps its Machine and stops following the default.
choose-machine-stays = Репозиторий { $repository } останется на { $machine }, когда изменится система по умолчанию.

# The first sentence when a repository follows the default on the Machine it has.
choose-machine-follows = С этого момента репозиторий { $repository } следует за системой по умолчанию.

# The first sentence for a repository that no Machine ran yet.
choose-machine-first-repository = После этого другие системы вашего Fleet не запускают автоматизации репозитория { $repository }.

# Under the default's choice: a repository that keeps its own Machine.
choose-machine-stays-own = Репозиторий { $repository } остаётся на { $machine }, своей системе.

# The same for a repository whose own Machine left the Fleet.
choose-machine-stays-removed = Автоматизации репозитория { $repository } не запустятся, пока вы не выберете для него другую систему.

# The chosen Machine has no clone of the repository.
choose-machine-not-cloned = { $count ->
        [one] Репозитория { $repository } нет на { $machine }, поэтому его автоматизации не запустятся, пока вы не создадите там пространство.
        [few] Этих репозиториев нет на { $machine }: { $repository }. Их автоматизации не запустятся, пока вы не создадите там пространство для каждого.
        [many] Этих репозиториев нет на { $machine }: { $repository }. Их автоматизации не запустятся, пока вы не создадите там пространство для каждого.
       *[other] Этих репозиториев нет на { $machine }: { $repository }. Их автоматизации не запустятся, пока вы не создадите там пространство для каждого.
    }

# The chosen Machine has the repository, which declares nothing.
choose-machine-empty-repository = Репозиторий { $repository } пока не объявляет автоматизаций на { $machine }.

# Why the choice is refused. $first and $second are repositories. $source is the kind of what they share and $name its name.
choose-machine-shared = { $source ->
        [linear-team] { $first } и { $second } берут задачи из одной команды Linear, { $name }. Они должны выполняться на одной системе.
        [linear-project] { $first } и { $second } берут задачи из одного проекта Linear, { $name }. Они должны выполняться на одной системе.
        [kaneo] { $first } и { $second } берут задачи из одного проекта Kaneo, { $name }. Они должны выполняться на одной системе.
       *[forge] { $first } и { $second } оба берут задачи из { $name }. Они должны выполняться на одной системе.
    }

# The other ways out. Issues is the Repository page of that name.
choose-machine-shared-fix = Выберите { $machine } и для { $second } или измените связи этого репозитория в «Задачах».

# The button that moves the repositories that share issues together. $count is how many they are.
choose-machine-run-together = { $count ->
        [2] Запускать оба на { $machine }
        [one] Запускать все на { $machine }
        [few] Запускать все на { $machine }
        [many] Запускать все на { $machine }
       *[other] Запускать все на { $machine }
    }

# The button that opens a repository's Issues page.
choose-machine-issues-of = Задачи: { $repository }

# Its first sentence on a first choice.
choose-machine-first = После этого другие системы вашего Fleet не выполняют автоматизации.

# Over the list of automations.
choose-machine-turn-on = Включить там

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = Задачи с отметкой { $marker }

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
# When the default or a repository's Machine changed under the dialog.
choose-machine-stale = Место выполнения автоматизаций изменилось после того, как вы открыли это окно, поэтому больше ничего не изменено. Закройте его и выберите снова.
# After a refusal, when some switches were turned before it. $names are automations.
choose-machine-switched = На { $machine } уже изменены эти переключатели: { $names }.
choose-machine-move-default = { $count ->
        [one] { $machine } закончит уже начатую работу.
        [few] { $machine } закончат уже начатую работу.
        [many] { $machine } закончат уже начатую работу.
       *[other] { $machine } закончат уже начатую работу.
    }
choose-machine-moves = { $count ->
        [one] Переедет репозиторий { $repositories }.
        [few] Переедут репозитории: { $repositories }.
        [many] Переедут репозитории: { $repositories }.
       *[other] Переедут репозитории: { $repositories }.
    }
