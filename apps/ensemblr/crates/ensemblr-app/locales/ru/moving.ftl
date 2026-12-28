## Words for moving a Workspace to another Environment (phase 19, part C4): the dialog, the progress on a row or card, History's moved-away row, the banner of a Move that waits, and what each refusal says.

# The menu's and palette's label.
moving-move-to = Перенести в…
# The dialog's title.
moving-title = Перенос: { $workspace }
# What a Move does, under the title.
moving-body = Файлы, неотправленные коммиты и сессии переносятся вместе с ним. После переноса эта копия останется здесь в архиве.
# Above the list of Environments.
moving-move-target = Перенести в
# A greyed row's second line.
moving-unreachable = Сейчас недоступно
# While the check runs.
moving-checking = Проверяем в обеих системах, что можно перенести в { $machine }…
# The check itself failed.
moving-check-failed = Не удалось проверить это рабочее пространство.
# What stays behind.
moving-stays = Открытые терминалы закроются. Файлы, которые git игнорирует, не переносятся и удаляются на этом компьютере, кроме .context, который переносится, и тех, что подпадают под «Файлы для копирования»: они останутся здесь в архиве.
# The confirm button.
moving-confirm = Перенести в { $machine }
# The confirm button before a target is checked.
moving-confirm-plain = Перенести
# Over a list of what is running.
moving-busy-title = Сначала дождитесь завершения:
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-turn = В { $session } идёт ход.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-queued = { $count ->
        [one] В { $session } ждёт { $count } сообщение.
        [few] В { $session } ждут { $count } сообщения.
        [many] В { $session } ждут { $count } сообщений.
       *[other] В { $session } ждут { $count } сообщения.
    }
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-run-script = Выполняется скрипт «{ $name }».
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it. Case: setup.
moving-busy-setup = Выполняется скрипт настройки.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-job = «{ $label }» ждёт в очереди вычислений.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-signed-in = В { $name } не выполнен вход в системе { $machine }, поэтому его сессии пока не могут там продолжиться.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-installed = { $name } не установлен в системе { $machine }, поэтому его сессии пока не могут там продолжиться.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-no-models = В { $name } нет доступной вам модели в системе { $machine }, поэтому его сессии пока не могут там продолжиться.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-unsupported = { $name } не работает в системе { $machine }, поэтому его сессии пока не могут там продолжиться.
# How much moves.
moving-size = Будет перенесено около { $size }.
# The Move is over what one carries, and what is largest.
moving-too-large-part = { $name } ({ $size })
# The Move is over what one carries, and what is largest.
moving-too-large = Это рабочее пространство занимает { $size }, что больше допустимых при переносе { $limit }.
# The Move is over what one carries, and what is largest.
moving-too-large-parts = Это рабочее пространство занимает { $size }, что больше допустимых при переносе { $limit }. Самое большое: { $parts }. Очистите это и повторите.
# The Project has no remote.
moving-no-remote = У этого проекта нет удалённого репозитория, поэтому его нельзя клонировать в системе { $machine }.
# A Move's step, on a row or card, after "Moving to {machine}".
moving-checking-step = Проверка
# Cloning the Project there.
moving-cloning-step = Клонирование проекта
# Writing the package.
moving-packing-step = Упаковка
# Unpacking on the target.
moving-unpacking-step = Распаковка
# The commit point.
moving-finishing-step = Архивация здесь
# The last step.
moving-committing-step = Запуск на новом месте
# Sending, with a percentage.
moving-sending-step = Отправка { $percent }%
# A row's and card's progress line.
moving-moving-to = Перенос в { $machine } · { $step }
# A sidebar row's shorter line: the step is in its tooltip.
moving-moving-short = Перенос в { $machine }…
# The Cancel icon's tooltip.
moving-cancel-tip = Отменить перенос
# History's line on the copy a Move left.
moving-moved-to = Перенесено в { $machine }
# What Restore asks of a moved-away copy.
moving-restore-ask = Рабочее пространство «{ $workspace }» теперь находится в системе { $machine }. Восстановить и эту копию?
# The question's confirm button.
moving-restore-anyway = Восстановить эту копию
# A Move that archived here and waits for the target.
moving-waiting = Ожидание, пока { $machine } завершит перенос
# The banner's button.
moving-retry = Повторить
# History's short line for a Move that waits on its target; the machine is in its tip.
moving-waiting-short = Перенос приостановлен
# A finished arrival's toast.
moving-finished = Перенос «{ $workspace }» в { $machine } завершён
# A Move that came through.
moving-moved = «{ $workspace }» перенесено в { $machine }
# A Move the user cancelled.
moving-cancelled = Перенос «{ $workspace }» остановлен. Оно осталось здесь как было.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-moving = «{ $workspace }» уже переносится.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-not-live = Рабочее пространство «{ $workspace }» неактивно, поэтому его нельзя перенести.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-same-environment = «{ $workspace }» уже в системе { $machine }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-disk-full = Для переноса системе { $machine } нужно { $needed } свободного места, а доступно { $free }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-already-here = «{ $workspace }» уже активно в системе { $machine }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-diverged = В ветке { $branch } в системе { $machine } есть коммиты, которых нет в этом рабочем пространстве. Ничего не перенесено.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-checked-out = Ветка { $branch } открыта в { $display } в системе { $machine }. Ничего не перенесено.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-base-missing = Система { $machine } не смогла получить коммит, на котором построено это рабочее пространство. Ничего не перенесено. Проверьте, что { $machine } имеет доступ к удалённому репозиторию проекта и коммит там ещё есть, затем повторите.
# What a refusal says, for the dialog's alert and the failure toast. Case: expired.
moving-refused-expired = Перенос шёл слишком долго и был прекращён. Ничего не перенесено.
# What a refusal says, for the dialog's alert and the failure toast. Case: hash-mismatch.
moving-refused-hash-mismatch = Файлы изменились при передаче. Ничего не перенесено; повторите.
# What a refusal says, for the dialog's alert and the failure toast. Case: out-of-order-unknown-committed.
moving-refused-out-of-order-unknown-committed = Данные о переносе в двух системах не совпали. Ничего не перенесено. Повторите попытку.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-names-collide = Система { $machine } не различает { $first } и { $second }. Ничего не перенесено. Переименуйте один из файлов и повторите.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-has-child-worktrees = У «{ $workspace }» есть дочерние worktree. Влейте их обратно или отбросьте, затем переносите.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-failed = Перенос не удался: { $reason }. Ничего не перенесено.

# What a busy Workspace names when the Session has no name: used in the lines that say where a turn runs or messages wait.
moving-busy-a-session = сессии

# What a Move's check says for a destination whose name isn't known yet, inside a sentence.
moving-the-target = целевое окружение
