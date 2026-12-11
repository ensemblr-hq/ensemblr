## Agent control: failure notices and the confirmation card an agent's request opens.
# What the daemon says when agents can't reach Ensemblr's control layer.
control-failure-unavailable = Agenten erreichen Ensemblr gerade nicht.
# A confirmation answered or withdrawn before the user's answer arrived.
control-failure-unknown-confirmation = Diese Anfrage wurde schon beantwortet oder zurückgezogen.
# Who asks, as a sentence's subject: an agent whose tab the app doesn't know yet.
control-asker-unknown-tab = Ein Agent
# Who asks, as a sentence's subject: an agent running in a Workspace terminal.
control-asker-terminal = Ein Agent in einem Terminal
# The card's title. $who is the asker, $action what it wants to do ("merge the pull request").
control-title-write = { $who } möchte { $action }
# The card's title for a peer request. $who is the asker.
control-title-peer = { $who } möchte eine Peer-Unterhaltung starten
# The card's title for a frontier model. $who is the asker, $model the model's name.
control-title-frontier = { $who } möchte { $model } nutzen
# The card's title for a settings change. $who is the asker.
control-title-settings = { $who } möchte die Einstellungen von Ensemblr ändern
# Why Ensemblr asks, under the title.
control-why-write = Dieser Workspace fragt nach, bevor ein Agent darin etwas ändert.
# Why Ensemblr asks about a peer, under the title.
control-why-peer = Ein Peer ist ein zweiter Agent im selben Checkout, daher fragt Ensemblr immer nach.
# Why Ensemblr asks about a frontier model, under the title.
control-why-frontier =
    Es ist ein Frontier-Modell, das mehr kostet. Wenn Sie zustimmen, können Agenten in diesem Workspace es nutzen, bis Ensemblr neu startet.
# Why Ensemblr asks about a settings change, under the title.
control-why-settings = Ensemblr fragt immer nach, bevor ein Agent seine Einstellungen ändert.
# The line that says which tab asked, when it isn't the one in front. $tab is the tab's title.
control-from-tab = Aus dem Tab „{ $tab }“
# What a merge reaches when its base isn't known. $branch is the branch's name.
control-target-into-base = { $branch } in seine Basis
# What a merge reaches: the branch and the base it merges into.
control-target-merge = { $branch } → { $base }
# The primary answer on a merge's card; keep it short.
control-approve-merge = Mergen
# The primary answer when one setting changes; keep it short.
control-approve-change-setting = Einstellung ändern
# The primary answer when several settings change; keep it short. $count is more than one.
control-approve-change-settings = { $count } Einstellungen ändern
# The permission card's primary answer; keep it short.
control-allow = Erlauben
# The permission card's secondary answer; keep it short.
control-deny = Ablehnen
# The answer didn't reach the daemon.
control-not-sent = Ihre Antwort konnte nicht gesendet werden. Versuchen Sie es erneut.
# A setting's new value: its default.
control-value-default = Standard
# A switch's new value.
control-value-on = An
# A switch's new value.
control-value-off = Aus
# What an op does, as the rest of "wants to …": the op isn't in the table.
control-action-unknown = etwas in diesem Workspace ändern
# What an agent wants to do, as the rest of "wants to …".
control-action-spawn-chat-tab = einen Chat-Tab öffnen
control-action-start-conversation = eine Unterhaltung starten
control-action-send-follow-up = eine Folgenachricht an einen anderen Chat senden
control-action-message-concierge = an Concierge schreiben
control-action-close-tab = einen Chat-Tab schließen
control-action-start-terminal = ein Terminal starten
control-action-stop-terminal = ein Terminal stoppen
control-action-write-terminal = in ein Terminal tippen
control-action-run-queued = einen Befehl in der Rechenwarteschlange ausführen
control-action-cancel-job = einen Job der Rechenwarteschlange abbrechen
control-action-open-tab = einen Tab öffnen
control-action-focus-tab = einen Chat-Tab nach vorn holen
control-action-focus-dock-tab = ein Terminal nach vorn holen
control-action-focus-panel = ein Panel nach vorn holen
control-action-focus-workspace = zu einem anderen Workspace wechseln
control-action-create-workspace = einen Workspace erstellen
control-action-set-workspace-status = diesen Workspace im Board verschieben
control-action-merge-pull-request = den Pull- oder Merge-Request mergen
control-action-set-name = seinen Chat umbenennen
control-action-set-branch-name = den Branch umbenennen
control-action-set-summary = die Zusammenfassung seines Chats setzen
control-action-add-diff-comments = Review-Kommentare hinzufügen
control-action-resolve-diff-comments = Review-Kommentare auflösen
control-action-start-review = ein Review starten
control-action-linear-create-comment = ein Linear-Issue kommentieren
control-action-linear-create-issue = ein Linear-Issue anlegen
control-action-linear-update-issue = ein Linear-Issue aktualisieren
# A settings section's name, as Settings names it.
control-section-general = Allgemein
control-section-models = Modelle
control-section-providers = Anbieter
# Same as English.
control-section-git = Git
control-section-appearance = Darstellung
# Same as English.
control-section-concierge = Concierge
control-section-experimental = Experimentell
