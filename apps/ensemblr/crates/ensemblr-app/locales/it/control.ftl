## Agent control: failure notices and the confirmation card an agent's request opens.

# A confirmation answered or withdrawn before the user's answer arrived.
control-failure-unknown-confirmation = La richiesta ha già ricevuto una risposta o è stata ritirata.

# Who asks, as a sentence's subject: an agent whose tab the app doesn't know yet.
control-asker-unknown-tab = Un agente
# Who asks, as a sentence's subject: an agent running in a Workspace terminal.
control-asker-terminal = Un agente in un terminale

# The card's title. $who is the asker, $action what it wants to do ("merge the pull request").
control-title-write = { $who } vuole { $action }
# The card's title for a peer request. $who is the asker.
control-title-peer = { $who } vuole avviare una conversazione tra pari
# The card's title for a frontier model. $who is the asker, $model the model's name.
control-title-frontier = { $who } vuole usare { $model }
# The title of the dialog that asks when a Concierge Task creates a Workspace.
control-title-create-workspace = Creare uno spazio di lavoro per Concierge?

# Why Ensemblr asks, under the title.
control-why-write = Questo spazio di lavoro chiede conferma prima di qualsiasi modifica da parte di un agente.
# Why Ensemblr asks about a peer, under the title.
control-why-peer = Un agente alla pari lavora nello stesso checkout, quindi Ensemblr chiede sempre conferma.
# Why Ensemblr asks about a frontier model, under the title.
control-why-frontier =
    È un modello di frontiera con un costo più alto. Se approvi, gli agenti di questo spazio di lavoro potranno usarlo fino al riavvio di Ensemblr.

# The line that says which tab asked, when it isn't the one in front. $tab is the tab's title.
control-from-tab = Dalla scheda «{ $tab }»

# What a merge reaches when its base isn't known. $branch is the branch's name.
control-target-into-base = { $branch } nel suo branch di base
# What a merge reaches: the branch and the base it merges into.
# Same as English.
control-target-merge = { $branch } → { $base }

# The primary answer on a merge's card; keep it short.
control-approve-merge = Unisci

# The permission card's primary answer; keep it short.
control-allow = Consenti
# The permission card's secondary answer; keep it short.
control-deny = Nega

# The answer didn't reach the daemon.
control-not-sent = Impossibile inviare la risposta. Riprova.

# What an op does, as the rest of "wants to …": the op isn't in the table.
control-action-unknown = modificare qualcosa in questo spazio di lavoro
# What an agent wants to do, as the rest of "wants to …".
control-action-spawn-chat-tab = aprire una scheda della chat
control-action-start-conversation = avviare una conversazione
control-action-send-follow-up = inviare un messaggio successivo a un’altra chat
control-action-message-concierge = scrivere a Concierge
control-action-close-tab = chiudere una scheda della chat
control-action-start-terminal = avviare un terminale
control-action-stop-terminal = fermare un terminale
control-action-write-terminal = scrivere in un terminale
control-action-run-queued = eseguire un comando nella coda di calcolo
control-action-cancel-job = annullare un processo nella coda di calcolo
control-action-open-tab = aprire una scheda
control-action-focus-tab = portare in primo piano una scheda della chat
control-action-focus-dock-tab = portare in primo piano un terminale
control-action-focus-panel = portare in primo piano un pannello
control-action-focus-workspace = passare a un altro spazio di lavoro
control-action-create-workspace = creare uno spazio di lavoro
control-action-set-workspace-status = spostare questo spazio di lavoro sulla bacheca
control-action-merge-pull-request = unire la pull request o richiesta di merge
control-action-set-name = rinominare la sua chat
control-action-set-branch-name = rinominare il branch
control-action-set-summary = impostare il riepilogo della sua chat
control-action-add-diff-comments = aggiungere commenti di revisione
control-action-resolve-diff-comments = risolvere commenti di revisione
control-action-start-review = avviare una revisione
control-action-linear-create-comment = commentare un’issue Linear
control-action-linear-create-issue = creare un’issue Linear
control-action-linear-update-issue = aggiornare un’issue Linear
control-action-merge-worktree = unire un worktree figlio ed eliminare i file ignorati da Git al suo interno
control-action-discard-worktree = scartare un worktree figlio
control-action-kaneo-create-comment = commentare un’issue Kaneo
control-action-kaneo-create-issue = creare un’issue Kaneo
control-action-kaneo-update-issue = aggiornare un’issue Kaneo
control-action-exit-plan-mode = sottoporre un piano a revisione

# The label of the Task that asks, in the dialog. Keep it short.
control-create-task = Attività
# The label of the Project the new Workspace goes into. Keep it short.
control-create-project = Progetto
# The label of the new Workspace's name. Keep it short.
control-create-workspace = Nuovo spazio di lavoro
