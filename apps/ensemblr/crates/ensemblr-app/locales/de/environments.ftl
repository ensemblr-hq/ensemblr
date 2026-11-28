## Environments: Settings' pane, the Add dialog, ssh's questions, the version-mismatch screens and the sidebar's section.
# The line under the pane's title.
environments-pane-line = Die Computer, auf denen Ensemblr arbeitet. Jeder führt seine eigene Kopie von Ensemblr aus.
# The own Environment, on a Mac.
environments-this-machine-mac = Dieser Mac
# The own Environment, on Linux.
environments-this-machine-other = Dieser Computer
# The section holding the list.
environments-list-title = Ihre Computer
# The pane's add button.
environments-add = Umgebung hinzufügen…
# Its tooltip.
environments-add-tip = Per SSH mit einem anderen Computer verbinden
# What the own Environment's route says.
environments-route-own = Auf diesem Computer
# A fact value when nothing is known yet.
environments-unknown = Noch nicht bekannt
# The row's Reconnect button, an icon: its tooltip.
environments-reconnect = Neu verbinden
# The row's ⋯ button: its tooltip.
environments-more = Weitere Aktionen
# The ⋯ menu: show the log.
environments-show-log = Protokoll zeigen
# Hide it.
environments-hide-log = Protokoll ausblenden
# Edit the entry.
environments-edit = Bearbeiten…
# Remove the entry.
environments-remove = Entfernen…
# Nothing in the log yet.
environments-log-empty = Nichts anzuzeigen. Ensemblr dort hat noch nichts gemeldet.
# The empty list, under the own row.
environments-none-added = Noch keine weiteren Computer. Fügen Sie einen hinzu, um dort Agenten auszuführen und von hier aus daran zu arbeiten.
# What it explains.
environments-remove-body = Ensemblr verbindet sich nicht mehr damit. Auf diesem Computer ändert sich nichts: Seine Workspaces und Sitzungen bleiben, wo sie sind, und Sie können ihn wieder hinzufügen.
# Its button.
environments-remove-ok = Entfernen
# The Cancel button.
environments-cancel = Abbrechen
# How an Environment stands, as the chip says.
environments-state-ready = Verbunden
# Connecting.
environments-state-connecting = Verbindet
# Can't be reached.
environments-state-unreachable = Nicht erreichbar
# Needs an update.
environments-state-update = Update nötig
# Its title.
environments-add-title = Umgebung hinzufügen
# Its title while editing.
environments-edit-title = Umgebung bearbeiten
# What it is.
environments-add-body = Ensemblr meldet sich mit Ihrer eigenen SSH-Konfiguration an, daher funktioniert ein Host aus Ihrer ~/.ssh/config unverändert. Ensemblr muss auf jenem Computer installiert sein.
# Field label.
# Same as English.
environments-field-host = Host
# Its placeholder.
environments-field-host-placeholder = build-box oder build.example.com
# Field label.
environments-field-user = Benutzer
# Field label.
# Same as English.
environments-field-port = Port
# Placeholder.
# Same as English.
environments-field-optional = Optional
# Field label.
environments-field-key = Schlüsseldatei
# The key file's picker.
environments-key-choose = Wählen
# No key file.
environments-key-none = Standardschlüssel oder SSH-Agent verwenden
# The Advanced disclosure.
environments-advanced = Erweitert
# The remote command.
environments-field-command = Remote-Befehl
# Its note.
environments-field-command-note = Leer lassen, damit Ensemblr auf jenem Computer selbst gefunden wird.
# The connect button.
environments-connect = Verbinden
# While dialing.
environments-connecting = Verbindet…
# After a successful connection: the save button.
environments-save = Hinzufügen
# Save after editing.
environments-save-edit = Speichern
# Try again after a failure.
environments-try-again = Erneut versuchen
# The failure's title.
environments-failed = Verbindung nicht möglich
# What a form problem says.
environments-problem-host = Geben Sie einen Hostnamen oder eine Adresse ein.
# A host that ssh would read as an option.
environments-problem-host-dash = Ein Host darf nicht mit einem Bindestrich beginnen.
# A bad port.
environments-problem-port = Der Port ist eine Zahl von 1 bis 65535.
# A user that ssh would read as an option.
environments-problem-user = Ein Benutzer darf nicht mit einem Bindestrich beginnen.
# Their note.
environments-secret-note = Ensemblr reicht es an ssh weiter und speichert nichts, außer Sie wünschen es. Ensemblr sendet nichts an den anderen Computer.
# The remember switch.
environments-remember = Im Schlüsselbund merken
# The field's placeholder.
environments-secret-placeholder = Passwort
# The passphrase's.
# Same as English.
environments-passphrase-placeholder = Passphrase
# Submit.
environments-submit = Fortfahren
# A new host's title.
environments-host-key-title = Diesem Computer vertrauen?
# What it says above ssh's text.
environments-host-key-body = Sie haben sich mit diesem Computer noch nie verbunden. Prüfen Sie, ob der Fingerabdruck der erwartete ist.
# Its button.
environments-host-key-ok = Verbinden
# Other questions.
environments-other-title = ssh fragt
# Their field.
environments-other-placeholder = Antwort
# The mismatch screen's title.
environments-mismatch-title = Versionen passen nicht zusammen
# Its action.
environments-mismatch-retry = Erneut prüfen
# The switcher's tooltip; its label is the Environment's name.
environments-switch-tip = Computer für diese Einstellungen wählen
# A greyed switcher entry's tip.
environments-switch-offline = Nicht verbunden
# The Copy button's tooltip, beside the switcher.
environments-copy-tip = Diese Einstellungen auf einen anderen Computer kopieren
# The tooltip of a control that picks a file or folder on this computer,
# off while Settings edits another.
environments-pick-elsewhere = Geben Sie den Pfad auf jenem Computer ein: Diese Auswahl durchsucht nur diesen.
# The Environments section of the sidebar.
environments-section = Umgebungen
# A greyed row's line.
environments-cant-reach = Nicht erreichbar
# Its click.
environments-retry-now = Jetzt neu versuchen
## Sentences with names and counts.
# The row's Details disclosure, first part: the version, as in "Version 0.3.0 · 4 addresses · What ssh said". `$version` is the Environment's version.
# Same as English.
environments-details-version = Version { $version }
# The row's Details disclosure, last part: a link to what ssh printed.
environments-details-said = Was ssh gemeldet hat
# How many network addresses a Machine has, as in "1 address", "4 addresses".
environments-addresses = { $count ->
    [one] { $count } Adresse
   *[other] { $count } Adressen
}
# What the Remove dialog asks. `$name` is the Environment's name.
environments-remove-title = { $name } entfernen?
# The Duplicate state's chip. `$of` is the name of the Environment it repeats.
environments-state-duplicate = Dieselbe Umgebung wie { $of }
# The line after a good connection: what answered. `$machine` is its name, `$version` Ensemblr's version there.
environments-connected-line = Verbunden mit { $machine }, dort läuft Ensemblr { $version }.
# A password prompt's title. `$host` is the computer asking.
environments-password-title = Passwort für { $host }
# A passphrase prompt's title. `$file` is the key file.
environments-passphrase-title = Passphrase für { $file }
## The version-mismatch message, naming the older side.
# The other computer runs the older Ensemblr. `$machine` is its name.
environments-mismatch-environment = Auf { $machine } läuft ein älteres Ensemblr. Aktualisieren Sie Ensemblr dort.
# This app is the older side. `$machine` is the other computer's name.
environments-mismatch-app = Diese App ist älter als Ensemblr auf { $machine }. Aktualisieren Sie diese App.
# The other side said nothing about its version. `$machine` is its name.
environments-mismatch-unknown = Auf { $machine } läuft eine andere Version von Ensemblr. Aktualisieren Sie die ältere.
## What a failed dial says, in words; ssh's own text goes under it verbatim.
# The other computer's Ensemblr is older than this app. `$machine` is its name.
environments-dial-no-pipe = Das Ensemblr auf { $machine } ist älter als diese App. Aktualisieren Sie Ensemblr dort.
# The two sides are on different release channels. `$theirs` and `$ours` are channel names.
environments-dial-channel = Auf { $machine } läuft der Ensemblr-Kanal { $theirs }, diese App gehört zu { $ours }. Jeder Kanal erreicht nur seinen eigenen.
# ssh could not reach the computer. `$machine` is its name.
environments-dial-ssh = ssh konnte { $machine } nicht erreichen.
# Ensemblr would not start on the computer. `$machine` is its name.
environments-dial-pipe = Ensemblr konnte auf { $machine } nicht starten.
# Nothing listens on the computer's socket. `$machine` is its name.
environments-dial-socket = Auf { $machine } antwortet nichts.
## Settings' header and panes.
# In place of a pane while another Environment's settings are on their way. `$machine` is its name.
environments-reading = Liest die Einstellungen von { $machine }…
# In place of a pane while that Environment can't be reached. `$machine` is its name.
environments-unreachable = { $machine } ist nicht erreichbar. Seine Einstellungen erscheinen hier, sobald es verbunden ist.
## Fallbacks.
# The name of a Machine that has none yet.
environments-another-machine = Ein anderer Rechner
# The tooltip of the key file's clear button in the Add dialog.
environments-key-clear-tip = Standardschlüssel verwenden
