## Setup: each check's name, its pill and problem, its fix buttons, the footer's rollup, and the wizard's two project dialogs (Clone GitHub repo, Create Project).

# A setup check's name, in Setup, Diagnostics and the wizard.
# Same as English.
setup-name-config = config.json
setup-name-store = Хранилище Ensemblr
setup-name-root = Корневая папка
setup-name-shell = Оболочка входа
setup-name-keyring = Хранилище ключей
# Same as English.
setup-name-git = Git
# Same as English.
setup-name-forge-installed = { $forge ->
    [gitlab] GitLab CLI
   *[other] GitHub CLI
}
setup-name-forge-signed-in = { $forge ->
    [gitlab] Вход в GitLab
   *[other] Вход в GitHub
}
# Same as English.
setup-name-linear = Linear

# The name of Ensemblr's built-in test agent, shown where a Harness is named.
setup-harness-fake = Тестовый агент

# A check's state, as its pill says it. Keep each pill short.
setup-state-pending = Не проверено
setup-state-running = Проверка
setup-state-passed = Готово
setup-state-failed = Нужно исправить

# A check's problem in a pill's few words, the same in Setup, Diagnostics and the wizard. Keep each short.
setup-word-config-unparseable = Не читается
setup-word-root = Не подходит
setup-word-root-shared = Папка занята
setup-word-shell-fallback = PATH по умолчанию
setup-word-low-disk = Мало места
setup-word-keyring-unavailable = Не отвечает
setup-word-keyring-fallback = Хранится в файле
setup-word-not-installed = Не установлен
setup-word-git-old = Слишком старый для worktree
setup-word-too-old = Слишком старая
setup-word-not-signed-in = Вход не выполнен
setup-word-not-connected = Не подключено
setup-word-linear-reconnect = Нужен повторный вход
setup-word-timed-out = Не ответил
setup-word-exited = Сбой

# A Harness check's problem in a pill's few words. Keep each short.
setup-word-harness-not-executable = Не запускается
setup-word-harness-version-unreadable = Версия неизвестна
setup-word-harness-no-models = Нет моделей

# A Harness that runs on a version older than any Ensemblr was tested with: muted, the same words in Setup, Diagnostics and Settings › Harnesses.
setup-untested = Работает · версия не проверена

# The tooltip of the small mark beside a Harness whose version is newer than any Ensemblr was tested with. Reassuring: the Harness is Ready.
setup-newer = Эта версия новее тех, что проверены с Ensemblr. Она должна работать как обычно, но Ensemblr может не полностью поддерживать некоторые новые функции.

# A Harness that answered but whose models couldn't be read, under its name in Setup and on the onboarding card.
setup-models-unreadable = Он ответил, но Ensemblr не смог прочитать его модели.
# The pill of that Harness: quiet, as the footer says it. Keep it short.
setup-models-unreadable-state = Модели не читаются
# What Check again does for it, the line after that sentence.
setup-models-unreadable-next = «Проверить снова» ещё раз запросит у него модели.

# The line over a sign-in command for a Workspace on another Environment, whose daemon this computer's Sign in can't reach. $environment is the Environment's name.
setup-run-on = Выполните это в { $environment }:

# What a check that passed found, when it says nothing else.
setup-passed-config = Прочитан без проблем.
setup-passed-store = Открыто.
setup-passed-root = Ensemblr может хранить здесь клоны и рабочие пространства.
setup-passed-shell = PATH вашей оболочки входа доступен каждому агенту.
setup-passed-keyring = Секреты хранятся в системном хранилище ключей.
setup-passed-installed = Установлен.
# $forge is the forge the CLI is for: github, gitlab or other.
setup-passed-forge-signed-in = { $forge ->
    [gitlab] Вход в GitLab выполнен.
   *[other] Вход в github.com выполнен.
}
setup-passed-harness = Установлен, вход выполнен.
setup-passed-linear = Подключено.

# What a pending check waits for.
setup-pending-later = Появится в одной из следующих версий.
setup-pending-not-checked = Ещё не проверено.

# What a check that warns or fails found. $line and $column say where config.json stopped reading.
setup-problem-config-unparseable = config.json не читается на строке { $line }, столбце { $column }. Пока он не исправлен, Ensemblr использует последнюю рабочую копию.
# $dirs names the managed folders, such as "repos/ and workspaces/"; $count is how many there are.
setup-problem-root-shared = { $dirs } { $count ->
    [one] уже что-то содержит
    [few] уже что-то содержат
    [many] уже что-то содержат
   *[other] уже что-то содержат
}: эту папку может использовать другая копия Ensemblr.
setup-problem-shell-fallback = PATH вашей оболочки входа не удалось прочитать, поэтому агенты получают собственный PATH Ensemblr.
# $free is a size such as "1.5 GB".
setup-problem-low-disk = На диске с данными Ensemblr осталось только { $free }.
setup-problem-keyring-unavailable = Системное хранилище ключей не отвечает.
setup-problem-keyring-fallback = Секреты хранятся в собственном файле Ensemblr, как вы выбрали.
# $version is the installed Git version; $major and $minor the oldest one that works.
setup-problem-git-old = Версия Git { $version } ниже { $major }.{ $minor }, поэтому дочерний worktree не сможет влиться обратно.
setup-problem-git-missing = Git не установлен. Он нужен Ensemblr для рабочих пространств.
# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-missing = { $forge ->
    [gitlab] GitLab CLI, glab, не установлен. Без него запросы на слияние не заработают.
   *[other] GitHub CLI, gh, не установлен. Без него pull request не заработают.
}
# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-signed-out = { $forge ->
    [gitlab] В GitLab CLI не выполнен вход. Запросы на слияние не заработают, пока вход не выполнен.
   *[other] В GitHub CLI не выполнен вход. Pull request не заработают, пока вход не выполнен.
}
# $hosts lists the GitLab hosts a Project needs glab to be signed in to, such as "gitlab.com, git.acme.dev".
setup-problem-glab-signed-out-hosts = В GitLab CLI не выполнен вход в { $hosts }. Запросы на слияние там не заработают, пока вход не выполнен.
# $minimum is the oldest glab version that works, such as 1.122.0.
setup-problem-glab-old = Версия glab старше { $minimum }: начиная с неё Ensemblr может прочитать, под какой учётной записью выполнен вход. Обновите его через Homebrew или со страницы установки GitLab.
setup-problem-linear-not-connected = Ни один аккаунт Linear не подключён.
setup-problem-linear-reconnect = { $count ->
    [one] { $count } аккаунту Linear нужно подключиться снова.
    [few] { $count } аккаунтам Linear нужно подключиться снова.
    [many] { $count } аккаунтам Linear нужно подключиться снова.
   *[other] { $count } аккаунта Linear нужно подключить снова.
}
setup-problem-timed-out = Нет ответа за 10 секунд.
# $status is the exit status of the check's command.
setup-problem-exited = Команда проверки завершилась с ошибкой, статус { $status }.
setup-problem-exited-unknown = Проверку не удалось выполнить.

# A Harness check's problem, as a sentence.
setup-harness-problem-not-installed = Не установлен.
# $path is where Ensemblr looked for the program.
setup-harness-problem-not-executable = { $path } не запускается.
setup-harness-problem-version-unreadable = Запустился, но не назвал свою версию.
setup-harness-problem-not-signed-in = Вход не выполнен.
setup-harness-problem-no-models = Он не предлагает моделей, которые Ensemblr может запускать.
setup-harness-problem-probe-timed-out = Не ответил вовремя.
setup-harness-problem-untested = Версия { $version } пока не проверялась с Ensemblr.

# A Harness older than Ensemblr can run, under its name. version: the oldest that works.
setup-harness-problem-too-old = Ensemblr нужна версия { $version } или новее.

# The managed folders, named, when there are none.
setup-managed-none = Папка
# The managed folders, named, when there are two or more. $rest is the earlier names joined by commas, $last the final name.
setup-managed-list = { $rest } и { $last }

# A fix's button: runs a command the user copies. Keep it short.
setup-fix-run-in-terminal = Выполнить в терминале
# Says where a sign-in's terminal opened. $workspace is the Workspace's name.
setup-fix-terminal-started = Откройте док в «{ $workspace }», чтобы завершить вход.
# A fix's button: opens a page of instructions. Keep it short.
setup-fix-open-instructions = Открыть инструкцию
# A fix's button; $pane is a Settings pane's name. Keep it short.
setup-fix-open-pane = Открыть: { $pane }
# A fix's button: opens config.json in the editor. Keep it short.
setup-fix-open-config = Открыть config.json
# A fix's button: picks a program from disk. Keep it short.
setup-fix-choose-program = Выбрать программу
# A fix's button: picks another root folder. Keep it short.
setup-fix-choose-root = Выбрать другую папку

# The toast after a fix's command was copied.
setup-copied = Скопировано. Выполните в терминале, затем проверьте снова.
# Runs one check again. Keep it short.
setup-retry = Проверить снова
# Diagnostics' one button that runs every check again. Keep it short.
setup-check-all = Проверить всё снова
# Under a command a fix offers.
setup-run-then-check = Выполните это в терминале, затем нажмите «Проверить снова»:

# A fact under a check: a version. $version is the version number.
setup-fact-version = Версия { $version }
# A fact under a check: the account a tool is signed in as.
setup-fact-account = Вход выполнен как { $account }
# One GitLab account in a signed-in row. $user is the login, $host the host such as gitlab.com.
setup-fact-host-account = { $user } на { $host }
# A GitLab host glab is signed in to when it didn't say the user. $host is the host.
# Same as English.
setup-fact-host = { $host }
# A GitLab host whose token comes from the environment. $host is the host, $variable the variable's name, such as GITLAB_TOKEN.
setup-fact-host-environment = { $host }, из { $variable }
# The same with the login. $user is the login.
setup-fact-host-account-environment = { $user } на { $host }, из { $variable }

# A size in bytes; $value is a whole number.
setup-bytes-plain = { $value } Б
# A size in a larger unit; $value is a number such as 15 or 1.5, $unit is KB, MB, GB or TB.
setup-bytes-unit = { $value } { $unit }

# The footer popover's setup line while checks run.
setup-summary-checking = Проверка настройки…
# The footer popover's setup line when everything is fine.
setup-summary-ready = Настроено и готово
# The footer popover's setup line when something deserves a look.
setup-summary-looking = { $count ->
    [one] Готово, но { $count } пункт требует внимания
    [few] Готово, но { $count } пункта требуют внимания
    [many] Готово, но { $count } пунктов требуют внимания
   *[other] Готово, но { $count } пункта требуют внимания
}
# The footer popover's setup line when no agent works.
setup-summary-not-ready = Ни один агент пока не готов

# The popover's heading over the checks.
setup-heading = Настройка
# Opens Settings → Diagnostics.
setup-open-diagnostics = Открыть диагностику
# Opens Settings.
setup-settings = Настройки

# The toast after the diagnostics bundle was copied. $path is where it was saved.
setup-bundle-copied = Пакет диагностики скопирован. Сохранён в { $path }.
# Shows the saved bundle in its folder.
setup-show-in-folder = Показать в папке

## The wizard's project dialogs (phase 15 §1.6).

# Its Location row.
setup-location = Расположение
# Where a clone or a new project goes when no folder was chosen and the root isn't known yet.
setup-default-folder = Папка repos Ensemblr
# Picks another folder. Keep it short.
setup-browse = Обзор
# The clone dialog's confirm button. Keep it short.
setup-clone = Клонировать
# Its confirm button while the clone runs. Keep it short.
setup-cloning = Клонирование…
# The clone dialog closed while its clone runs.
setup-clone-goes-on = Клонирование продолжается. Первое рабочее пространство откроется, когда оно закончится.
# Create project closed while the Project is made.
setup-create-goes-on = Проект ещё создаётся. Первое рабочее пространство откроется, когда он будет готов.
# Recent repos while the daemon is away.
setup-recent-offline = Ваши репозитории появятся здесь, когда Ensemblr подключится снова.
# The row that clones what was typed. $repository is the text typed.
setup-clone-typed = Клонировать { $repository }
# The pill of a private repository. Keep it short.
setup-private = Приватный

# Quick start's title.
setup-quick-start-title = Создать проект
# Quick start's one line.
setup-quick-start-note = Создаёт локальную папку и инициализирует новый репозиторий git.
# Its name field's label.
setup-name = Название проекта
# The name field's placeholder.
# Same as English.
setup-name-placeholder = my-new-project
# Its parent folder row.
setup-parent = Родительская папка
# The Environment picker's tooltip in the flows that add a Project.
setup-environment-tip = Выберите систему для проекта
# Quick start's line when asking `gh` for the owners failed. $why is the reason `gh` gave.
setup-kept-local = Останется в этой системе: { $why }
# Its confirm button. Keep it short.
setup-create = Создать
# The Create button while the repository is made. Keep it short.
setup-creating = Создание…
# Why an organization can't take a new repository: no access. Keep it short.
setup-blocked-no-access = Нет доступа
# Why an organization can't take a new repository: only owners may. Keep it short.
setup-blocked-owners-only = Только владельцы

# A GitHub account the user owns, among the owners. $login is the account.
setup-owner-you = { $login } (вы)

# A fact under a forge CLI's check: its git protocol, https or ssh. $protocol is it in capitals.
setup-fact-git-protocol = Протокол Git { $protocol }

# Same as English.
setup-name-kaneo = Kaneo
setup-passed-kaneo = Подключено
setup-word-kaneo-reconnect = Требуется переподключение
setup-word-kaneo-spec-refused = Спецификация отклонена
setup-word-kaneo-unreachable = Недоступно
setup-word-kaneo-key-ambiguous = Неоднозначный ключ
setup-problem-kaneo-not-connected = Kaneo необязателен. Подключите учётную запись в Настройки › Интеграции.
setup-problem-kaneo-reconnect = Переподключите Kaneo в Настройки › Интеграции.
setup-problem-kaneo-spec-refused = В этом экземпляре Kaneo нет нужных операций API. Поддерживаются с v2.29.3.
setup-problem-kaneo-unreachable = Kaneo недоступен. Проверьте адрес и повторите.
setup-problem-kaneo-key-ambiguous = Ключ { $key } есть у нескольких проектов Kaneo. Выберите нужный в Настройки › { settings-rows-repository } › { settings-pane-issues }.
