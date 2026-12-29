## The composer: placeholders, the send key hint, the tray, the queue, the popups, the model picker and the context gauge.
# The empty field, in a draft tab and a Session's alike.
# $forge is github, gitlab or other; the field names the Project's own request kind.
chat-composer-placeholder = { $forge ->
    [github] Nachricht an den Agenten. @ für Datei oder Chat, # für ein Issue oder einen Pull-Request, / für Befehle, ! für eine Shell
    [gitlab] Nachricht an den Agenten. @ für Datei oder Chat, # für ein Issue oder einen Merge-Request, / für Befehle, ! für eine Shell
   *[other] Nachricht an den Agenten. @ für Datei oder Chat, # für ein Issue oder einen Pull- oder Merge-Request, / für Befehle, ! für eine Shell
}
# The line in the box while the draft is a `!` shell command.
chat-composer-shell-cue = Läuft in einem neuen Terminal im Dock. Der Agent sieht zu.
# Send's tooltip while the draft is a `!` shell command.
chat-composer-run-in-dock = Im Dock ausführen
# Send with a `!` and no command after it.
chat-composer-shell-empty = Geben Sie nach dem ! einen Befehl ein und senden Sie dann.
# The composer's accessible name.
chat-composer-field = Nachricht
# The Send button.
chat-composer-send = Senden
# The Stop button.
chat-composer-stop = Stopp
# Stop's tooltip.
chat-composer-stop-tooltip = Turn stoppen
# The attach button's tooltip.
chat-composer-attach = Dateien anhängen
# A tray item's remove button.
chat-composer-remove = Entfernen
# An attachment chip's tooltip while the daemon stores it.
chat-composer-still-attaching = Lässt sich öffnen, sobald es angehängt ist
# The opened tray's way back to two rows.
chat-composer-fewer-attachments = Weniger zeigen
# The tooltip on the problem strip's close button.
chat-composer-dismiss = Verwerfen
# A token's mark while the daemon stores it.
chat-composer-storing = Hängt an…
# The `#` popup with neither Linear nor GitHub to ask.
chat-composer-no-tracker = Kein Issue-Tracker verbunden
# The `#` popup when no issue or pull request matches.
chat-composer-no-issues = Keine Issues, Pull- oder Merge-Requests gefunden
# The `#` popup while the daemon looks for issues and pull requests.
chat-composer-listing-issues = Sucht Issues sowie Pull- oder Merge-Requests…
# The `/` popup when what was typed matches none.
chat-composer-no-commands = Keine Slash-Befehle gefunden
# The `/` popup when the agent listed none to match.
chat-composer-none-listed = Dieser Agent hat keine Slash-Befehle gemeldet
# The `/` popup while the daemon looks up the agent's commands.
chat-composer-listing-commands = Sucht Slash-Befehle…
# The `@` popup with nothing to list.
chat-composer-no-files = Keine Dateien gefunden
# The `@` popup when the search failed.
chat-composer-search-failed = Dateisuche fehlgeschlagen
# The `@` popup while the index is still being built and nothing matched yet.
chat-composer-indexing-none = Indexiert die Dateien: noch keine Treffer
# The `@` popup while the index is still being built.
chat-composer-indexing = Indexiert noch: Es können mehr Dateien passen
# The `@` popup past the index's cap.
chat-composer-capped = Nur ein Teil dieses Worktrees ist indexiert
# Why something couldn't go to the daemon.
chat-composer-not-connected = Nicht mit dem Daemon verbunden, daher wurde nichts gesendet.
# Send while an attachment is still on its way.
chat-composer-still-storing = Warten Sie, bis die Anhänge fertig sind, und senden Sie dann.
# A file on this computer that couldn't be read to send to another one.
chat-composer-unreadable = Die Datei konnte zum Senden nicht gelesen werden.
# A folder dropped on a chat whose Workspace is on another computer.
chat-composer-folder-remote = An einen Workspace auf einem anderen Computer können Sie nur Ordner von dort anhängen. Einzelne Dateien können Sie auch von hier anhängen.
# A pasted picture that couldn't be kept.
chat-composer-picture-unkept = Das eingefügte Bild konnte nicht gespeichert werden.
# An attachment refused while its Workspace moves to another Environment.
chat-composer-switching = Während der Workspace die Umgebung wechselt, lässt sich nichts anhängen. Versuchen Sie es danach erneut.
# Edit on a queued message that has already left the queue.
chat-composer-queued-gone = Diese Nachricht ist nicht mehr in der Warteschlange. Ihr Entwurf bleibt unverändert.
# A message refused because the Workspace blocks follow-ups.
chat-composer-blocked = Ein Turn läuft und Folgenachrichten warten auf sein Ende. Senden Sie dann erneut oder nutzen Sie „Jetzt senden“.
# Retry or Edit prompt on a turn whose prompt the window no longer holds.
chat-composer-prompt-gone = Der Prompt dieses Turns ist nicht geladen. Scrollen Sie dorthin und versuchen Sie es erneut.
# The Continue recovery button label.
chat-composer-continue = Fortfahren
# The strip's word on a queue a stop or a failure held.
chat-composer-parked = Angehalten: Der Turn wurde gestoppt. „Fortsetzen“ sendet sie der Reihe nach.
# Resume.
chat-composer-resume = Fortsetzen
# A queued message's buttons.
chat-composer-edit-queued = Bearbeiten
# Send a queued message at once, out of its turn.
chat-composer-send-queued-now = Jetzt senden
# A queued message's grip.
chat-composer-drag-queued = Zum Umsortieren ziehen
# The model picker's button when the tab runs on the Harness's default.
chat-composer-default-model = Standardmodell
# The model picker's accessible name.
chat-composer-pick-model = Modell wählen
# The catalogue not there yet.
chat-composer-no-models = Modelle laden, sobald der Daemon antwortet
# The gauge's popover title.
chat-composer-context = Kontextfenster
# The gauge of a window that was never measured.
chat-composer-not-measured = Noch nicht gemessen
# Before an empty chat's suggested summaries of the Workspace's earlier chats.
chat-composer-earlier-chats = Frühere Chats
# An attachment chip's tooltip: what a click on it opens. $name is the attachment.
chat-composer-open-attachment = { $name } öffnen
# A folder chip's tooltip: a click shows it in the file manager.
chat-composer-reveal-attachment = { $name } im Dateimanager zeigen
# A Linear issue chip's tooltip: a click opens it in the Issues view.
chat-composer-open-in-linear = { $name } in Linear öffnen
# A GitHub issue or pull request chip's tooltip.
chat-composer-open-in-browser = { $name } im Browser öffnen
# A Session chip's tooltip: a click brings its tab to the front.
chat-composer-show-chat = Zu { $name }
# A terminal chip's tooltip: a click shows it in the Dock.
chat-composer-show-terminal = { $name } im Dock zeigen
# The tray's count of the cards past its two rows; keep it short.
chat-composer-more-attachments = +{ $count } weitere
# A `#` row's tag for an issue that is closed. $forge is github, gitlab or other; GitHub and GitLab are product names.
chat-composer-issue-closed-tag = { $forge ->
    [github] Geschlossenes GitHub-Issue
    [gitlab] Geschlossenes GitLab-Issue
   *[other] Geschlossenes Issue
}
# A `#` row's tag for a Linear issue when its organization has no name; Linear is a product name.
# Same as English.
chat-composer-linear = Linear
# A `#` row's tag for a Linear issue: its organization, a dot and its state as its team names it.
chat-composer-linear-tag = { $organization } · { $state }
# A `#` row's tag for a pull request, which says its state in words as its mark does in shape.
chat-composer-pull-request = { $forge ->
    [gitlab] Merge-Request
   *[other] Pull Request
}
chat-composer-pull-request-draft = { $forge ->
    [gitlab] Merge-Request-Entwurf
   *[other] Pull-Request-Entwurf
}
chat-composer-pull-request-merged = { $forge ->
    [gitlab] Gemergter Merge-Request
   *[other] Gemergter Pull Request
}
chat-composer-pull-request-closed = { $forge ->
    [gitlab] Geschlossener Merge-Request
   *[other] Geschlossener Pull Request
}
# An `@` row's tag for another Session: what it is in its delegation tree, and whether its tab is closed.
# Same as English.
chat-composer-tag-chat = Chat
chat-composer-tag-chat-closed = Geschlossener Chat
# Same as English.
chat-composer-tag-manager = Manager
chat-composer-tag-manager-closed = Geschlossener Manager
# Same as English.
chat-composer-tag-leaf = Leaf
chat-composer-tag-leaf-closed = Geschlossenes Leaf
# The queue's strip, over its messages. $count is how many.
chat-composer-queued = { $count ->
    [one] { $count } Nachricht in der Warteschlange
   *[other] { $count } Nachrichten in der Warteschlange
}
# Why another Harness's model is disabled once a Session has sent. $model is the model.
chat-composer-other-harness = Starten Sie einen neuen Chat, um { $model } zu nutzen
# A thinking level's name.
chat-composer-level-low = Niedrig
chat-composer-level-medium = Mittel
chat-composer-level-high = Hoch
chat-composer-level-xhigh = Sehr hoch
# Same as English.
chat-composer-level-max = Max
# The send key's hint when Enter sends.
chat-composer-send-hint-enter = ↵ senden · ⇧↵ neue Zeile
# The send key's hint when the secondary key sends. $key is the key glyph, ⌘↵ or Ctrl+↵.
chat-composer-send-hint-mod-enter = { $key } senden · ↵ neue Zeile
# Send's tooltip when a plain click starts a turn.
chat-composer-send-does-start = Senden
# Send's tooltip when a plain click steers the running turn.
chat-composer-send-does-steer = In den laufenden Turn senden. Einreihen mit ⌥↵
# Send's tooltip when a plain click queues the message.
chat-composer-send-does-queue = Für nach diesem Turn einreihen. Jetzt senden mit ⌘⇧↵
# Send's tooltip when follow-ups wait for the turn.
chat-composer-send-does-refuse = Folgenachrichten warten auf das Ende des Turns. Jetzt senden mit ⌘⇧↵
# Tokens used of the window's, in the gauge's popover. $used and $window are formatted counts.
chat-composer-tokens = { $used } von { $window }
# The share used, as the gauge's button shows it; keep it short.
chat-composer-percent = { $percent } %
# The share used, in the gauge's popover.
chat-composer-percent-used = { $percent } % genutzt
# The gauge's tooltip and accessible name when the window was never measured.
chat-composer-gauge-unmeasured = Kontextfenster: noch nicht gemessen
# The gauge's tooltip and accessible name. $percent is the share used.
chat-composer-gauge = Kontextfenster: { $percent } % genutzt
# A suggested summary's tooltip. $title is its whole title, $ago how old it is.
chat-composer-attach-summary = Zusammenfassung von „{ $title }“ anhängen, gespeichert { $ago }
# Send's tooltip. $does is what a click does, $hint the key hint.
chat-composer-send-tip = { $does } · { $hint }
# A problem strip's sentence with the Harness's reason after it. $sentence has no final full stop.
chat-composer-with-reason = { $sentence }: { $reason }
chat-composer-open-in-kaneo = { $name } in Kaneo öffnen
chat-composer-open-in-issues = { $name } in der Issues-Ansicht öffnen
