## Agent control: failure notices and the confirmation card an agent's request opens.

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
# The title of the dialog that asks when a Concierge Task creates a Workspace.
control-title-create-workspace = Создать рабочее пространство для Concierge?

# Why Ensemblr asks, under the title.
control-why-write = Это рабочее пространство спрашивает, прежде чем агент что-либо в нём изменит.
# Why Ensemblr asks about a peer, under the title.
control-why-peer = Равный агент работает в том же рабочем каталоге, поэтому Ensemblr всегда спрашивает.
# Why Ensemblr asks about a frontier model, under the title.
control-why-frontier =
    Это модель высшего класса, она стоит дороже. Если вы разрешите, агенты этого пространства смогут использовать её до перезапуска Ensemblr.

# The line that says which tab asked, when it isn't the one in front. $tab is the tab's title.
control-from-tab = Из вкладки «{ $tab }»

# What a merge reaches when its base isn't known. $branch is the branch's name.
control-target-into-base = { $branch } в базовую
# What a merge reaches: the branch and the base it merges into.
control-target-merge = { $branch } → { $base }

# The primary answer on a merge's card; keep it short.
control-approve-merge = Влить

# The permission card's primary answer; keep it short.
control-allow = Разрешить
# The permission card's secondary answer; keep it short.
control-deny = Отклонить

# The answer didn't reach the daemon.
control-not-sent = Не удалось отправить ответ. Повторите попытку.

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
control-action-merge-worktree = влить дочерний worktree и удалить файлы, которые git в нём игнорирует
control-action-discard-worktree = удалить дочерний worktree
control-action-kaneo-create-comment = прокомментировать задачу в Kaneo
control-action-kaneo-create-issue = создать задачу в Kaneo
control-action-kaneo-update-issue = обновить задачу в Kaneo
control-action-exit-plan-mode = отправить план на проверку

# The label of the Task that asks, in the dialog. Keep it short.
control-create-task = Задача
# The label of the Project the new Workspace goes into. Keep it short.
control-create-project = Проект
# The label of the new Workspace's name. Keep it short.
control-create-workspace = Новое пространство
