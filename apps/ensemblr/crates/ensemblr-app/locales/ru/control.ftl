## Agent control: failure notices and the confirmation card an agent's request opens.

# What the daemon says when agents can't reach Ensemblr's control layer.
control-failure-unavailable = Агенты сейчас не могут обратиться к Ensemblr.
# A confirmation answered or withdrawn before the user's answer arrived.
control-failure-unknown-confirmation = На этот запрос уже ответили, или он отозван.

# Who asks, as a sentence's subject: an agent whose tab the app doesn't know yet.
control-asker-unknown-tab = Агент
# Who asks, as a sentence's subject: an agent running in a Workspace terminal.
control-asker-terminal = Агент в терминале

# The card's title. $who is the asker, $action what it wants to do ("merge the pull request").
control-title-write = { $who } хочет { $action }
# The card's title for a peer request. $who is the asker.
control-title-peer = { $who } хочет начать диалог с равным агентом
# The card's title for a frontier model. $who is the asker, $model the model's name.
control-title-frontier = { $who } хочет использовать { $model }
# The card's title for a settings change. $who is the asker.
control-title-settings = { $who } хочет изменить настройки Ensemblr

# Why Ensemblr asks, under the title.
control-why-write = Это рабочее пространство спрашивает, прежде чем агент что-либо в нём изменит.
# Why Ensemblr asks about a peer, under the title.
control-why-peer = Равный агент работает в том же рабочем каталоге, поэтому Ensemblr всегда спрашивает.
# Why Ensemblr asks about a frontier model, under the title.
control-why-frontier =
    Это модель высшего класса, она стоит дороже. Если вы разрешите, агенты этого пространства смогут использовать её до перезапуска Ensemblr.
# Why Ensemblr asks about a settings change, under the title.
control-why-settings = Ensemblr всегда спрашивает, прежде чем агент изменит его настройки.

# The line that says which tab asked, when it isn't the one in front. $tab is the tab's title.
control-from-tab = Из вкладки «{ $tab }»

# What a merge reaches when its base isn't known. $branch is the branch's name.
control-target-into-base = { $branch } в базовую
# What a merge reaches: the branch and the base it merges into.
control-target-merge = { $branch } → { $base }

# The primary answer on a merge's card; keep it short.
control-approve-merge = Влить
# The primary answer when one setting changes; keep it short.
control-approve-change-setting = Изменить настройку
# The primary answer when several settings change; keep it short. $count is more than one.
control-approve-change-settings = Изменить настройки ({ $count })

# The permission card's primary answer; keep it short.
control-allow = Разрешить
# The permission card's secondary answer; keep it short.
control-deny = Отклонить

# The answer didn't reach the daemon.
control-not-sent = Не удалось отправить ответ. Повторите попытку.

# A setting's new value: its default.
control-value-default = По умолчанию
# A switch's new value.
control-value-on = Вкл.
# A switch's new value.
control-value-off = Выкл.

# What an op does, as the rest of "wants to …": the op isn't in the table.
control-action-unknown = изменить что-то в этом рабочем пространстве
# What an agent wants to do, as the rest of "wants to …".
control-action-spawn-chat-tab = открыть вкладку чата
control-action-start-conversation = начать диалог
control-action-send-follow-up = отправить дополнение в другой чат
control-action-message-concierge = написать Concierge
control-action-close-tab = закрыть вкладку чата
control-action-start-terminal = запустить терминал
control-action-stop-terminal = остановить терминал
control-action-write-terminal = ввести текст в терминал
control-action-run-queued = выполнить команду в очереди вычислений
control-action-cancel-job = отменить задание в очереди вычислений
control-action-open-tab = открыть вкладку
control-action-focus-tab = вынести вкладку чата вперёд
control-action-focus-dock-tab = вынести терминал вперёд
control-action-focus-panel = вынести панель вперёд
control-action-focus-workspace = переключиться в другое рабочее пространство
control-action-create-workspace = создать рабочее пространство
control-action-set-workspace-status = переместить это пространство на доске
control-action-merge-pull-request = выполнить merge pull request или запроса на слияние
control-action-set-name = переименовать свой чат
control-action-set-branch-name = переименовать ветку
control-action-set-summary = задать сводку своего чата
control-action-add-diff-comments = добавить комментарии к ревью
control-action-resolve-diff-comments = закрыть комментарии к ревью
control-action-start-review = начать ревью
control-action-linear-create-comment = прокомментировать задачу в Linear
control-action-linear-create-issue = создать задачу в Linear
control-action-linear-update-issue = обновить задачу в Linear

# A settings section's name, as Settings names it.
control-section-general = Основные
control-section-models = Модели
control-section-providers = Провайдеры
# Same as English.
control-section-git = Git
control-section-appearance = Внешний вид
# Same as English.
control-section-concierge = Concierge
control-section-experimental = Экспериментальные
