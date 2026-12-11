## Agent control: failure notices and the confirmation card an agent's request opens.

# What the daemon says when agents can't reach Ensemblr's control layer.
control-failure-unavailable = Los agentes no pueden comunicarse con Ensemblr en este momento.
# A confirmation answered or withdrawn before the user's answer arrived.
control-failure-unknown-confirmation = Ya se respondió o retiró esa solicitud.

# Who asks, as a sentence's subject: an agent whose tab the app doesn't know yet.
control-asker-unknown-tab = Un agente
# Who asks, as a sentence's subject: an agent running in a Workspace terminal.
control-asker-terminal = Un agente en una terminal

# The card's title. $who is the asker, $action what it wants to do ("merge the pull request").
control-title-write = { $who } quiere { $action }
# The card's title for a peer request. $who is the asker.
control-title-peer = { $who } quiere iniciar una conversación paralela
# The card's title for a frontier model. $who is the asker, $model the model's name.
control-title-frontier = { $who } quiere usar { $model }
# The card's title for a settings change. $who is the asker.
control-title-settings = { $who } quiere cambiar la configuración de Ensemblr

# Why Ensemblr asks, under the title.
control-why-write = Este espacio de trabajo solicita aprobación antes de que un agente haga cambios.
# Why Ensemblr asks about a peer, under the title.
control-why-peer = Un agente paralelo trabaja en la misma copia de trabajo. Ensemblr siempre solicita aprobación.
# Why Ensemblr asks about a frontier model, under the title.
control-why-frontier =
    Es un modelo de vanguardia y cuesta más. Si lo apruebas, los agentes de este espacio de trabajo podrán usarlo hasta que Ensemblr se reinicie.
# Why Ensemblr asks about a settings change, under the title.
control-why-settings = Ensemblr siempre solicita aprobación antes de que un agente cambie su configuración.

# The line that says which tab asked, when it isn't the one in front. $tab is the tab's title.
control-from-tab = Desde la pestaña «{ $tab }»

# What a merge reaches when its base isn't known. $branch is the branch's name.
control-target-into-base = { $branch } en su rama base
# What a merge reaches: the branch and the base it merges into.
# Same as English.
control-target-merge = { $branch } → { $base }

# The primary answer on a merge's card; keep it short.
control-approve-merge = Fusionar
# The primary answer when one setting changes; keep it short.
control-approve-change-setting = Cambiar ajuste
# The primary answer when several settings change; keep it short. $count is more than one.
control-approve-change-settings = Cambiar { $count } ajustes

# The permission card's primary answer; keep it short.
control-allow = Permitir
# The permission card's secondary answer; keep it short.
control-deny = Denegar

# The answer didn't reach the daemon.
control-not-sent = No se pudo enviar tu respuesta. Vuelve a intentarlo.

# A setting's new value: its default.
control-value-default = Predeterminado
# A switch's new value.
control-value-on = Activado
# A switch's new value.
control-value-off = Desactivado

# What an op does, as the rest of "wants to …": the op isn't in the table.
control-action-unknown = hacer un cambio en este espacio de trabajo
# What an agent wants to do, as the rest of "wants to …".
control-action-spawn-chat-tab = abrir una pestaña de chat
control-action-start-conversation = iniciar una conversación
control-action-send-follow-up = enviar otro mensaje a un chat
control-action-message-concierge = enviar un mensaje a Concierge
control-action-close-tab = cerrar una pestaña de chat
control-action-start-terminal = iniciar una terminal
control-action-stop-terminal = detener una terminal
control-action-write-terminal = escribir en una terminal
control-action-run-queued = ejecutar un comando en la cola de ejecución
control-action-cancel-job = cancelar un trabajo de la cola de ejecución
control-action-open-tab = abrir una pestaña
control-action-focus-tab = poner una pestaña de chat en primer plano
control-action-focus-dock-tab = poner una terminal en primer plano
control-action-focus-panel = poner un panel en primer plano
control-action-focus-workspace = cambiar de espacio de trabajo
control-action-create-workspace = crear un espacio de trabajo
control-action-set-workspace-status = mover este espacio de trabajo en el tablero
control-action-merge-pull-request = fusionar la pull request o solicitud de fusión
control-action-set-name = cambiar el nombre de su chat
control-action-set-branch-name = cambiar el nombre de la rama
control-action-set-summary = guardar el resumen de su sesión
control-action-add-diff-comments = agregar comentarios de revisión
control-action-resolve-diff-comments = resolver comentarios de revisión
control-action-start-review = iniciar una revisión
control-action-linear-create-comment = comentar en una incidencia de Linear
control-action-linear-create-issue = crear una incidencia de Linear
control-action-linear-update-issue = actualizar una incidencia de Linear

# A settings section's name, as Settings names it.
# Same as English.
control-section-general = General
control-section-models = Modelos
control-section-providers = Proveedores
# Same as English.
control-section-git = Git
control-section-appearance = Apariencia
# Same as English.
control-section-concierge = Concierge
# Same as English.
control-section-experimental = Experimental
