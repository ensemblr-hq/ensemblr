## The chat tab strip: tab labels, menus, the tooltip, and each Session's notification.

# A draft tab's label, and a Session's label before it has a name; keep it short.
chat-tabs-new-chat = Nuevo chat
# The strip's new tab button.
chat-tabs-new-tab = Nueva pestaña de chat
# A tab's close button.
chat-tabs-close = Cerrar pestaña
# A working sub-agent's tab menu says this beside its Close row, which can't be picked until the sub-agent is idle.
chat-tabs-close-working = Trabajando
# A tab's menu: rename.
chat-tabs-rename = Cambiar nombre…
# The strip's accessible name.
chat-tabs-strip = Pestañas de chat
# The rename field's placeholder.
chat-tabs-rename-placeholder = Nombre de la pestaña
# The Closed tabs button's tooltip.
chat-tabs-closed-tabs = Pestañas cerradas

# A preview tab's accessible name. $name is its file.
chat-tabs-preview = { $name }, vista previa
# A preview tab's tooltip, after its file on the first line. $path is the file.
chat-tabs-preview-tip =
    { $path }
    Vista previa. El siguiente archivo que abras la reemplazará. Haz doble clic para conservarla.

# The overflow menu's button; keep it short. $count is how many tabs it holds.
chat-tabs-more = { $count } más
# What a screen reader calls the overflow button. $more is its label, $marks what the hidden chats carry.
chat-tabs-more-name = { $more }. En los chats ocultos: { $marks }

# A tab's tooltip while a Continue at reset is armed. $said is what failed, $continues when it sends.
# Same as English.
chat-tabs-armed-line = { $said } · { $continues }
# A share of the context window, in a tab's tooltip. $percent is a whole percent.
chat-tabs-context = { $percent } % de contexto
# An unread tab's accessible name. $label is the tab's label.
chat-tabs-unread = { $label }, sin leer

# A notice after a tab closed with messages still queued. $count is how many.
chat-tabs-dropped = { $count ->
    [one] Al cerrar la pestaña se perdió su mensaje en cola.
   *[other] Al cerrar la pestaña se perdieron sus { $count } mensajes en cola.
}

# A Session's notification body. $workspace is the Workspace's name.
chat-tabs-finished = Terminó en { $workspace }
# A Session's notification body when it asks a question.
chat-tabs-question = Tiene una pregunta para ti en { $workspace }
# A Session's notification body when it waits for an approval.
chat-tabs-approval = Necesita tu aprobación en { $workspace }
# A Session's notification body when its turn failed. $phrase says what failed.
chat-tabs-failed = { $phrase } en { $workspace }
# A Session's notification body when its Harness went silent during a turn.
chat-tabs-not-responding = Sin respuesta en { $workspace }

# The title of the confirmation before closing a tab.
chat-tabs-close-question = ¿Cerrar esta pestaña?
# The confirmation's button.
chat-tabs-close-anyway = Cerrar pestaña
# What closing a tab loses, under the question: a running turn.
chat-tabs-loss-turn = El agente sigue trabajando. Al cerrar la pestaña se detendrá su sesión.
# What closing a tab loses: queued messages. $count is how many.
chat-tabs-loss-queued = { $count ->
    [one] Se perderá su mensaje en cola.
   *[other] Se perderán sus { $count } mensajes en cola.
}
# What closing a tab loses: a message being written.
chat-tabs-loss-text = Se perderá el mensaje que estabas escribiendo.

# A Session branch's tab until its summary lands.
chat-tabs-branching = Creando rama de sesión…
