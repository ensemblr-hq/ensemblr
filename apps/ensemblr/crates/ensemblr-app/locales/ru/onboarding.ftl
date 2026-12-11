## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Добро пожаловать в Ensemblr
onboarding-title-harness = Выберите агента
onboarding-title-forge = { $forge ->
    [github] Настройка GitHub
    [gitlab] Настройка GitLab
   *[other] Настройка GitHub и GitLab
}
onboarding-title-linear = Подключите Linear
onboarding-title-ready = Готово к работе

# The sentence under a step's title.
onboarding-line-welcome = Каждый агент работает в своём рабочем пространстве. С чего хотите начать?
onboarding-line-harness = Ensemblr управляет программами-агентами, которыми вы уже пользуетесь. Для начала установите хотя бы одну из них и войдите в аккаунт.
onboarding-line-forge = { $forge ->
    [github] Ensemblr использует git и gh, чтобы клонировать ваши репозитории и открывать pull request из рабочего пространства. Оба должны быть установлены, а в gh выполнен вход.
    [gitlab] Ensemblr использует git и glab, чтобы клонировать ваши репозитории и открывать запросы на слияние из рабочего пространства. Оба должны быть установлены, а в glab выполнен вход.
   *[other] Ensemblr использует git, gh и glab, чтобы клонировать ваши репозитории и открывать pull request и запросы на слияние из рабочего пространства. Они должны быть установлены, и вход в них выполнен.
}

# The forge step's question, over its choice.
onboarding-forge-label = Где находятся ваши репозитории?
# The forge step's choices: the forge to set up. "Both" sets up GitHub and GitLab.
# Same as English.
onboarding-forge-github = GitHub
# Same as English.
onboarding-forge-gitlab = GitLab
onboarding-forge-both = Оба
onboarding-line-linear = Необязательно. Агенты смогут читать задачу, над которой работают, и менять её статус.
onboarding-line-ready = Вот что настроено. Всё это можно изменить позже в настройках.

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = Шаг { $number } из { $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = Готово: { $resolved } из { $of }

# A start card's title. $forge is the forge picked on the forge step: github, gitlab, or other when none or both.
onboarding-start-forge = { $forge ->
    [github] Открыть проект с GitHub
    [gitlab] Открыть проект с GitLab
   *[other] Открыть проект с хостинга
}
onboarding-start-folder = Открыть проект
onboarding-start-new = Быстрый старт

# The line under a start card's title.
onboarding-start-line-github = Клонировать один из ваших репозиториев или любой по URL.
onboarding-start-line-folder = Уже существующая копия в этой системе, без переноса.
onboarding-start-line-new = Новый приватный репозиторий, который создадут за вас.

# Ready's primary button for the start picked. $forge is the forge picked on the forge step: github, gitlab, or other when both.
onboarding-perform-forge = { $forge ->
    [github] Открыть проект с GitHub
    [gitlab] Открыть проект с GitLab
   *[other] Клонировать проект
}
onboarding-perform-folder = Открыть папку
onboarding-perform-new = Создать проект

# Ready's primary button when no start was picked: finishes the wizard.
onboarding-open-ensemblr = Открыть Ensemblr

# Footer button: goes back a step.
onboarding-back = Назад
# Footer button: defers a step.
onboarding-later = Сделать позже
# Footer button: runs the checks again.
onboarding-check-again = Проверить снова
# Footer button: goes on.
onboarding-continue = Продолжить
# Welcome's one way out: finishes the wizard at once, leaving every step. Settings opens it again.
onboarding-skip = Пропустить

# Why Continue is off on the agent step. Sits beside "Do this later".
onboarding-blocked-harness = Сначала подготовьте одного агента.
# Why Continue is off on the forge step. $forge is the forge picked: github, gitlab, or other when both.
onboarding-blocked-forge = { $forge ->
    [github] Сначала установите git и gh и выполните вход в GitHub.
    [gitlab] Сначала установите git и glab и выполните вход в GitLab.
   *[other] Сначала установите git, gh и glab и выполните вход в GitHub и GitLab.
}

# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = Не проверено
onboarding-state-running = Проверка…
onboarding-state-passed = Готово

# What an agent card says when its program isn't there.
onboarding-no-program = Не найдено в PATH

# A fix's button; keep it short. Copy puts a command on the clipboard.
onboarding-fix-copy = Копировать
onboarding-fix-open-guide = Открыть руководство
onboarding-fix-open-settings = Открыть настройки
onboarding-fix-open-file = Открыть файл

# Linear's row name on its step.
# Same as English.
onboarding-linear = Linear
# What a disconnected Linear row says.
onboarding-linear-later = Подключите сейчас или позже в настройках.
# Linear, connected.
onboarding-connected = Подключено
# Linear, not connected.
onboarding-not-connected = Не подключено

# A gated step's name in Ready's summary.
onboarding-summary-harness = Агент
onboarding-summary-forge = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] GitHub и GitLab
}
# Same as English.
onboarding-summary-linear = Linear

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = { $harness } готов.
# Forge step resolved, in Ready's summary.
onboarding-done-forge = Вход выполнен.
# Linear step resolved, in Ready's summary.
onboarding-done-linear = Подключено.
# Any other step resolved, in Ready's summary.
onboarding-done-other = Настроено.

# Ready's title while no agent can start yet.
onboarding-almost-ready = Почти готово

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = Чтобы запустить агента, установите его и войдите в аккаунт.
onboarding-consequence-pull-requests = { $forge ->
    [github] Pull request не заработают, пока не выполнен вход в GitHub.
    [gitlab] Запросы на слияние не заработают, пока не выполнен вход в GitLab.
   *[other] Pull request и запросы на слияние не заработают, пока не выполнен вход в GitHub и GitLab.
}
onboarding-consequence-issues = Рабочие пространства не будут связываться с задачами Linear.

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = Открыть

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Перед подключением Linear выберите хранилище секретов в настройках.
