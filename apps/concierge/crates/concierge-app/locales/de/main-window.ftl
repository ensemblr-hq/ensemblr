## The main window: its sidebar, title bar, welcome screen, confirmations, notices, and the words the composer's meter and Harness-specific lines use.

# The composer's context meter, to a screen reader and in its tooltip. $percent is a whole number.
main-window-context-window-full = Kontextfenster zu { $percent } % voll
# The context panel once the window is mostly full. $harness is the Harness's name.
main-window-context-window-compacts = { $harness } komprimiert die Unterhaltung, wenn das Fenster voll wird.

# Above the composer when this Machine lacks the Task's Harness: the history reads, nothing can be sent. $harness is the Harness's name.
main-window-harness-missing = Diese Aufgabe läuft auf { $harness }, das auf diesem Computer nicht installiert ist. Installieren Sie { $harness }, um sie hier fortzusetzen.
# Under a Harness in a picker. $program is the command's name.
main-window-harness-pick-detail = Führt den Befehl { $program } auf diesem Computer aus.
# How the history names a Harness's own pick of a model or thinking level. $harness is the Harness's name.
main-window-harness-default = Standard von { $harness }
# The composer's placeholder. $agent is the agent's name.
main-window-harness-ask-anything = Stellen Sie { $agent } eine Frage…
# The question card's note field. $agent is the agent's name.
main-window-harness-note-placeholder = Notiz für { $agent } hinzufügen
# The welcome line. $agent is the agent's name.
main-window-harness-welcome-question = Woran soll { $agent } arbeiten?
# The Connectors button's tooltip. $count is already worded, such as "2 Connectors"; $agent is the agent's name.
main-window-harness-connectors-tooltip = { $count }, die { $agent } in dieser Aufgabe nutzen kann
# The Outputs panel's Work files heading tooltip. $agent is the agent's name.
main-window-harness-work-files-tooltip = Dateien, die { $agent } für sich behält, etwa Snapshots und Logs
# The tooltip of "Send without it" in the composer's strip. $agent is the agent's name.
main-window-harness-wont-reach-folder = { $agent } erreicht den Ordner in dieser Nachricht nicht
# The tooltip of "Send without it" under a message the daemon refused. $agent is the agent's name.
main-window-harness-wont-reach-unmapped = { $agent } erreicht die Ordner nicht, die dieser Rechner nicht zugeordnet hat

## Notices about the daemon, Claude Code, the tray icon and the keyboard shortcut.

# The reason shown when nothing answers on the daemon's socket. $socket is its path.
main-window-status-nothing-answers = Unter { $socket } antwortet nichts
# A notice's headline when the Mac has no menu-bar icon.
main-window-status-menu-bar-missing = Concierge konnte sein Menüleistensymbol nicht hinzufügen.
# A notice's headline when the desktop has no tray icon.
main-window-status-tray-missing = Concierge konnte sein Tray-Symbol nicht hinzufügen.
# What a missing menu-bar icon means for closing the window, when the Dock icon brings the app back.
main-window-status-tray-mac-returns = Das Schließen dieses Fensters lässt Concierge weiterlaufen. Ein Klick auf das Dock-Symbol öffnet es wieder, beenden können Sie es im Menü des Dock-Symbols.
# What a missing menu-bar icon means for closing the window, when nothing brings the app back.
main-window-status-tray-mac-quits = Das Schließen dieses Fensters beendet Concierge.
# What a missing tray icon means for closing the window on Linux, when the app can be started again.
main-window-status-tray-linux-returns = Das Schließen dieses Fensters lässt Concierge weiterlaufen. Starten Sie Concierge erneut, um das Fenster zu öffnen, und beenden Sie es mit Strg+Q. Installieren und aktivieren Sie unter GNOME die AppIndicator-Erweiterung, um ein Tray-Symbol zu bekommen.
# What a missing tray icon means for closing the window on Linux, when nothing brings the app back.
main-window-status-tray-linux-quits = Das Schließen dieses Fensters beendet Concierge. Installieren und aktivieren Sie unter GNOME die AppIndicator-Erweiterung und starten Sie Concierge dann neu.
# What to do when the global shortcut couldn't be bound, on the Mac.
main-window-status-hotkey-mac = Das Schnellfenster öffnet sich weiterhin über das Menüleistensymbol.
# What to do when the global shortcut couldn't be bound, on Linux. Keep the quoted command as it is.
main-window-status-hotkey-linux = Legen Sie „concierge-app --quick-panel“ in den Tastatureinstellungen Ihres Desktops auf eine Taste.
# A notice's headline when the global keyboard shortcut couldn't be set up.
main-window-status-hotkey-failed = Concierge konnte sein Tastenkürzel nicht einrichten.
# A notice's headline while the UI reaches the daemon for the first time.
main-window-status-connecting = Verbindung wird hergestellt…
# A notice's headline while the connection to the daemon is coming back.
main-window-status-reconnecting = Verbindung wird wiederhergestellt…
# A notice's headline when the daemon isn't running.
main-window-status-not-running = Concierge läuft nicht im Hintergrund.
# The notice's detail when the daemon isn't running. $reason says why.
main-window-status-not-running-detail = Wählen Sie „Erneut versuchen“ oder warten Sie: Concierge versucht es weiter. ({ $reason })
# A notice's headline when the daemon doesn't answer.
main-window-status-not-responding = Concierge antwortet nicht.
# The notice's detail when the daemon doesn't answer. $reason says why.
main-window-status-not-responding-detail = Starten Sie den Dienst neu, um das zu beheben. Laufende Aufgaben stoppen und machen mit Ihrer nächsten Nachricht weiter. ({ $reason })
# A notice's headline when the daemon can't be reached for another reason.
main-window-status-cant-reach = Concierge im Hintergrund nicht erreichbar.
# A notice's headline when the check couldn't tell whether Claude Code is signed in.
main-window-status-claude-unknown = Concierge konnte nicht feststellen, ob Claude Code angemeldet ist.
# A notice's headline when the installed Claude Code is too old and its version is unknown. $oldest is a version number.
main-window-status-claude-old = Diese Version von Claude Code ist zu alt. Concierge benötigt mindestens Version { $oldest }.
# A notice's headline when the installed Claude Code is too old. $version and $oldest are version numbers.
main-window-status-claude-old-version = Claude Code { $version } ist älter als { $oldest }, die älteste von Concierge unterstützte Version.
# The notice's detail for an old Claude Code. Keep the quoted command as it is.
main-window-status-claude-update = Aktualisieren Sie mit „claude update“ oder so, wie Sie es installiert haben, und prüfen Sie dann erneut.
# A notice's headline when a Harness's check couldn't tell whether it is ready. $harness is its name.
main-window-status-harness-unknown = Concierge konnte nicht feststellen, ob { $harness } bereit ist.
# A notice's headline when the daemon couldn't be asked about Claude Code.
main-window-status-claude-check-failed = Claude Code konnte nicht geprüft werden.

## The line under the Task header while changes wait for the turn at work to end.

# A waiting change, the first or a later one of the line below. $first is "yes" for the line's start, which takes a capital in English. $project is the Project's name.
main-window-waiting-moves = { $first ->
    [yes] Wechselt ins Projekt { $project }
   *[no] wechselt ins Projekt { $project }
}
# A waiting change when the Project's name isn't known yet. $first is "yes" for the line's start.
main-window-waiting-moves-unnamed = { $first ->
    [yes] Wechselt in ihr neues Projekt
   *[no] wechselt in ihr neues Projekt
}
# A waiting change. $first is "yes" for the line's start. $level is an Access level's name.
main-window-waiting-access-level = { $first ->
    [yes] Wechselt auf { $level }
   *[no] wechselt auf { $level }
}
# A waiting change. $first is "yes" for the line's start. $grant is a Grant's name.
main-window-waiting-grant = { $first ->
    [yes] Schaltet { $grant } ein
   *[no] schaltet { $grant } ein
}
# A waiting change. $first is "yes" for the line's start.
main-window-waiting-connectors = { $first ->
    [yes] Übernimmt ihre neuen Connector-Einstellungen
   *[no] übernimmt ihre neuen Connector-Einstellungen
}
# A waiting change. $first is "yes" for the line's start.
main-window-waiting-writable = { $first ->
    [yes] Gibt einen Ordner zum Lesen und Schreiben frei
   *[no] gibt einen Ordner zum Lesen und Schreiben frei
}
# Adds one more waiting change to the earlier ones of the line. $rest is what came before, $next the change.
# Same as English.
main-window-waiting-comma = { $rest }, { $next }
# Joins the waiting changes. $rest is the earlier ones, already joined, $last the final one.
main-window-waiting-and = { $rest } und { $last }
# The line under the Task header. $changes lists what waits, as "Moves into Taxes and switches to Full access".
main-window-waiting-line = { $changes }, wenn dieser Turn endet.

# What the sidebar calls a Task that has no title yet.
main-window-untitled-task = Neue Aufgabe

## The Task rows: what a turn did and what the Task is doing now.

# What a turn did to its files, when it only changed some. $count is how many.
main-window-tally-changed = { $count ->
    [one] { $count } Datei geändert
   *[other] { $count } Dateien geändert
}
# What a turn did to its files, when it only created some. $count is how many.
main-window-tally-created = { $count ->
    [one] { $count } Datei erstellt
   *[other] { $count } Dateien erstellt
}
# What a turn did to its files, when it created some and changed others.
main-window-tally-created-changed = { $created ->
    [one] { $created } Datei erstellt, { $changed } geändert
   *[other] { $created } Dateien erstellt, { $changed } geändert
}
# What the Task is doing, in a word: its message is on its way.
main-window-activity-sending = Sendet
# What the Task is doing, in a phrase: it asked a question.
main-window-activity-waiting = Wartet auf Ihre Antwort
# What the Task is doing, in a word: the agent is writing its answer.
main-window-activity-writing = Schreibt
# What the Task is doing when several tools run at once. $count is how many.
main-window-activity-running-tools = { $count ->
    [one] Führt { $count } Werkzeug aus
   *[other] Führt { $count } Werkzeuge aus
}
# What the Task is doing, in a word: the agent is thinking.
main-window-activity-thinking = Denkt nach
# The name a failure gives a tool call whose tool has no name.
main-window-failed-last-tool = Der letzte Werkzeugaufruf
# What a failed turn says. $name is the tool's name.
main-window-tool-failed = { $name } fehlgeschlagen
# What a failed turn says, with the reason. $name is the tool's name, $why the first line of its output.
main-window-tool-failed-why = { $name } ist fehlgeschlagen: { $why }

## The settings list's groups and sections.

# A heading over a group of settings sections.
# Same as English.
main-window-group-app = App
# A heading over a group of settings sections.
main-window-group-tasks = Aufgaben
# A heading over a group of settings sections.
main-window-group-you = Sie
# A heading over a group of settings sections.
main-window-group-help = Hilfe
# A settings section's name in the list; keep it short.
main-window-section-general = Allgemein
# A settings section's name in the list; keep it short.
main-window-section-hotkeys = Tastenkürzel
# A settings section's name in the list; keep it short.
main-window-section-defaults = Standards für neue Aufgaben
# A settings section's name in the list; keep it short.
main-window-section-account = Konto
# A settings section's name in the list; keep it short.
# Same as English.
main-window-section-connectors = Connectors
# A settings section's name in the list; keep it short.
# Same as English.
main-window-section-ensemblr = Ensemblr Bridge
# A settings section's name in the list; keep it short.
# Same as English.
main-window-section-skills = Skills
# A settings section's name in the list; keep it short.
main-window-section-network = Netzwerk
# A settings section's name in the list; keep it short.
main-window-section-storage = Aufgaben und Speicher
# A settings section's name in the list; keep it short.
main-window-section-diagnostics = Diagnose
# A settings section's name in the list; keep it short.
main-window-section-about = Info

## The sidebar's foot and the notice banner.

# A Task mark's tooltip while it works.
main-window-mark-working = Arbeitet
# A Task mark's tooltip while it waits for the user.
main-window-mark-needs-you = Braucht Sie
# A Task mark's tooltip when its last turn failed.
main-window-mark-failed = Fehlgeschlagen
# At the foot of the sidebar while the connection to the daemon comes back; keep it short.
main-window-problem-reconnecting = Verbindung wird wiederhergestellt…
# At the foot of the sidebar when the daemon isn't running; keep it short.
main-window-problem-not-running = Concierge läuft nicht
# At the foot of the sidebar when the daemon doesn't answer; keep it short.
main-window-problem-not-responding = Concierge antwortet nicht
# At the foot of the sidebar when the daemon can't be reached; keep it short.
main-window-problem-cant-reach = Concierge nicht erreichbar
# The Settings button's tooltip. $keys is its keyboard shortcut.
main-window-settings-tip = Einstellungen ({ $keys })
# The tooltip of a notice's close button.
main-window-dismiss = Schließen
# A notice's button; keep it short.
main-window-remedy-try-again = Erneut versuchen
# A notice's button; keep it short.
main-window-remedy-check-again = Erneut prüfen
# A notice's button; keep it short.
main-window-remedy-got-it = Verstanden
# A notice's button; keep it short.
main-window-remedy-restart-when-idle = Neustart bei Leerlauf
# A notice's button; keep it short.
main-window-remedy-restart-now = Jetzt neu starten
# A notice's button; keep it short.
main-window-remedy-cancel = Abbrechen
# A notice's button; keep it short.
main-window-remedy-restart-service = Dienst neu starten

# A Task mark's label while it waits for the user's answer to a question.
main-window-mark-needs-your-answer = Braucht Ihre Antwort
# What a Task says while another Machine is at work on a message from another Account. $by is that Account, $machine the Machine.
main-window-elsewhere-working-on = Bearbeitet die Nachricht von { $by } auf { $machine }
# What a Task says while another Machine is at work on it. $machine is the Machine's name.
main-window-elsewhere-at-work = Arbeitet auf { $machine }
# The note under a long tool text that was cut. $count is how many characters are not shown.
main-window-more-characters = { $count ->
    [one]… { $count } weiteres Zeichen
   *[other]… { $count } weitere Zeichen
}

## The sidebar's Automations and the row menus shared by Automations, Projects and Tasks.

# The question when the user leaves the Automation editor with unsaved edits.
main-window-automation-discard-question = Änderungen an dieser Automation speichern?
# A button in that question; keep it short.
main-window-automation-keep-editing = Weiter bearbeiten
# A button in that question; keep it short.
main-window-automation-discard = Verwerfen
# A button in that question; keep it short.
main-window-automation-save = Speichern
# The sidebar's placeholder when there are no Automations.
main-window-automations-none = Noch keine Automationen
# The sidebar section's heading over the Automations.
main-window-automations-heading = Automationen
# The sidebar row that starts a new Automation.
main-window-new-automation = Neue Automation
# A row menu's item that renames the row.
main-window-rename = Umbenennen
# A row menu's item that turns an Automation's Trigger off.
main-window-automation-disable = Ausschalten
# A row menu's item that turns an Automation's Trigger on.
main-window-automation-enable = Einschalten
# A row menu's item that opens the dialog moving a thing to another Account.
main-window-move-to-account = Zu Konto verschieben…
# A row menu's item that deletes the row; the question follows.
main-window-delete = Löschen…
# A row menu's submenu that moves a thing into a Project.
main-window-move-to-project = In Projekt verschieben
# The submenu's item that takes a thing out of any Project.
main-window-no-project = Kein Projekt

## The title bar's buttons.

# The tooltip of the title bar's button while the sidebar is shown.
main-window-title-hide-sidebar = Seitenleiste ausblenden
# The tooltip of the title bar's button while the sidebar is hidden.
main-window-title-show-sidebar = Seitenleiste einblenden
# The tooltip of the window's minimize button.
main-window-title-minimize = Minimieren
# The tooltip of the window's restore button.
main-window-title-restore = Wiederherstellen
# The tooltip of the window's maximize button.
main-window-title-maximize = Maximieren
# The tooltip of the window's close button.
main-window-title-close = Schließen

## The sidebar's Projects.

# The label of the dialog button that confirms a deletion; keep it short.
main-window-confirm-delete = Löschen
# The placeholder of the box a new Project is named in.
main-window-project-name-placeholder = Projekt benennen
# The sidebar's placeholder when there are no Projects.
main-window-projects-none = Noch keine Projekte
# The sidebar section's heading over the Projects.
main-window-projects-heading = Projekte
# The tooltip of the button that starts a new Project.
main-window-project-new-tip = Neues Projekt
# The tooltip of the line under the naming box, which moves the new Project to the next Account. $account is that Account's name.
main-window-project-account-tip = Klicken für { $account }
# The tooltip of a Project row's button that starts a Task in it.
main-window-project-new-task-tip = Neue Aufgabe in diesem Projekt
# The tooltip of a Project row's menu button.
main-window-project-actions = Projektaktionen
# The tooltip of a folded Project's chevron.
main-window-project-show-tasks = Aufgaben anzeigen
# The tooltip of an open Project's chevron.
main-window-project-fold-tasks = Aufgaben einklappen
# A Project menu's item that opens the Project.
main-window-project-open = Projekt öffnen
# A Project menu's item that opens the Project's Connectors.
# Same as English.
main-window-project-connectors = Connectors…
# A Project menu's item that opens the Project's Instructions.
main-window-project-instructions = Anweisungen
# A Project menu's item that attaches a Folder.
main-window-project-attach-folder = Ordner anhängen
# A Project menu's item that attaches a Folder the agent can only read.
main-window-project-attach-folder-read-only = Ordner nur lesend anhängen
# A Project menu's item that asks where the Project goes.
main-window-project-move-to = Verschieben nach…
# A Project row's tooltip when it has no Folders. $name is the Project's name; the name goes on the first line.
main-window-project-tooltip-no-folders = { $name }
    Noch keine Ordner
# The tooltip of the arrow beside New Chat.
main-window-new-menu-tip = Weitere Startmöglichkeiten
# An item of the menu beside New Chat.
main-window-new-cowork-task = Neue Cowork-Aufgabe
# An item of the menu beside New Chat.
main-window-new-project = Neues Projekt

## The sidebar's Tasks.

# The sidebar section's heading over the pinned Tasks.
main-window-tasks-pinned = Angeheftet
# The sidebar's placeholder when there are no Tasks.
main-window-tasks-none = Ihre Aufgaben erscheinen hier
# The sidebar section's heading over the Tasks.
main-window-tasks-heading = Aufgaben
# A Task menu's item that unpins the Task.
main-window-task-unpin = Lösen
# A Task menu's item that pins the Task.
main-window-task-pin = Anheften
# A Task menu's item that opens its Project's directory in the file manager.
main-window-task-open-project-directory = Projektverzeichnis öffnen
# The Move to Project submenu's disabled item when there are no Projects.
main-window-task-no-projects = Noch keine Projekte
# The Move to Project submenu's item that takes the Task out of its Project.
main-window-task-remove-from-project = Aus Projekt entfernen
# The question before deleting a Task. $title is the Task's title.
main-window-task-delete-question = „{ $title }“ löschen?

## The Setup screen and the welcome screen.

# The Setup screen's title.
main-window-setup-title = Concierge einrichten
# The Setup screen's first paragraph.
main-window-setup-intro = Concierge braucht Claude Code, Codex oder Pi, installiert und angemeldet auf diesem Computer. Richten Sie unten Claude Code oder Codex ein.
# What the Setup screen says while the daemon restarts to use a Harness it found. $harness is the Harness's name.
main-window-setup-restarting = { $harness } gefunden. Concierge startet seinen Hintergrunddienst neu, um es zu nutzen…
# The line beside the Pi documentation button.
main-window-setup-pi-works = Pi funktioniert auch. Richten Sie es nach seiner Dokumentation ein.
# The button that opens Pi's documentation.
main-window-setup-pi-docs = Dokumentation von Pi
# The Setup screen's button that checks the Harnesses again; keep it short.
main-window-setup-check-again = Erneut prüfen
# The welcome screen's hint under the question.
main-window-welcome-hint = Starten Sie einen Chat, arbeiten Sie in einem Ihrer Ordner oder setzen Sie eine Aufgabe aus der Seitenleiste fort.
# The welcome screen's button that starts a Chat; keep it short.
main-window-welcome-new-chat = Neuer Chat
# The welcome screen's button that starts a Cowork task; keep it short.
main-window-welcome-new-cowork = Neue Cowork-Aufgabe
# The title of the pane shown while nothing answers for the daemon.
main-window-offline-title = Concierge kann seinen Hintergrunddienst nicht erreichen
# The line under that title.
main-window-offline-detail = Ihre Chats, Aufgaben und Automationen sind zurück, sobald er antwortet. Concierge versucht es weiter.
# The pane's button that reaches for the daemon again; keep it short.
main-window-offline-try-again = Erneut versuchen

## The sidebar's search.

# The placeholder of the sidebar's search box.
main-window-search-placeholder = Alle Aufgaben durchsuchen
# The sidebar section's heading over the search hits.
main-window-search-results = Suchergebnisse
# The sidebar's placeholder when a search matches nothing.
main-window-search-no-match = Nichts gefunden
# The sidebar's placeholder in an Account group with nothing in it.
main-window-nothing-here = Noch nichts hier
# The tooltip over an Account's heading when the Account syncs. $name is the Account's name, $host the server it syncs through.
main-window-account-syncs-through = { $name }
    Abgleich über { $host }

# The line under the new Project's naming box. $account is the Account it will go in.
# Same as English.
main-window-project-in-account = In { $account }

## Notices about an app and a background service of different versions.

# The notice's title when the background service is newer than the app.
main-window-skew-newer-title = Beenden Sie Concierge und öffnen Sie es erneut, um die App zu aktualisieren.
# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-newer-detail = Die App hat Version { $app }, der Hintergrunddienst Version { $daemon }.
# The notice's title when the app was updated under a running background service.
main-window-skew-older-title = Concierge wurde aktualisiert. Starten Sie zum Abschluss den Hintergrunddienst neu.
# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-older-detail = Die App hat Version { $app }, der Dienst läuft noch mit Version { $daemon }. Beim Neustart im Leerlauf wartet der Dienst auf laufende Aufgaben. Ein sofortiger Neustart unterbricht sie. Mit Ihrer nächsten Nachricht werden sie fortgesetzt.
# The notice's title while the app asks the service to restart.
main-window-skew-asking = Neustart des Hintergrunddienstes wird angefordert…
# Under the waiting title: when the restart happens.
main-window-skew-waiting-detail = Sobald sie abgeschlossen sind, startet der Dienst neu.
# The notice's title while the service restarts.
main-window-skew-restarting = Hintergrunddienst wird neu gestartet…
# The notice's title when the service couldn't be asked to restart.
main-window-skew-failed = Concierge konnte den Neustart des Hintergrunddienstes nicht anfordern.
# The notice's title while the restart waits for working Tasks. $busy is how many.
main-window-skew-waiting-title = { $busy ->
        [one] Neustart, sobald die laufende Aufgabe abgeschlossen ist…
       *[other] Neustart, sobald { $busy } Aufgaben abgeschlossen sind…
    }
# The notice's title when the app is older than a service that speaks another protocol.
main-window-skew-incompatible-newer-title = Aktualisieren Sie Concierge, um weiterzuarbeiten.
# Under that title. $app and $daemon are the two protocol versions.
main-window-skew-incompatible-newer-detail = Öffnen Sie Concierge danach erneut. Die App (Version { $app }) ist älter als ihr Hintergrunddienst (Version { $daemon }).
# The notice's title when the service speaks an older protocol than the app.
main-window-skew-incompatible-older-title = Starten Sie den Dienst neu, um die Aktualisierung abzuschließen.
# Under that title.
main-window-skew-incompatible-older-detail = Laufende Aufgaben werden unterbrochen und mit Ihrer nächsten Nachricht fortgesetzt.
# The notice's title when the protocol versions are equal but the service refuses.
main-window-skew-incompatible-equal-title = Starten Sie Concierge neu, um die Versionen abzugleichen.

# The header's menu entry for the Task's own scratch folder.
# Same as English.
main-window-place-scratch = Scratch
# The header's menu entry for the Project's own folder.
main-window-place-project-directory = Projektverzeichnis
