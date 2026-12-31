## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Добро пожаловать в Ensemblr
onboarding-title-harness = Выберите агента
onboarding-title-forge = Подключите Git-хостинг
onboarding-title-linear = Трекеры
onboarding-title-ready = Готово к работе

# The sentence under a step's title.
onboarding-line-welcome = Каждый агент работает в своём рабочем пространстве. С чего хотите начать?
onboarding-line-harness = Ensemblr управляет программами-агентами, которыми вы уже пользуетесь. Для начала установите хотя бы одну из них и войдите в аккаунт.
onboarding-line-forge = Ensemblr использует git, а также gh для GitHub или glab для GitLab, чтобы клонировать ваши репозитории и открывать pull request или запросы на слияние из рабочего пространства. Достаточно одного установленного хостинга с выполненным входом.

onboarding-line-linear = Подключите Linear или Kaneo для работы с задачами. Это можно сделать позже.
onboarding-line-ready = Вот что настроено. Всё это можно изменить позже в настройках.

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = Шаг { $number } из { $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = Готово: { $resolved } из { $of }
# A start card's title.
onboarding-start-remote = Клонировать проект

onboarding-start-folder = Открыть проект
onboarding-start-new = Быстрый старт
# The line under a start card's title.
onboarding-start-line-remote = С GitHub, GitLab или по любому git URL.

onboarding-start-line-folder = Уже существующая копия в этой системе, без переноса.
onboarding-start-line-new = Новый приватный репозиторий, который создадут за вас.
# Ready's primary button for the start picked.
onboarding-perform-remote = Клонировать проект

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
# Why Continue is off on the forge step.
onboarding-blocked-forge = Сначала установите git, затем gh или glab и выполните вход.

# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = Не проверено
onboarding-state-running = Проверка…
onboarding-state-passed = Готово

# What an agent card says when its program isn't there.
onboarding-no-program = Не найдено в PATH

# A line on Muse Code's card. Settings and Harnesses are the names of the window and its pane.
onboarding-muse-training = С подпиской Meta может обучать модели на том, что вы отправляете. Это можно выключить в настройках, раздел «Харнессы».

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
onboarding-summary-forge = Git-хостинг
# Same as English.
onboarding-summary-linear = Трекеры

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = { $harness } готов.
# Forge step resolved, in Ready's summary. $forge is the forge that is ready: github, gitlab, or other when both.
onboarding-done-forge = { $forge ->
    [github] GitHub готов.
    [gitlab] GitLab готов.
   *[other] GitHub и GitLab готовы.
}
# Linear step resolved, in Ready's summary.
onboarding-done-linear = Подключено.
# Any other step resolved, in Ready's summary.
onboarding-done-other = Настроено.

# Ready's title while no agent can start yet.
onboarding-almost-ready = Почти готово

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = Чтобы запустить агента, установите его и войдите в аккаунт.
onboarding-consequence-pull-requests = Pull request и запросы на слияние не заработают, пока gh или glab не установлен и не выполнен вход.
onboarding-consequence-issues = Рабочие пространства не будут связаны с задачами Linear или Kaneo.

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = Открыть

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Перед подключением Linear выберите хранилище секретов в настройках.

# The forge step's button that opens a forge the user doesn't use, to set it up on purpose. $forge is github, gitlab or other.
onboarding-forge-set-up-too = { $forge ->
    [github] Настроить также GitHub
    [gitlab] Настроить также GitLab
   *[other] Настроить также другой сервис
}
