## The chat tab strip: tab labels, menus, the tooltip, and each Session's notification.

# A draft tab's label, and a Session's label before it has a name; keep it short.
chat-tabs-new-chat = Nuova chat
# The strip's new tab button.
chat-tabs-new-tab = Nuova scheda della chat
# A tab's close button.
chat-tabs-close = Chiudi scheda
# A working sub-agent's tab menu says this beside its Close row, which can't be picked until the sub-agent is idle.
chat-tabs-close-working = Al lavoro
# A tab's menu: rename.
chat-tabs-rename = Rinomina…
# The strip's accessible name.
chat-tabs-strip = Schede della chat
# The rename field's placeholder.
chat-tabs-rename-placeholder = Nome della scheda
# The Closed tabs button's tooltip.
chat-tabs-closed-tabs = Schede chiuse

# A preview tab's accessible name. $name is its file.
chat-tabs-preview = { $name }, anteprima
# A preview tab's tooltip, after its file on the first line. $path is the file.
chat-tabs-preview-tip =
    { $path }
    Anteprima: il prossimo file aperto la sostituisce. Fai doppio clic per tenerla.

# The overflow menu's button; keep it short. $count is how many tabs it holds.
chat-tabs-more = Altre { $count }
# What a screen reader calls the overflow button. $more is its label, $marks what the hidden chats carry.
chat-tabs-more-name = { $more }. Nelle chat nascoste: { $marks }

# A tab's tooltip while a Continue at reset is armed. $said is what failed, $continues when it sends.
# Same as English.
chat-tabs-armed-line = { $said } · { $continues }
# A share of the context window, in a tab's tooltip. $percent is a whole percent.
chat-tabs-context = { $percent }% di contesto
# An unread tab's accessible name. $label is the tab's label.
chat-tabs-unread = { $label }, da leggere

# A notice after a tab closed with messages still queued. $count is how many.
chat-tabs-dropped = { $count ->
    [one] La scheda si è chiusa e il messaggio in coda è stato eliminato.
   *[other] La scheda si è chiusa e i { $count } messaggi in coda sono stati eliminati.
}

# A Session's notification body. $workspace is the Workspace's name.
chat-tabs-finished = Ha finito in { $workspace }
# A Session's notification body when it asks a question.
chat-tabs-question = Ha una domanda per te in { $workspace }
# A Session's notification body when it waits for an approval.
chat-tabs-approval = Attende la tua approvazione in { $workspace }
# A Session's notification body when its turn failed. $phrase says what failed.
# Same as English.
chat-tabs-failed = { $phrase } in { $workspace }
# A Session's notification body when its Harness went silent during a turn.
chat-tabs-not-responding = Non risponde in { $workspace }

# The title of the confirmation before closing a tab.
chat-tabs-close-question = Chiudere questa scheda?
# The confirmation's button.
chat-tabs-close-anyway = Chiudi scheda
# What closing a tab loses, under the question: a running turn.
chat-tabs-loss-turn = L’agente è ancora al lavoro. La chiusura ferma la sua sessione.
# What closing a tab loses: queued messages. $count is how many.
chat-tabs-loss-queued = { $count ->
    [one] Il messaggio in coda verrà eliminato.
   *[other] I { $count } messaggi in coda verranno eliminati.
}
# What closing a tab loses: a message being written.
chat-tabs-loss-text = Il messaggio che stavi scrivendo verrà eliminato.

# A Session branch's tab until its summary lands.
chat-tabs-branching = Creazione del ramo…
