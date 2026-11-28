## The chat tab strip: tab labels, menus, the tooltip, and each Session's notification.

# A draft tab's label, and a Session's label before it has a name; keep it short.
chat-tabs-new-chat = Nouvelle discussion
# The strip's new tab button.
chat-tabs-new-tab = Nouvel onglet de discussion
# A tab's close button.
chat-tabs-close = Fermer l'onglet
# A working sub-agent's tab menu says this beside its Close row, which can't be picked until the sub-agent is idle.
chat-tabs-close-working = Au travail
# A tab's menu: rename.
chat-tabs-rename = Renommer…
# The strip's accessible name.
chat-tabs-strip = Onglets de discussion
# The rename field's placeholder.
chat-tabs-rename-placeholder = Nom de l'onglet
# The Closed tabs button's tooltip.
chat-tabs-closed-tabs = Onglets fermés

# A preview tab's accessible name. $name is its file.
chat-tabs-preview = { $name }, aperçu
# A preview tab's tooltip, after its file on the first line. $path is the file.
chat-tabs-preview-tip =
    { $path }
    Aperçu : le prochain fichier ouvert prend sa place. Double-cliquez pour le garder.

# The overflow menu's button; keep it short. $count is how many tabs it holds.
chat-tabs-more = { $count } de plus
# What a screen reader calls the overflow button. $more is its label, $marks what the hidden chats carry.
chat-tabs-more-name = { $more }. Dans les discussions non affichées : { $marks }

# A tab's tooltip while a Continue at reset is armed. $said is what failed, $continues when it sends.
# Same as English.
chat-tabs-armed-line = { $said } · { $continues }
# A share of the context window, in a tab's tooltip. $percent is a whole percent.
chat-tabs-context = { $percent } % de contexte
# An unread tab's accessible name. $label is the tab's label.
chat-tabs-unread = { $label }, non lu

# A notice after a tab closed with messages still queued. $count is how many.
chat-tabs-dropped = { $count ->
    [one] L'onglet s'est fermé, et son message en file avec lui.
   *[other] L'onglet s'est fermé, et ses { $count } messages en file avec lui.
}

# A Session's notification body. $workspace is the Workspace's name.
chat-tabs-finished = Terminé dans { $workspace }
# A Session's notification body when it asks a question.
chat-tabs-question = A une question pour vous dans { $workspace }
# A Session's notification body when it waits for an approval.
chat-tabs-approval = Attend votre approbation dans { $workspace }
# A Session's notification body when its turn failed. $phrase says what failed.
chat-tabs-failed = { $phrase } dans { $workspace }
# A Session's notification body when its Harness went silent during a turn.
chat-tabs-not-responding = Ne répond pas dans { $workspace }

# The title of the confirmation before closing a tab.
chat-tabs-close-question = Fermer cet onglet ?
# The confirmation's button.
chat-tabs-close-anyway = Fermer l'onglet
# What closing a tab loses, under the question: a running turn.
chat-tabs-loss-turn = L'agent travaille encore. Fermer l'onglet arrête sa session.
# What closing a tab loses: queued messages. $count is how many.
chat-tabs-loss-queued = { $count ->
    [one] Son message en file part avec lui.
   *[other] Ses { $count } messages en file partent avec lui.
}
# What closing a tab loses: a message being written.
chat-tabs-loss-text = Le message que vous étiez en train d'écrire part avec lui.

# A Session branch's tab until its summary lands.
chat-tabs-branching = Création de la branche…
