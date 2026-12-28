## The composer: its buttons, popups, strips, the model picker's words, and the dialogs that move things between Accounts.

# The composer button that opens the file chooser. Tooltip.
composer-attach-files = Dateien anhängen
# The Remove button on an Attachment chip. Tooltip.
composer-attachment-remove = Diesen Anhang entfernen
# The composer's Stop button, while a turn runs. Tooltip and accessibility label.
composer-stop = Stopp
# The composer's Send button. Accessibility label; the tooltip is the send key.
composer-send = Senden

# What the empty field says: $agent is the Harness's agent name, such as Claude. Keep it on one line.
composer-placeholder = Fragen an { $agent } stellen. „/“ für Befehle, „@“ für Dateien.

# Shown when a directory is dropped on the composer.
composer-attachments-no-folders = Ordner lassen sich nur an die Aufgabe anhängen. Verwenden Sie dazu das + unter dem Eingabefeld.

# Shown when a directory is dropped on the Quick panel, which has no button that attaches a Folder.
composer-attachments-no-folders-quick = Ordner lassen sich nur an die Aufgabe anhängen. Öffnen Sie eine Aufgabe im Hauptfenster und hängen Sie den Ordner dort an.

# Shown when more files are added than a message takes. $max is the limit.
composer-attachments-too-many = Eine Nachricht nimmt höchstens { $max } Anhänge auf.

## The "/" and "@" popups.

# The tag on a slash command that only works in Claude Code's terminal; keep it short.
composer-popup-terminal-only = Nur Terminal
# The file popup, while the first search runs.
composer-popup-searching = Dateien werden gesucht…
# The file popup, when nothing matched.
composer-popup-no-files = Keine Dateien
# What the "@" popup calls where a file was found; keep it short.
composer-place-folder = Ordner
composer-place-project = Projekt
# Same as English.
composer-place-scratch = Scratch
composer-place-output = Ausgabe
# Same as English.
composer-place-home = Home

## The model picker.

# What the model picker says for a model or thinking level left to the Harness when it can't name it.
composer-model-default = Standard
# The model button's tooltip before the Harness has started and listed its models. $agent is the Harness's agent name.
composer-model-tip-empty = Die Modelle erscheinen, sobald { $agent } gestartet ist
# The model button's tooltip once models are listed.
composer-model-tip = Modell und Denkstufe, mit denen diese Aufgabe ab ihrer nächsten Nachricht läuft
# The picker's empty state. $agent is the Harness's agent name.
composer-model-empty = Die Modelle erscheinen, sobald { $agent } gestartet ist.
# Why another Harness's models can't be picked once the Task has sent. $harness is the Harness's name.
composer-model-held = Starten Sie eine neue Aufgabe, um { $harness } zu nutzen
# The picker's footer menu heading for the Task's Access level.
composer-footer-access = Zugriffsstufe
# The picker's footer menu heading for the Task's Approval mode.
composer-footer-approval = Freigabemodus

## The context window meter.

# The meter popover's title.
composer-context-title = Kontextfenster
# How much of the context window is used. $percent is a whole number.
composer-context-used = { $percent } % belegt

## The Folders this Machine hasn't mapped, above the composer.

# What the strip says when the daemon refused a message for Folders it can't name here.
composer-unmapped-refused = Ein Ordner ist nicht auf diesem Rechner.
# The strip's button that sends the message anyway, when one Folder is unmapped.
composer-unmapped-send-without-one = Ohne Ordner senden
# The same button when several Folders are unmapped.
composer-unmapped-send-without-many = Ohne Ordner senden
# The button that asks for the directory a Folder is in here, when several Folders are listed. $name is the Folder's name.
composer-unmapped-map-named = { $name } zuordnen…
# The same button when one Folder is listed.
composer-unmapped-map = Zuordnen…
# That button's tooltip for a Folder attached on another Machine. $machine is that Machine's name, $path where it sits.
composer-unmapped-attached-on = Angehängt auf { $machine } als { $path }

## The voice button's status line.

# A failed dictation's button that tries again.
composer-voice-retry = Erneut versuchen
# A failed dictation's button that downloads the speech model again.
composer-voice-redownload = Erneut laden

## The Ensemblr Bridge strip.

# The button that opens Settings' Ensemblr Bridge section; keep it short.
composer-bridge-defaults = Standards…
# That button's tooltip.
composer-bridge-defaults-tip = Ensemblr-Bridge-Bereich der Einstellungen öffnen

## Where a Task syncs: the Account chip and its menu, and the sign-out and move dialogs.

# The line under This Machine only in a picker.
composer-placement-this-machine-detail = Bleibt auf diesem Rechner und wird an keinen Sync-Server übertragen.
# What a group, a picker or a mark calls a thing whose Account this Machine has left.
composer-placement-unknown-account = Anderes Konto
# The composer's Account chip tooltip, after the Account's name and detail.
composer-placement-chip-tooltip = Wohin diese Aufgabe abgeglichen wird. Vor dem Senden festlegen.
# The name of the place for things that never sync.
composer-placement-this-machine-only = Nur dieser Rechner
# The line under an Account this Machine has left, in a picker.
composer-placement-account-gone = Dieser Rechner ist dort nicht mehr angemeldet.
# The line under an Account that has an Alias. $email is its address, $host its server.
composer-placement-detail-alias = { $email } auf { $host }
# The line under an Account in a picker. $host is its server.
composer-placement-detail-syncs = Abgleich über { $host }

# A count in the sign-out line.
composer-placement-count-project = { $count ->
    [one] 1 Projekt
   *[other] { $count } Projekte
}
composer-placement-count-task = { $count ->
    [one] 1 Aufgabe
   *[other] { $count } Aufgaben
}
composer-placement-count-automation = { $count ->
    [one] 1 Automation
   *[other] { $count } Automationen
}
# Same as English.
composer-placement-count-skill = { $count ->
    [one] 1 Skill
   *[other] { $count } Skills
}
# Joins the counts in the sign-out line. $rest is the earlier counts, already separated by commas.
composer-placement-list-end = { $rest } und { $last }

# The sign-out dialog's line when nothing of the Account is here.
composer-placement-leaving-none = Nichts von diesem Konto ist auf diesem Rechner.
# What signing out removes. $list is the counts, such as "2 Projects and 1 Task". The Sync server keeps them.
composer-placement-leaving-kept = Von diesem Rechner wird Folgendes entfernt: { $list }. Die Daten bleiben auf dem Sync-Server. Wenn Sie sich mit dem Wiederherstellungsschlüssel erneut anmelden, sind sie wieder hier verfügbar.
# The same when a Project is among them.
composer-placement-leaving-kept-projects = Von diesem Rechner wird Folgendes entfernt: { $list }. Die Daten bleiben auf dem Sync-Server. Wenn Sie sich mit dem Wiederherstellungsschlüssel erneut anmelden, sind sie wieder hier verfügbar. Bei Projekten betrifft das auch ihre Aufgaben, ihr Gedächtnis und ihre Automationen.
# What signing out removes when this is the Account's last Machine, so the server keeps nothing.
composer-placement-leaving-last = Von diesem Rechner wird Folgendes entfernt: { $list }.
# The same when a Project is among them.
composer-placement-leaving-last-projects = Von diesem Rechner wird Folgendes entfernt: { $list }. Bei Projekten betrifft das auch ihre Aufgaben, ihr Gedächtnis und ihre Automationen.

# The warning when this Machine is the Account's last.
composer-placement-last-machine = Dies ist der letzte Rechner des Kontos. Beim Abmelden werden das Konto und alles darin vom Sync-Server gelöscht. Das lässt sich nicht rückgängig machen.
# The warning when the server's list of Machines hasn't been read.
composer-placement-last-machine-maybe = Dieser Rechner ist womöglich der letzte des Kontos: Der Sync-Server hat nicht gesagt, welche Rechner er kennt. Wenn ja, löscht das Abmelden das Konto und alles darin vom Sync-Server. Das lässt sich nicht rückgängig machen.
# The sign-out dialog's title. $account is the Account's address.
composer-placement-sign-out-question = Von { $account } abmelden?
# The sign-out dialog's title once the sign-out failed.
composer-placement-sign-out-failed = Abmeldung von { $account } fehlgeschlagen
# The sign-out dialog's checkbox, followed by a picker of where to move things.
composer-placement-move-first = Vorher verschieben nach
# The sign-out dialog's body while it counts what leaves.
composer-placement-counting = Zähle, was diesen Rechner verlässt…
# The sign-out dialog's button while things move. $done is the one being moved, $total how many.
composer-placement-signing-progress = { $done } von { $total } wird verschoben…
# The sign-out dialog's button while it signs out.
composer-placement-signing-out = Abmeldung läuft…
# The sign-out dialog's button when this is the Account's last Machine.
composer-placement-sign-out-delete = Abmelden und Konto löschen
# The sign-out dialog's button.
composer-placement-sign-out = Abmelden

# The move dialog's line for a Project: what moves with it. Nothing is removed from a server.
composer-placement-move-project = Seine Aufgaben, Anweisungen, sein Gedächtnis und seine Automationen ziehen mit um.
# The same for a Project that syncs through $host, whose first copy is removed.
composer-placement-move-project-removed = Seine Aufgaben, Anweisungen, sein Gedächtnis und seine Automationen ziehen mit um. Es wird endgültig von { $host } entfernt.
# The move dialog's line for an Automation.
composer-placement-move-automation = Ihre Läufe ziehen mit um.
# The same for an Automation that syncs through $host.
composer-placement-move-automation-removed = Ihre Läufe ziehen mit um. Sie wird endgültig von { $host } entfernt.
# The move dialog's line for a Task or a Skill that syncs through $host.
composer-placement-move-removed = Es wird endgültig von { $host } entfernt.
# The move dialog's title. $name is the thing's name.
composer-placement-move-question = „{ $name }“ verschieben
# The move dialog's title once the move failed.
composer-placement-move-failed = „{ $name }“ konnte nicht verschoben werden
# The move dialog's label before the picker of where to move to.
composer-placement-move-to = Verschieben nach
# The move dialog's button while it moves.
composer-placement-moving = Wird verschoben…
# The move dialog's button after a refusal.
composer-placement-move-retry = Erneut versuchen
# The move dialog's button.
composer-placement-move = Verschieben

# The strip above the composer for a message that takes files from another Account's things to the Task's server. $count is the number of files, $from picks the source (machine, others or account), $name is the Account's name, $host the server.
composer-placement-reach = Diese Nachricht überträgt { $count ->
    [one] eine Datei
   *[other] { $count } Dateien
} { $from ->
    [machine] von diesem Rechner (nur hier gespeichert)
    [others] aus anderen Konten
   *[account] aus { $name }
} an { $host }.

## The Quick panel, the file right-click menu and the daemon start notices.

# Quick panel, Account picker button tooltip. $account is the Account the next click moves to.
composer-quick-account-tip = Wohin dieser Chat abgeglichen wird. Klicken für { $account }.

# Quick panel, line under the box while no Harness is set up.
composer-quick-setup-missing = Concierge ist noch nicht eingerichtet.

# Quick panel, button beside that line; opens Concierge's Setup screen. Keep it short.
composer-quick-setup-open = Concierge öffnen

# Quick panel, button that moves the Chat to the Main window. Keep it short.
composer-quick-pop-out = Auslagern

# Quick panel, the agent's name before the daemon names a Harness; the subject of the sentences below.
composer-quick-agent-generic = Der Agent

# Quick panel, working line while the agent has not answered yet. $agent is its name.
composer-quick-thinking = { $agent } denkt nach…

# Quick panel, card title when the Chat waits for a permission. $agent is its name.
composer-quick-permission-title = { $agent } braucht eine Berechtigung, um fortzufahren

# Quick panel, the card's explanation.
composer-quick-permission-why = Antworten Sie im Hauptfenster.

# Quick panel, the card's button; opens the permission in the Main window.
composer-quick-permission-review = Berechtigung prüfen

# File menu, item that opens the file.
composer-menu-open = Öffnen

# File menu, item that shows the file in the file manager.
composer-menu-show-in-folder = Im Ordner anzeigen

# File menu, item that asks which app opens the file.
composer-menu-open-with = Öffnen mit…

# File menu, item that puts the file's path on the clipboard.
composer-menu-copy-path = Pfad kopieren

# File menu, item that puts the picture on the clipboard.
composer-menu-copy-image = Bild kopieren

# File menu, item that makes a SKILL.md a new Skill.
composer-menu-add-to-skills = Zu Skills hinzufügen…

# File menu, greyed-out line when the file is gone.
composer-menu-missing = Datei ist nicht mehr vorhanden

# Error notice when copying a picture fails. $reason is the system's reason.
composer-menu-copy-image-failed = Das Bild konnte nicht kopiert werden. Bitte erneut versuchen. ({ $reason })

# Settings note under Restart on macOS: what restarting goes through.
composer-parts-service-restarts-launchd = Startet den launchd-Agenten des Daemons neu.

# Settings note under Restart on Linux: what restarting goes through.
composer-parts-service-restarts-systemd = Startet die systemd-User-Unit des Daemons neu.

# Notice title when the app could not start the daemon.
composer-parts-service-failed-title = Concierge konnte nicht im Hintergrund gestartet werden.

# Notice detail. $reason is why it failed.
composer-parts-service-failed-detail = Wählen Sie „Erneut versuchen“ oder warten Sie: Concierge versucht es weiter. ({ $reason })

# Notice title when the daemon starts but keeps stopping.
composer-parts-service-stopping-title = Der Hintergrunddienst von Concierge wird immer wieder beendet.

# Notice detail. $log says where to look: a file path on macOS, a command on Linux.
composer-parts-service-stopping-detail = Wählen Sie „Erneut versuchen“. Falls der Dienst wieder stoppt, finden Sie den Grund möglicherweise im Protokoll: { $log }.

# Notice title while the app starts the daemon.
composer-parts-service-starting = Concierge startet…

# Shown in the history when Edit can't put a message back. $held is how many Attachments the message box holds, $most how many a message takes.
composer-too-many-attachments = Im Eingabefeld sind { $held } Anhänge. Pro Nachricht sind höchstens { $most } erlaubt. Entfernen Sie einige und wählen Sie erneut „Bearbeiten“.
