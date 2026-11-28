## The chat tab strip: tab labels, menus, the tooltip, and each Session's notification.

# A draft tab's label, and a Session's label before it has a name; keep it short.
chat-tabs-new-chat = Neuer Chat
# The strip's new tab button.
chat-tabs-new-tab = Neuer Chat-Tab
# A tab's close button.
chat-tabs-close = Tab schließen
# A working sub-agent's tab menu says this beside its Close row, which can't be picked until the sub-agent is idle.
chat-tabs-close-working = Arbeitet
# A tab's menu: rename.
chat-tabs-rename = Umbenennen…
# The strip's accessible name.
chat-tabs-strip = Chat-Tabs
# The rename field's placeholder.
chat-tabs-rename-placeholder = Tab-Name
# The Closed tabs button's tooltip.
chat-tabs-closed-tabs = Geschlossene Tabs

# A preview tab's accessible name. $name is its file.
chat-tabs-preview = { $name }, Vorschau
# A preview tab's tooltip, after its file on the first line. $path is the file.
chat-tabs-preview-tip =
    { $path }
    Vorschau: Die nächste geöffnete Datei ersetzt sie. Doppelklick zum Behalten.

# The overflow menu's button; keep it short. $count is how many tabs it holds.
chat-tabs-more = { $count } weitere
# What a screen reader calls the overflow button. $more is its label, $marks what the hidden chats carry.
chat-tabs-more-name = { $more }. In den nicht angezeigten Chats: { $marks }

# A tab's tooltip while a Continue at reset is armed. $said is what failed, $continues when it sends.
chat-tabs-armed-line = { $said } · { $continues }
# A share of the context window, in a tab's tooltip. $percent is a whole percent.
chat-tabs-context = { $percent } % Kontext
# An unread tab's accessible name. $label is the tab's label.
chat-tabs-unread = { $label }, ungelesen

# A notice after a tab closed with messages still queued. $count is how many.
chat-tabs-dropped = { $count ->
    [one] Der Tab wurde geschlossen, seine eingereihte Nachricht ging verloren.
   *[other] Der Tab wurde geschlossen, seine { $count } eingereihten Nachrichten gingen verloren.
}

# A Session's notification body. $workspace is the Workspace's name.
chat-tabs-finished = Fertig in { $workspace }
# A Session's notification body when it asks a question.
chat-tabs-question = Hat eine Frage an Sie in { $workspace }
# A Session's notification body when it waits for an approval.
chat-tabs-approval = Braucht Ihre Genehmigung in { $workspace }
# A Session's notification body when its turn failed. $phrase says what failed.
# Same as English.
chat-tabs-failed = { $phrase } in { $workspace }
# A Session's notification body when its Harness went silent during a turn.
chat-tabs-not-responding = Reagiert nicht in { $workspace }

# The title of the confirmation before closing a tab.
chat-tabs-close-question = Diesen Tab schließen?
# The confirmation's button.
chat-tabs-close-anyway = Tab schließen
# What closing a tab loses, under the question: a running turn.
chat-tabs-loss-turn = Der Agent arbeitet noch. Beim Schließen endet seine Sitzung.
# What closing a tab loses: queued messages. $count is how many.
chat-tabs-loss-queued = { $count ->
    [one] Seine eingereihte Nachricht geht verloren.
   *[other] Seine { $count } eingereihten Nachrichten gehen verloren.
}
# What closing a tab loses: a message being written.
chat-tabs-loss-text = Die Nachricht, die Sie gerade schreiben, geht verloren.

# A Session branch's tab until its summary lands.
chat-tabs-branching = Verzweigt…
