## What each daemon failure code says to the user, in a toast or beside the
## control that failed. One message per code.

# What a code a group doesn't expect says; it never shows while the codes are sorted right.
failures-any = Демон Ensemblr отклонил это.

# Toast: the connection to Ensemblr's own daemon dropped.
failures-lost-daemon = Ensemblr потерял связь со своим демоном. Он переподключается; повторите через минуту.
# Toast: a request to another computer could not be routed. "Its entry in the sidebar" is that computer's row.
failures-unroutable = Ensemblr не смог связаться с этим компьютером. Причина указана в его записи на боковой панели.
# Toast: the running daemon's version differs from the app's.
failures-incompatible = Запущен демон другой версии. Завершите Ensemblr и остановите демон, чтобы запустился подходящий.
# Toast: an agent's process started Ensemblr, which turns it away from the daemon's socket.
failures-agent-process = Агент запустил Ensemblr. Агенты обращаются к Ensemblr через его инструменты управления, а не через сокет.
# Toast: the daemon could not be started.
failures-daemon-start = Ensemblr не смог запустить свой демон. Причина указана в его логе.

# Toast: the Harness refused a request.
failures-refused = Харнесс отклонил запрос.
failures-command-unavailable = Харнесс не загрузил команду { $command } из Ensemblr в этом сеансе, поэтому сообщение не отправлено.
# Toast: a background run's output was cleaned up.
failures-background-run-gone = Вывод этого запуска больше недоступен.
# Toast: clearing a Goal needs the turn to stop first, and it did not in time.
failures-goal-clear-timed-out = Прерванный ход не завершился вовремя, чтобы сбросить цель.

# Toast: why a read of a file on another computer was refused.
failures-blob-not-found = Этого файла больше нет.
failures-blob-outside-reach = Ensemblr не может открыть этот файл.
failures-blob-changed = Файл изменился во время чтения. Повторите попытку.
failures-blob-too-large = Этот файл слишком большой, чтобы открыть его здесь.

# Toast: why an upload to another computer was refused. $max is the limit in megabytes.
failures-upload-too-large = Файл больше { $max } МБ, которые можно вложить.
failures-upload-unknown = Эта загрузка пропала. Прикрепите файл снова.
failures-upload-garbled = Файл дошёл с повреждениями. Попробуйте прикрепить его снова.
failures-upload-disk = Другой компьютер не смог сохранить файл.

# Toast: why a folder on another computer couldn't be listed.
failures-folder-not-found = Такой папки нет.
failures-folder-not-a-folder = Это не папка.
failures-folder-denied = Ensemblr не может прочитать эту папку.

# Why the one-time move from Ensemblr 0.2 was refused.
failures-cutover-wrong-channel = Это можно сделать только в установленной копии Ensemblr.
failures-cutover-legacy-running = Закройте Ensemblr 0.2 и повторите проверку.
failures-cutover-stale-plan = Файлы Ensemblr 0.2 изменились после проверки. Проверьте их снова перед применением плана.
failures-cutover-unsafe-source = Путь к папке Ensemblr 0.2 небезопасен. Выберите другую папку.
failures-cutover-scan = Ensemblr не смог проверить установку 0.2. Причина указана в логе демона.
failures-cutover-apply = Ensemblr не удалось завершить добавление. Файлы версии 0.2 остались на месте. Подробности есть в журнале демона.

# Toast: a request the daemon couldn't take.
failures-request-invalid = Демон Ensemblr не принял этот запрос. Обновите приложение и демон вместе.
failures-internal = В демоне что-то пошло не так. Подробности в его логе.
failures-unknown-project = Этого проекта больше нет.
failures-unknown-workspace = Этого рабочего пространства больше нет.
failures-workspace-busy = Это рабочее пространство занято другим. Повторите, когда оно освободится.
failures-no-live-workspace = У этого рабочего пространства нет worktree.
failures-already-archived = Это рабочее пространство уже в архиве.
failures-not-archived = Это рабочее пространство не в архиве.
failures-not-merged = Pull request или запрос на слияние этого рабочего пространства ещё не влит, так что продолжать не с чего.
# Toast: $files names up to three files, then how many more.
failures-uncommitted-overwrite = Продолжение перезапишет изменения без коммита в { $files }. Сделайте коммит или отмените их и продолжите снова.
failures-capture-failed = Не удалось сохранить работу рабочего пространства, поэтому ничего не удалено.
failures-project-has-locked-workspaces = В проекте остались заблокированные архивные рабочие пространства ({ $count }).
failures-workspace-locked = Это архивное рабочее пространство заблокировано.
failures-project-has-workspaces = { $count ->
    [one] В проекте ещё { $count } активное рабочее пространство.
    [few] В проекте ещё { $count } активных рабочих пространства.
    [many] В проекте ещё { $count } активных рабочих пространств.
   *[other] В проекте ещё { $count } активных рабочих пространства.
}

# Part of a sentence naming changed files, when none are known.
failures-files-none = некоторые файлы
# Two or three files: $first is the comma-joined leading files, $last the final one.
failures-files-and = { $first } и { $last }
# More files than are named: $shown is the comma-joined files, $rest how many more.
failures-files-more = { $shown } и ещё { $rest }

# Toast: a place on disk that doesn't suit. $path is a path.
failures-not-a-repository = { $path } не является репозиторием git.
failures-not-repository-root = Откройте вместо этого корень репозитория: { $root }.
failures-path-exists = { $path } уже существует.
failures-settings-unparseable = { $path } не удаётся разобрать.
failures-forbidden-place = { $path } принадлежит Ensemblr 0.2 или Concierge.

# Toast: git, GitHub, branches and names.
# $forge is the forge whose CLI failed: github, gitlab or other.
failures-forge-cli-unavailable = { $forge ->
    [gitlab] GitLab CLI, glab, не установлен или в нём не выполнен вход.
   *[other] GitHub CLI, gh, не установлен или в нём не выполнен вход.
}
# $forge is the forge whose CLI failed: github, gitlab or other.
failures-forge-cli-failed = { $forge ->
    [gitlab] GitLab CLI завершился с ошибкой. Выполните glab auth status, чтобы узнать причину.
   *[other] GitHub CLI завершился с ошибкой. Выполните gh auth status, чтобы узнать причину.
}
failures-git-failed = git завершился сбоем. Его вывод есть в логе демона.
failures-branch-not-found = Нет ветки { $branch }.
failures-branch-checked-out-workspace = { $branch } уже открыта в другом рабочем пространстве.
failures-branch-checked-out-root = { $branch } открыта в собственной папке проекта. Переключите эту папку на другую ветку или начните от неё новую ветку.
failures-branch-checked-out-elsewhere = { $branch } открыта в { $path }. Переключите эту папку на другую ветку или удалите worktree, либо начните от неё новую ветку.
failures-branch-exists = Ветка { $branch } уже существует.
failures-branch-pinned = { $branch } создана не этим рабочим пространством, поэтому её название не меняется.
failures-invalid-branch-name = { $branch } — недопустимое название ветки.
failures-base-branch-missing = У проекта нет базовой ветки, от которой можно начать.
failures-pull-request-not-found = Нет pull request или запроса на слияние №{ $number }.
failures-fork-asks = Этот запрос из репозитория, который не ваш. Ensemblr спрашивает перед тем, как запустить его код.
failures-issue-not-found = Нет задачи №{ $number }.
failures-issue-not-open = Задача №{ $number } в этом репозитории уже не открыта или у неё есть исполнитель.
failures-not-nameable = Вы сами назвали это рабочее пространство, поэтому агенты не меняют его название.

# Toast: why a name was refused.
failures-name-empty = Название не может быть пустым.
failures-name-too-long = Это название слишком длинное: не больше 64 символов.
failures-name-leading-dot = Название не может начинаться с точки.
failures-name-disallowed = В названии можно использовать буквы, цифры, пробелы, точки, дефисы и подчёркивания.

# Toast: agents and their chats.
failures-chat-closed = Этот чат закрыт.
# $model is a model name.
failures-unknown-model = Ни один агент не запускает модель { $model }.
# $harness is a Harness's name.
failures-harness-unavailable = { $harness } недоступен.
failures-chat-not-running = Этот чат не запущен.
failures-model-on-other-harness = { $model } работает на { $harness }.
failures-branch-unsupported = { $harness } не умеет ветвить чат.
failures-branch-point-missing = Там нет промпта, от которого можно ответвиться.
failures-harness-timed-out = { $harness } не ответил вовремя. Повторите попытку.
failures-no-reset-waiting = Для этого лимита запросов неизвестно время сброса, которого можно ждать.
failures-update-in-progress = Ensemblr устанавливает обновление. Попробуйте отправить сообщение чуть позже.
failures-turn-running = Дождитесь, пока агент завершит свой ход.
failures-unknown-prompt = На этот вопрос уже ответили.
failures-invalid-reply = Эти ответы не подходят к вопросам.

# The composer's strip when a Harness refused a change to a Session setting, with the value asked for.
failures-change-refused-value = { $harness } не принял { $setting ->
    [model] модель
   *[thinking] уровень размышления
}: { $value }.
# The same, when the value isn't known.
failures-change-refused = { $harness } не принял { $setting ->
    [model] смену модели
   *[thinking] смену уровня размышления
}.

failures-move-moving = Этот Workspace сейчас перемещается.
failures-move-refused = Не удалось переместить Workspace.
failures-fleet-not-joined = Этот компьютер не входит в Fleet.
failures-fleet-keyring = Связка ключей этого компьютера не может сохранить ключ Fleet.
failures-fleet-unknown-member = В Fleet нет такого участника.
