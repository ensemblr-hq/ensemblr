## A Task's timeline: its status words, tool lines, Subagents, outputs and the Task view's header and controls.

# What a Subagent's card says when Claude gave it no description.
# Same as English.
timeline-subagent-undescribed = Subagent
# How many Subagents are running, in words.
timeline-subagents-running = { $count ->
    [one] { $count } Subagent läuft
   *[other] { $count } Subagents laufen
}

# The line under a file's name: what the Task did to it.
timeline-file-created = Erstellt
# The line under a file's name: what the Task did to it.
timeline-file-changed = Geändert
# The line under a file's name when the file isn't there any more.
timeline-file-missing = Fehlt

# The heading of the Work files section. $count is how many files there are.
timeline-work-files-heading = Arbeitsdateien ({ $count })

## The screen of a deleted Task.

# What the screen of a deleted Task says.
timeline-task-deleted = Diese Aufgabe wurde gelöscht
# The button on that screen, which closes the Task; keep it short.
timeline-deleted-back = Zurück

## The Outputs panel and its toggle.

# The tooltip of the header icon that shows the Outputs panel.
timeline-outputs-show = Ausgaben anzeigen
# The tooltip of the header icon that hides the Outputs panel.
timeline-outputs-hide = Ausgaben ausblenden
# The header icon's label while the panel is hidden. $count is how many Outputs there are.
timeline-outputs-toggle-count = Ausgaben { $count }
# The tooltip of an Output that lives on another Machine. $machine is its name, $path the file's path there.
timeline-output-on-machine-path = Auf { $machine }: { $path }
# The line under the name of an Output that lives on another Machine. $machine is its name.
timeline-output-on-machine = Auf { $machine }

## The Task view's timeline lines.

# The label of a printed command's output when the command has no name.
timeline-command-output = Befehlsausgabe
# A notice's link; keep it short.
timeline-open-network-settings = Netzwerkeinstellungen öffnen
# A notice's link; keep it short.
timeline-open-connectors = Connectors öffnen
# A notice's link that picks a stopped turn up again; keep it short.
timeline-continue = Fortsetzen
# The heading when the user declined to answer questions. $agent is the agent's name, $count how many questions it asked.
timeline-declined-questions = { $count ->
    [one] Sie haben die Frage von { $agent } abgelehnt
   *[other] Sie haben die Fragen von { $agent } abgelehnt
}
# The word on an approval line the user allowed.
timeline-approval-allowed = Erlaubt
# The word on an approval line the user denied.
timeline-approval-denied = Abgelehnt
# The word on an approval line that was withdrawn before the user answered.
timeline-approval-withdrawn = Zurückgezogen

## A Subagent's card, and a message that waits or was refused.

# What a Subagent's card says when it was stopped before it reported.
timeline-subagent-stopped = Gestoppt, bevor er etwas gemeldet hat.
# What a Subagent's card says while it has no result.
timeline-subagent-no-result = Noch kein Ergebnis.
# What the card of a Subagent that Concierge started says until it writes or does anything.
timeline-subagent-starting = Wird gestartet…
# What a held message says it waits for. $machine is the Machine's name.
timeline-held-for-machine = Wartet, bis { $machine } fertig ist
# What a held message says when it waits for a Machine the Task didn't name.
timeline-held-other-machine = Wartet, bis der andere Rechner fertig ist
# What a message held for this Task's own turn says.
timeline-held-here = Wartet, bis diese Aufgabe frei ist
# What a refused message says. $reason is why the daemon refused it.
timeline-not-sent = Nicht gesendet: { $reason }
# A refused message's button; keep it short.
timeline-retry = Erneut versuchen
# A refused message's button that sends it without the Folders this Machine hasn't mapped; keep it short.
timeline-send-without-it = Ohne Ordner senden
# A refused message's button that puts it back in the message box; keep it short.
timeline-edit = Bearbeiten
# The tooltip of that button.
timeline-edit-tip = Zurück ins Eingabefeld legen

## A failed turn.

# Under a failed turn: what to do next. Case: signing in helps.
timeline-failure-next-sign-in = Melden Sie sich an und senden Sie Ihre Nachricht erneut.
# Case: Pi, which is signed in from its own program. Keep pi and /login as they are.
timeline-failure-next-pi = Starten Sie pi in einem Terminal, geben Sie /login ein und senden Sie Ihre Nachricht erneut.
# Case: it failed on another Machine, where signing in has to happen. $agent is the agent's name.
timeline-failure-next-elsewhere = Melden Sie sich auf dem Rechner, auf dem dies lief, bei { $agent } an.
# Case: a rate limit or billing.
timeline-failure-next-plan = Prüfen Sie Tarif und Abrechnung und machen Sie dann weiter.
# Case: the message itself was declined.
timeline-failure-next-change = Ändern Sie Ihre Nachricht und senden Sie sie erneut.
# Case: sending the message again may work.
timeline-failure-next-again = Senden Sie Ihre Nachricht erneut.
# Case: the provider blocked the account. Details is the toggle under this line.
timeline-failure-next-blocked = Der Anbieter nennt den Grund unter „Details“. Senden Sie Ihre Nachricht nach der Behebung erneut.
# Case: the provider is down.
timeline-failure-next-wait = Senden Sie Ihre Nachricht gleich noch einmal.
# Case: the account may not use the model.
timeline-failure-next-model = Wählen Sie ein anderes Modell und senden Sie Ihre Nachricht erneut.
# Case: the conversation is too long.
timeline-failure-next-context = Kürzen Sie Ihre Nachricht oder beginnen Sie einen neuen Chat.
# Case: a limit, or the agent cancelled. Continue is the button under this line.
timeline-failure-next-continue = „Fortsetzen“ macht dort weiter, wo es stoppte.

## The permission card's buttons.

# The permission card's note while the Task is held back. $held is the reason without its final full stop.
timeline-permission-held = { $held }. Antworten Sie, sobald die Sitzung endet.
# The permission card's button that denies the call; keep it short.
timeline-permission-deny = Ablehnen
# The permission card's button that allows this one call, beside a lasting allow; keep it short.
timeline-permission-allow-once = Einmal erlauben
# The permission card's button that allows the call; keep it short.
timeline-permission-allow = Erlauben

## The Task view's menus, header and footer.

# A right-click menu's item that copies the selected text; keep it short.
timeline-menu-copy = Kopieren
# A right-click menu's item that selects all the text; keep it short.
timeline-menu-select-all = Alles auswählen
# The tooltip of the button in the Task header that opens its Access level, Approval mode and Grants.
timeline-reach-tip = Zugriffsstufe, Freigabemodus und Freigaben
# When an Approval mode stops to ask, in a few words; starts lowercase and follows the Access level's name.
timeline-approval-ask = fragt vor dem Handeln
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-auto = fragt vor dem endgültigen Löschen
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-never-ask = fragt nur bei Connectors
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-ask-line = Fragt vor dem Handeln
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-auto-line = Fragt vor dem endgültigen Löschen
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-never-ask-line = Fragt nur bei Connectors
# The error above the composer when the agent stopped. $agent is its name, $reason says why without a final full stop.
timeline-agent-stopped = { $agent } wurde gestoppt: { $reason }. Ihre nächste Nachricht startet ihn erneut.
# Who a Task was shared by when the name isn't known.
timeline-the-owner = Der Eigentümer
# The empty Task's invitation. $agent is the agent's name.
timeline-say-what-you-need = Sagen Sie, was Sie brauchen. { $agent } startet mit Ihrer ersten Nachricht.

# The history's line when the Task's Approval mode changed. $mode is its name.
timeline-notice-approval-mode = Freigabemodus auf { $mode } gestellt.
# The history's line when the Task's model changed. $model is its name.
timeline-notice-model = Modell auf { $model } gestellt.
# The history's line when the Task's thinking level changed. $level is its name.
timeline-notice-thinking-level = Denkstufe auf { $level } gestellt.
# The history's line when the Task's Access level changed. $access is its name.
timeline-notice-access-level = Zugriffsstufe auf { $access } gestellt.
# The history's line when a Folder was attached read and write. $path is the Folder's path.
timeline-notice-folder-attached = Ordner { $path } hinzugefügt.
# The history's line when a Folder was attached read only. $path is the Folder's path.
timeline-notice-folder-attached-read-only = Ordner { $path } hinzugefügt, nur lesen.
# The history's line when a Folder was made read only. $path is the Folder's path.
timeline-notice-folder-made-read-only = Ordner { $path } auf „Nur lesen“ gestellt.
# The history's line when a Folder was made read and write. $path is the Folder's path.
timeline-notice-folder-made-read-write = Ordner { $path } auf „Lesen und Schreiben“ gestellt.
# The history's line when a Folder was detached. $path is the Folder's path.
timeline-notice-folder-detached = Ordner { $path } entfernt.
# The history's line when the Task was archived.
timeline-notice-archived = Archiviert.
# The history's line when the Task came back from the archive.
timeline-notice-unarchived = Aus dem Archiv zurückgeholt.
# The history's line when the user stopped a turn.
timeline-notice-stopped = Angehalten.
