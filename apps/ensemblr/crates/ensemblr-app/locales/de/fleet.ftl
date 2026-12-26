## The Fleet's words: the Settings section, "Add to My Fleet", Remove and what a Fleet route says when it fails.
fleet-section-title = Flotte
# The note under the Fleet section's title.
fleet-section-note = Rechner in Ihrer Flotte erreichen die Umgebungen der anderen ohne Anmeldung und teilen ihre Linear-, Kaneo- und Infisical-Konten, Secrets und die Issue-Zuordnungen jedes Repositorys. Jeder Rechner behält seinen eigenen Schlüssel.
# Heading of the card describing this computer.
fleet-this-title = Dieser Rechner
# Status when this Machine is in no Fleet.
fleet-not-joined = In keiner Flotte
# Explains how to join a Fleet.
fleet-not-joined-body = Treten Sie von einer per SSH erreichten Umgebung mit „Zu meiner Flotte hinzufügen“ bei. Beide Rechner erhalten einen Schlüssel und lernen die Adressen des anderen.
# Status when this Machine is in a Fleet.
fleet-in-fleet = In der Flotte
# Label before this Machine's key fingerprint.
fleet-fingerprint = Fingerabdruck { $fingerprint }
# Heading of the listening choice.
fleet-listen-title = Lauschen
# Listening choice: every network interface.
fleet-listen-all = Jede Schnittstelle
# Listening choice: only chosen addresses.
fleet-listen-chosen = Gewählte Adressen
# Listening choice: not listening.
fleet-listen-off = Aus
# Explains the "Every interface" choice.
fleet-listen-all-note = Jeder Rechner der Flotte kann sich verbinden, in jedem Netzwerk dieses Rechners.
# Explains the "Chosen addresses" choice.
fleet-listen-chosen-note = Nur diese Adressen nehmen Flottenverbindungen an.
# Explains the "Off" choice.
fleet-listen-off-note = Eingehende Verbindungen sind deaktiviert. Dieser Rechner kann die anderen weiterhin erreichen.
# Warning when "Chosen addresses" has no address ticked.
fleet-listen-none-chosen = Noch keine Adressen. Wählen Sie mindestens eine, sonst lauscht nichts.
# Label before the addresses this Machine listens on.
fleet-listening-on = Lauscht auf
# The disclosure that holds the port and the hostnames.
fleet-reach-title = Port und Hostnamen
# Label of the port field.
# Same as English.
fleet-port = Port
# Error under the port field when the typed port is not a number from 1 to 65535.
fleet-port-problem = Ein Port ist eine Zahl von 1 bis 65535.
# The port field while it is empty: the Channel picks one.
fleet-port-placeholder = Standard
# Heading of the hostnames list.
fleet-hostnames-title = Hostnamen
# Explains what hostnames are for.
fleet-hostnames-note = Namen, die andere Rechner probieren können, wenn sich eine Adresse ändert, etwa ein Name aus DNS oder einem Tailnet.
# Example hostname in the empty hostname field; keep it as a plausible example name.
# Same as English.
fleet-hostname-placeholder = mac-studio.tailnet.ts.net
# Button that adds a typed hostname; keep it short.
fleet-hostname-add = Hinzufügen
# Tooltip of the button that removes a hostname.
fleet-hostname-remove-tip = Diesen Hostnamen entfernen
# Shown when no hostname was added.
fleet-hostnames-none = Keine Hostnamen hinzugefügt.
# Heading of the list of Machines in the Fleet.
fleet-members-title = Mitglieder
# Shown when the Fleet has no other Machine.
fleet-members-none = Noch keine anderen Rechner.
# Badge on the row that is this Machine; keep it short.
fleet-member-you = Dieser Rechner
# A member's status: it answers.
fleet-member-reachable = Erreichbar
# A member's status: it doesn't answer.
fleet-member-unreachable = Nicht erreichbar
# A member's status while it is being checked.
fleet-member-checking = Prüft
# Label before the name of the Machine that added a member.
fleet-added-by = Hinzugefügt von { $name }
# A member's ⋯ button: its tooltip.
fleet-more = Weitere Aktionen
# Button that adds an Environment's computer to My Fleet.
fleet-add-to-fleet = Zu meiner Flotte hinzufügen
# Note shown on a Mac before the first add.
fleet-add-mac-note = Beim ersten Mal fragt macOS, ob eingehende Verbindungen erlaubt werden sollen. Erlauben Sie es, sonst erreichen die anderen Rechner diesen nicht.
# Button label while adding; keep it short.
fleet-adding = Fügt hinzu
# Tooltip of "Add to My Fleet".
fleet-add-tip = Beide Rechner treten der Flotte bei, und jeder lernt, wie er den anderen erreicht.
# Headline when adding failed; a reason may follow.
fleet-add-failed = Das Hinzufügen zur Flotte ist fehlgeschlagen.
# Toast after a Machine was removed.
fleet-removed-from-fleet = Aus der Flotte entfernt
# A member's status, and the reason a route fails, when the Fleet no longer admits it.
fleet-not-admitted = Nicht mehr in dieser Flotte
# Toast when removing failed.
fleet-remove-failed = Das Entfernen aus der Flotte ist fehlgeschlagen. Versuchen Sie es erneut.
# Toast when saving a Fleet setting failed.
fleet-save-failed = Das Speichern ist fehlgeschlagen. Versuchen Sie es erneut.
# Confirm button of the Remove dialog.
fleet-remove-ok = Aus Flotte entfernen
# Menu item that adds to My Fleet.
fleet-menu-add = Zu meiner Flotte hinzufügen
# Menu item that opens the Remove dialog.
fleet-menu-remove = Aus Flotte entfernen…
# Menu item that opens the Fleet section of Settings.
fleet-menu-settings = Flotte…
# Route line of an entry reached through the Fleet.
fleet-route-fleet = Über Ihre Flotte
# Route line of an entry with both routes. { $ssh } is the SSH route's text.
fleet-route-fleet-or-ssh = Über Ihre Flotte oder { $ssh }
# Remove dialog title. { $name } is the Machine's name.
fleet-remove-title = { $name } aus der Flotte entfernen?
# Remove dialog body. { $name } is the Machine's name.
fleet-remove-body = { $name } kann keine Umgebung hier mehr erreichen, bis der Rechner erneut beitritt.
# Remove dialog, after the body, when the Machine holds something shared. "It" is the Machine.
fleet-remove-forgets = Er verwirft, was Ihre Flotte teilt, sobald er davon erfährt.

# Remove dialog, last, when the Machine added others. { $added } is a comma-separated list of names.
fleet-remove-added = Der Rechner hat { $added } hinzugefügt. Diese bleiben, und die Flotte zählt sie weiter.
# Why "Add to My Fleet" failed; this computer has no keyring that can keep the key. { $machine } is the Machine's name.
fleet-add-no-keyring-here = { $machine } hat keinen Schlüsselbund, der seinen Flottenschlüssel aufbewahren kann. Öffnen Sie Einstellungen, Integrationen, wählen Sie { $choice } und fügen Sie den Rechner dann erneut hinzu.
# Why "Add to My Fleet" failed on another computer. { $machine } is its name; keep the command as is.
fleet-add-no-keyring-there = { $machine } hat keinen Schlüsselbund, der seinen Flottenschlüssel aufbewahren kann. Führen Sie auf { $machine } `ensemblr secrets use-file-store` aus und fügen Sie den Rechner dann erneut hinzu.
# The headline of a failed add, then the reason. { $reason } is a sentence.
fleet-add-failed-reason = Das Hinzufügen zur Flotte ist fehlgeschlagen. { $reason }
# A Fleet route failed: this Machine is in no Fleet.
fleet-tunnel-not-joined = Dieser Rechner ist noch in keiner Flotte.
# A Fleet route failed: no address answered. { $name } is the Machine, { $tried } the addresses tried.
fleet-tunnel-unreachable = Von { $name } kam unter { $tried } keine Antwort.
# A Fleet route failed: the other side runs another Fleet version. { $name } is the Machine, { $theirs } and { $ours } version numbers.
fleet-tunnel-version-theirs = { $name } braucht ein Update: Es spricht Flottenversion { $theirs }, diese Seite { $ours }.
# Same, when this Machine is the older one.
fleet-tunnel-version-ours = Dieser Rechner braucht ein Update: Er verwendet Flottenversion { $theirs }, diese Seite { $ours }.
# A Fleet route failed: the other Machine took too long. { $name } is the Machine.
fleet-tunnel-timeout = { $name } hat zu lange für die Antwort gebraucht.

# Remove dialog, the heading of what to do if the Machine is lost. { $name } is the Machine's name.
fleet-remove-lost = Wenn { $name } verloren geht

# Under that heading. "It" is the Machine; the steps are the rows below.
fleet-remove-lost-line = Der Rechner behält seine Kopien. So werden sie nutzlos.

# The step for every Linear account, beside their names.
fleet-remove-lost-linear = Trennen und erneut verbinden.

# The step for every Kaneo account.
fleet-remove-lost-kaneo = API-Schlüssel ersetzen oder die Sitzung in Kaneo beenden.

# The step for every Infisical Machine Identity.
fleet-remove-lost-infisical = Die Client-Secrets in Infisical ersetzen.

# The shared Secret rows, counted: a row's name, its step under it.
fleet-remove-lost-rows = { $count ->
        [one] { $count } geteiltes Secret
       *[other] { $count } geteilte Secrets
    }

# The step for the { $count } shared Secret rows.
fleet-remove-lost-rows-step = { $count ->
        [one] Den Wert an seiner Quelle ersetzen.
       *[other] Die Werte an ihrer Quelle ersetzen.
    }

fleet-shared-notice = Ihre Flotte teilt jetzt Linear-, Kaneo- und Infisical-Konten, Secrets und die Issue-Zuordnungen jedes Repositorys. Ein Secret, das sich zwischen Rechnern unterschied, bleibt auf jedem und ist als „Nur auf diesem Rechner“ markiert.
