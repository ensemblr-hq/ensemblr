## The Connectors panel's words (ADR 0145): the trigger's tooltip, the panel's heading and note, each group's name, each status, and why a setting can't change.

# The panel's heading.
agent-connectors-heading = Коннекторы этой сессии
# What the settings do, under the heading.
agent-connectors-about = Выключено: агент не может им пользоваться. Спрашивать: вы подтверждаете каждый вызов. Изменение действует в этой сессии со следующего вызова инструмента.
# The list when the Harness loads none.
agent-connectors-none = { $harness } не загружает коннекторы в этой сессии.
# The list before the daemon said which Connectors the Session gets.
agent-connectors-listing = Коннекторы этой сессии появятся после её запуска.
# Under a list read from the repository, before the Harness reported.
agent-connectors-rest-later = Коннекторы из ваших настроек появятся после запуска сессии.
# The trigger's tooltip: how many the Session gets, once listed. Case: none.
agent-connectors-count-tip-none = Коннекторы этой сессии
# A group's name, by where its Connectors come from. Case: project.
agent-connectors-source-project = .mcp.json этого репозитория
# A group's name, by where its Connectors come from. Case: local.
agent-connectors-source-local = Ваши настройки для этого репозитория
# A group's name, by where its Connectors come from. Case: user.
agent-connectors-source-user = Ваши настройки Claude Code
# A group's name, by where its Connectors come from. Case: plugin.
agent-connectors-source-plugin = Плагины
# A group's name, by where its Connectors come from. Case: claude-ai.
# Same as English.
agent-connectors-source-claude-ai = claude.ai
# A group's name, by where its Connectors come from. Case: managed.
agent-connectors-source-managed = Ваша организация
# A group's name, by where its Connectors come from. Case: codex.
agent-connectors-source-codex = Ваши настройки Codex
# A group's name, by where its Connectors come from.
agent-connectors-source-other = Другие
# A kind, in the icon's tooltip. Case: program-on-this-computer.
agent-connectors-kind-program-on-this-computer = Программа на этом компьютере
# A kind, in the icon's tooltip. Case: app-on-this-computer.
agent-connectors-kind-app-on-this-computer = Приложение на этом компьютере
# A kind, in the icon's tooltip. Case: online-service.
agent-connectors-kind-online-service = Онлайн-сервис
# A status, under the title, for one that isn't connected.
agent-connectors-status-failed-with-error = Не запустился: { $error }
# A status, under the title, for one that isn't connected. Case: needs-auth.
agent-connectors-status-needs-auth = Нужен вход
# A status, under the title, for one that isn't connected. Case: pending.
agent-connectors-status-pending = Запускается
# A status, under the title, for one that isn't connected. Case: disabled.
agent-connectors-status-disabled = Выключен в настройках харнесса
# A status, under the title, for one that isn't connected. Case: unknown.
agent-connectors-status-unknown = Статус появится после запуска сессии
# Why a setting can't change, for `agent`'s Connectors.
agent-connectors-locked-harness-skips-gate = { $harness } запускает часть инструментов, не спрашивая Ensemblr, поэтому здесь это не настроить.
# What each setting does, in its picker.
agent-connectors-allowed-does = Его инструменты работают так, как позволяет режим разрешений рабочего пространства
# Ask first.
agent-connectors-ask-first-does = Вы подтверждаете каждый вызов в любом режиме разрешений
# Off.
agent-connectors-off-does = Его инструменты отклоняются, но сам он запускается

# The trigger's tooltip: how many the Session gets, once listed.
agent-connectors-count-tip = { $count ->
        [one] { $count } коннектор в этой сессии
        [few] { $count } коннектора в этой сессии
        [many] { $count } коннекторов в этой сессии
       *[other] { $count } коннектора в этой сессии
    }

# How many tools, after the title.
agent-connectors-tools = { $count ->
        [one] { $count } инструмент
        [few] { $count } инструмента
        [many] { $count } инструментов
       *[other] { $count } инструмента
    }

# A status, under the title, for a Connector that didn't start, when no error is known.
agent-connectors-status-failed = Не запустился
