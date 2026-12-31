## Settings > Diagnostics: the daemon, the agents, this machine, storage and logs.

# Line under the pane's top, beside the Refresh button.
diagnostics-intro = Was Concierge, seine Harnesses und dieser Rechner gerade melden.

# Button that reads the diagnostics again; keep it short.
diagnostics-refresh = Aktualisieren

# Alert when the diagnostics couldn't be read. { $reason } is why.
diagnostics-read-failed = Die Diagnose konnte nicht gelesen werden: { $reason }

# Row label: the daemon (the background service) and, in Logs, where its log goes.
diagnostics-row-daemon = Hintergrunddienst

# Row label: a version number.
# Same as English.
diagnostics-row-version = Version

# Row label: how long the daemon has run.
diagnostics-row-running-for = Laufzeit

# Row label: the daemon's process.
diagnostics-row-process = Prozess

# Row value: the daemon's process id. { $pid } is the number.
diagnostics-process-pid = PID { $pid }

# Row label: the daemon's socket path.
# Same as English.
diagnostics-row-socket = Socket

# Button that restarts the daemon's service; keep it short.
diagnostics-restart-service = Dienst neu starten

# Button that cancels a restart waiting for working Tasks; keep it short.
diagnostics-cancel = Abbrechen

# Note above the command that restarts the daemon from a terminal; it ends in a colon because the command follows.
diagnostics-restart-note = Wartet, bis laufende Aufgaben fertig sind, wie dieser Befehl im Terminal:

# Row label: the program a Harness runs.
diagnostics-row-program = Programm

# Row label: whether a Harness is signed in.
diagnostics-row-signed-in = Angemeldet

# Row label: a sign-in the daemon started.
diagnostics-row-sign-in = Anmeldung

# Status word when Claude Code isn't found; one or two words.
diagnostics-not-found = Nicht gefunden

# Reason under "Not found" for Claude Code. "claude" is the program's name.
diagnostics-not-found-reason = Installieren Sie Claude Code oder legen Sie claude in Ihren PATH.

# Row label: the sandbox that confines Tasks.
# Same as English.
diagnostics-row-sandbox = Sandbox

# Row label: the Wayland layer shell (Linux only).
diagnostics-row-layer-shell = Layer-Shell

# Row label: the display server, Wayland or X11 (Linux only).
diagnostics-row-display-server = Anzeigeserver

# Row label for the global hotkey on macOS.
diagnostics-row-hotkey-macos = Globales Kürzel

# Row label for the global hotkey on Linux: the GlobalShortcuts portal.
diagnostics-row-hotkey-linux = GlobalShortcuts-Portal

# Section title: what this computer supports.
diagnostics-section-machine = Dieser Rechner

# Section title: the login shell's environment.
diagnostics-section-environment = Umgebung

# Line under the Environment title.
diagnostics-environment-line = Jeder Agent läuft mit der Umgebung Ihrer Login-Shell. Die Diagnose zeigt nur deren PATH.

# Row value when the daemon found no login shell PATH. PATH is the environment variable's name.
diagnostics-path-none = Der eigene PATH des Daemons: Er hat keinen PATH der Login-Shell gefunden.

# Section title: where Concierge keeps its data.
diagnostics-section-storage = Speicher

# Size line under a storage path when the size couldn't be read.
diagnostics-storage-unmeasured = Größe nicht ermittelbar

# Button that opens the folder holding Concierge's data in the file manager.
diagnostics-open-data-folder = Datenordner öffnen

# Storage row label: the database.
diagnostics-storage-database = Datenbank

# Storage row label: the Projects folder.
diagnostics-storage-projects = Projekte

# Storage row label: the Scratch folder.
# Same as English.
diagnostics-storage-scratch = Scratch

# Section title: where the logs go.
diagnostics-section-logs = Protokolle

# Tooltip on the button that copies the daemon's log path.
diagnostics-copy-path = Pfad kopieren

# Where the daemon's log goes when it writes to standard error.
diagnostics-log-stderr = Standardfehlerausgabe des Prozesses, der den Daemon gestartet hat.

# Where the daemon's log goes before the daemon has answered.
diagnostics-log-pending = Erscheint, sobald der Daemon antwortet.

# Row label: the app's own log.
diagnostics-row-this-app = Diese App

# Where the app's log goes on Linux; it ends in a colon because a command follows.
diagnostics-app-log-journal = Standardfehlerausgabe. Bei einem Start vom Desktop landet sie meist im Journal Ihrer Sitzung:

# Where the app's log goes on macOS; it ends in a colon because a command follows.
diagnostics-app-log-macos = Standardfehlerausgabe, die macOS nicht aufbewahrt. Beenden Sie zum Lesen Concierge und starten Sie es im Terminal:

# Button that copies the whole diagnostics report to the clipboard.
diagnostics-copy-diagnostics = Diagnose kopieren

# Note beside the Copy diagnostics button after a copy.
diagnostics-copied-note = Kopiert. Secrets und die Werte aller Umgebungsvariablen außer PATH wurden ausgelassen.

# Note beside the Copy diagnostics button before a copy.
diagnostics-copy-note = Für einen Fehlerbericht. Enthält keine Secrets. Von den Umgebungsvariablen ist nur der Wert von PATH enthalten.

# Under the Restart button while the service restarts.
diagnostics-restart-asking = Dienst wird neu gestartet…

# Under the Restart button while the daemon waits for working Tasks. { $count } is how many.
diagnostics-restart-waiting = { $count ->
    [one] Neustart, sobald { $count } Aufgabe fertig ist…
   *[other] Neustart, sobald { $count } Aufgaben fertig sind…
  }

# Under the Restart button while the daemon restarts.
diagnostics-restart-restarting = Neustart läuft…

# Under the Restart button when the restart failed. { $message } is why.
diagnostics-restart-failed = Der Dienst konnte nicht neu gestartet werden. { $message }

## Status words: one or two words with a coloured dot.

# Status word: the daemon answers.
diagnostics-word-running = Läuft

# Status word: the app is connecting to the daemon.
diagnostics-word-connecting = Verbindet

# Status word: the daemon doesn't answer.
diagnostics-word-not-reachable = Nicht erreichbar

# Status word: nothing is known yet or the daemon said nothing.
diagnostics-word-unknown = Unbekannt

# Status word: a Harness isn't installed on this Machine.
diagnostics-word-not-installed = Nicht installiert

# Status word: yes, signed in.
diagnostics-word-yes = Ja

# Status word: no, not signed in.
diagnostics-word-no = Nein

# Status word: a sign-in is waiting for the user in the browser.
diagnostics-word-waiting = Wartet

# Status word: a sign-in failed.
diagnostics-word-failed = Fehlgeschlagen

# Status word: something works.
diagnostics-word-available = Verfügbar

# Status word: something doesn't work here.
diagnostics-word-unavailable = Nicht verfügbar

# Status word: still asking.
diagnostics-word-checking = Prüft

# Status word: the global hotkey is turned off.
diagnostics-word-off = Aus

## Status reasons: the sentence under a status word.

# Reason: the version of Claude Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-claude = Älter als { $oldest }, die älteste von Concierge unterstützte Version. Aktualisieren Sie mit „claude update“ oder so, wie Sie es installiert haben

# Reason: the version of Codex, Pi or Muse Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-harness = Älter als { $oldest }, die älteste von Concierge unterstützte Version. Aktualisieren Sie es so, wie Sie es installiert haben

# The same, where the update is offered below. $oldest is the oldest version that works.
diagnostics-too-old-updatable = Älter als { $oldest }, die älteste von Concierge unterstützte Version

# Reason under "Not installed". { $program } is the program's name, such as codex.
diagnostics-not-installed-reason = Concierge erkennt { $program }, sobald es in Ihrem PATH liegt

# Reason under "Yes" for Pi: what signed in means for it.
diagnostics-pi-signed-in = Bietet Modelle Ihrer Anbieter an

# Reason under "No": the sign-in button is above; the command follows after the colon.
diagnostics-sign-in-or-run = Melden Sie sich unten an oder führen Sie dies im Terminal aus:

# Reason when a Harness's program isn't installed. { $program } is its name.
diagnostics-program-missing = { $program } ist nicht installiert

# Reason when Claude Code isn't installed. "claude" is the program's name.
diagnostics-claude-missing = claude ist nicht installiert

# Reason under "Yes" for Claude Code. { $how } says how it is signed in.
diagnostics-signed-in-with = Mit { $how }

# Reason while a sign-in waits. { $target } is the service signed in to.
diagnostics-sign-in-waiting = Anmeldung bei { $target } im Browser

# Reason under the portal's status when its keys can't be changed by the app.
diagnostics-portal-keys = Die Tasten ändern Sie in den Einstellungen des Desktops

# Reason under "Off". { $switch } is an environment variable's name.
diagnostics-hotkey-off = Ausgeschaltet durch { $switch }

# Reason when the compositor has no layer shell.
diagnostics-layer-missing = Dieser Compositor unterstützt keine Layer-Shell. Das Schnellfenster öffnet sich als normales Fenster.

# Reason when the display server is X11, which has no layer shell.
diagnostics-layer-x11 = X11 unterstützt keine Layer-Shell. Das Schnellfenster öffnet sich als normales Fenster.
