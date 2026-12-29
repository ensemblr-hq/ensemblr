automations-page-add = Hinzufügen
automations-page-add-pickup = Issue-Übernahme…
automations-page-add-command = Geplanter Befehl…
automations-page-add-pickup-button = Issue-Übernahme hinzufügen
automations-page-add-command-button = Geplanten Befehl hinzufügen
automations-page-add-own = Oder eigene hinzufügen
automations-page-factory = Factory einrichten
automations-page-add-factory = Factory einrichten
automations-page-factory-button = Einrichten
automations-page-factory-body = Agenten sichten Ihre Issues und öffnen für jedes, das bereit ist, einen Pull Request. Beim Einrichten öffnet sich in einem neuen Workspace ein Chat mit der fertigen Nachricht: Senden Sie sie ab, mergen Sie den Branch und schalten Sie dann hier die Übernahmen ein.
automations-page-creating = Workspace wird erstellt…
automations-page-runs-on = Läuft auf
automations-page-use-default = Standard verwenden ({ $machine })
automations-page-not-cloned-there = Dort nicht geklont
automations-page-change-default = Standard ändern…
automations-page-line-follows = Nutzt Ihren Standardrechner. Sie können einen anderen nur für dieses Repository wählen.
automations-page-line-own = Nur für dieses Repository gewählt. Ihr Standard ist { $machine }.
automations-page-line-own-alone = Nur für dieses Repository gewählt.
automations-page-line-no-remote = Ohne Git-Remote verwendet dieses Repository immer den Standard.
automations-page-line-no-remote-elsewhere = Ohne Git-Remote verwendet dieses Repository immer den Standard. { $machine } hat es nicht, also läuft nichts.
automations-page-line-same-issues = { $first } und { $second } nehmen dieselben Issues, aber { $second } läuft auf { $machine }. Nichts Neues startet, bis beide auf demselben Rechner laufen.
automations-page-line-stopping-shared = { $count ->
        [one] Startet auf { $to }, sobald { $from } die Arbeit an gemeinsamen Issues beendet hat.
       *[other] Startet auf { $to }, sobald { $from } die Arbeit an gemeinsamen Issues beendet haben.
    }
automations-page-line-no-fleet = Läuft auf diesem Rechner.
automations-page-line-outside = { $machine } ist nicht in Ihrer Flotte. Er führt aus, was Sie hier einschalten, egal was Sie für die anderen wählen.
automations-page-line-none = Kein Rechner gewählt, also läuft nichts.

# Under Runs on: the Machine the user chose for this repository alone was removed from the Fleet.
automations-page-line-removed = Der für dieses Repository gewählte Rechner gehört nicht mehr zu Ihrer Flotte. Wählen Sie einen anderen.
automations-page-line-unreachable = { $machine } ist nicht erreichbar. Womöglich laufen dort noch Automatisierungen.
automations-page-line-outdated = { $machine } braucht ein Ensemblr-Update, bevor er das ausführen kann.
automations-page-line-stopping = { $count ->
        [one] Startet auf { $to }, sobald { $from } die Arbeit hier beendet hat.
       *[other] Startet auf { $to }, sobald { $from } die Arbeit hier beendet haben.
    }
automations-page-line-asking = { $machine } fragt erst die Flotte und startet dann.
automations-page-line-not-cloned = Dieses Repository ist nicht auf { $machine }. Erstellen Sie dort einen Workspace, um es zu klonen.
automations-page-new-workspace = Neuer Workspace
automations-page-issues-from = Issues aus
automations-page-edit-in-issues = Unter „Issues“ bearbeiten
# Same as English.
automations-page-source = { $names } · { $tracker }
automations-page-pickups = Issue-Übernahmen
automations-page-commands = Geplante Befehle
automations-page-marked = Issues mit Markierung { $marker }
automations-page-not-merged = Nicht gemergt. Committen und mergen Sie { $workspace }, dann einschalten.
automations-page-open = { $workspace } öffnen
automations-page-off = Aus. Zum Ausführen einschalten.
automations-page-off-no-machine = Aus. Wählen Sie zuerst einen Rechner.
automations-page-off-connecting = Aus. Verbindung zu { $machine } wird hergestellt.
automations-page-off-unreachable = Aus.
automations-page-off-outdated = Aus. { $machine } braucht ein Update.
automations-page-off-not-cloned = Aus. Dieses Repository ist nicht auf { $machine }.
automations-page-command-changed = Der Befehl wurde geändert. Prüfen und dann einschalten.
automations-page-prompt-changed = Status oder Prompt geändert. Prüfen und dann einschalten.
automations-page-links-changed = Die Issue-Verknüpfungen wurden geändert. Oben prüfen, dann einschalten.
automations-page-repository-changed = Das Repository wurde geändert. Prüfen und dann einschalten.
automations-page-no-machine = Kein Rechner gewählt.
automations-page-connecting = Verbindung zu { $machine } wird hergestellt.
automations-page-unreachable = { $machine } ist nicht erreichbar.
automations-page-outdated = { $machine } braucht ein Update.
automations-page-waiting = Wartet auf das Anhalten von { $machines }.
automations-page-held = Wartet: siehe „Läuft auf“.
automations-page-not-cloned = Dieses Repository ist nicht auf { $machine }.
automations-page-signed-out = { $machine } ist nicht bei { $tracker } angemeldet.
automations-page-signed-out-command = { $machine } ist nicht bei { $tracker } angemeldet. Führen Sie dies auf { $machine } aus:
automations-page-connect = { $tracker } verbinden
automations-page-cli-missing = { $cli } ist auf { $machine } nicht installiert.
automations-page-install-cli = { $cli } installieren
automations-page-no-source = Keine Issues zu übernehmen: Nichts ist verknüpft.
automations-page-link-issues = Issues verknüpfen
automations-page-unknown-marker = Kein Status oder Label heißt { $marker }.
automations-page-failed = Vor { $ago } fehlgeschlagen.
automations-page-failed-exit = Vor { $ago } fehlgeschlagen: Exit { $code }.
automations-page-failed-reason = Vor { $ago } fehlgeschlagen: { $reason }
automations-page-running = Läuft seit { $span }.
automations-page-started = Vor { $ago }: { $count } gestartet
automations-page-none-ready = Vor { $ago }: kein Issue bereit
automations-page-checked = Vor { $ago }: auf Archivierbares geprüft
automations-page-next = Nächster Lauf in { $span }
automations-page-edit = Bearbeiten…
automations-page-show-run = Lauf anzeigen
automations-page-runs = Läufe…
automations-page-took = Dauerte { $span }
automations-page-remove-body = Damit wird die Automatisierung aus der settings.toml von { $workspace } entfernt. Sie läuft weiter, bis dieser Branch gemergt ist.
automations-page-remove-body-new = Damit wird die Automatisierung in einem neuen Workspace aus der settings.toml entfernt. Sie läuft weiter, bis dieser Branch gemergt ist.
automations-page-form-command-title = Geplanten Befehl hinzufügen
automations-page-form-command = Befehl
automations-page-form-timeout = Stoppt nach
automations-page-form-save-in = Speichern in
automations-page-form-new-workspace = Neuer Workspace
automations-page-form-next = Weiter: den Branch committen und mergen, dann hier einschalten.
automations-page-form-next-in = Weiter: { $workspace } committen und mergen, dann hier einschalten.
automations-page-form-again = Weiter: den Branch committen und mergen, dann hier erneut einschalten. Bis dahin bleibt sie aus.
automations-page-form-again-in = Weiter: { $workspace } committen und mergen, dann hier erneut einschalten. Bis dahin bleibt sie aus.
automations-page-problem-command = Geben Sie einen Befehl ein.
automations-page-problem-timeout = Ganze Zahl und s, m oder h, z. B. 1h.
automations-page-busy = Ein Workspace dieses Repositorys wird gerade erstellt. Versuchen Sie es gleich erneut.
# In Edit, when the merged block changed under the dialog.
automations-page-form-base-changed = { $name } hat sich auf dem Basis-Branch geändert, nachdem Sie dies geöffnet haben. Nichts wurde gespeichert. Speichern Sie erneut, um die Änderung durch Ihre Version zu ersetzen.
# In Edit, when the Workspace saved in holds neither the merged block nor the one shown.
automations-page-form-other-block = { $workspace } enthält eine andere Version von { $name }. Nichts wurde gespeichert. Speichern Sie stattdessen unter „Neuer Workspace“.
# After Remove or Keep, when its Workspace went meanwhile.
automations-page-target-gone = { $workspace } wurde archiviert oder entfernt, daher wurde nichts geändert.
automations-page-at-once = Issues gleichzeitig
automations-page-at-once-line = An wie vielen Issues eines Repositorys ein Rechner arbeitet.
automations-page-repositories = Repositorys
automations-page-cant-run = Kann nicht ausgeführt werden: { $cause }
automations-page-failing = Schlägt fehl
automations-page-at-work = { $count } in Arbeit
automations-page-turned-off = Ausgeschaltet
automations-page-idle = Inaktiv
automations-page-missing = { $machines } nicht erreichbar. Repositorys, die nur dort liegen, fehlen.
automations-page-none = Noch kein Repository hat Automatisierungen.
automations-page-none-hint = Fügen Sie eine auf der Seite „Automatisierungen“ eines Repositorys hinzu.
automations-page-runs-title = Läufe von { $name }
automations-page-runs-reading = Läufe werden gelesen…
automations-page-runs-kept = Die letzten 50 Läufe werden aufbewahrt.
automations-page-runs-log = Log anzeigen
automations-page-today = Heute
automations-page-yesterday = Gestern
automations-page-runs-span = { $from } bis { $to }
automations-page-runs-empty =
    { $count ->
        [one] { $count } Lauf, kein Issue war bereit
       *[other] { $count } Läufe, kein Issue war bereit
    }
automations-page-runs-started = Gestartet: { $count }
automations-page-runs-left-out = { $count ->
        [one] { $count } Issue übersprungen
       *[other] { $count } Issues übersprungen
    }
automations-page-runs-ended = { $outcome }: { $reason }
automations-page-source-file = { $names } · { $tracker } · aus `settings.toml`
automations-page-source-own = { $names } · { $tracker } · Ihre eigene Liste
automations-page-stopped = Angehalten: siehe „Läuft auf“.
automations-page-cant-run-see = Kann nicht ausgeführt werden: öffnen, um den Grund zu sehen
automations-page-signed-out-skipped = { $machine } ist nicht bei { $tracker } angemeldet, daher werden { $tracker }-Issues übersprungen.
automations-page-signed-out-skipped-command = { $machine } ist nicht bei { $tracker } angemeldet, daher werden { $tracker }-Issues übersprungen. Führen Sie dies auf { $machine } aus:
automations-page-cli-missing-skipped = { $cli } ist auf { $machine } nicht installiert, daher werden { $tracker }-Issues übersprungen.
automations-page-repositories-line = Öffnen Sie eines, um zu ändern, wo seine Automatisierungen laufen.
automations-page-open-automations-of = Automatisierungen von { $repository } öffnen
automations-page-show-all = Alles zeigen
automations-page-show-less = Weniger zeigen
automations-page-started-of = Vor { $ago }: { $started } von { $count } gestartet
automations-page-runs-started-of = Gestartet: { $started } von { $count }
automations-page-shares-issues = Es nimmt dieselben Issues wie { $repository }, das auf { $machine } läuft.
automations-page-form-issues-from = Issues aus { $sources }
automations-page-form-no-source = Noch sind keine Issues verknüpft.
