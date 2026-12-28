## The app shell: the tray icon, and the notices the app raises when a request fails.

# The tray menu's first item: brings the Main window forward.
app-tray-open = Concierge öffnen
# The tray menu's item that opens the Quick panel.
app-tray-quick-panel = Schnellfenster
# The tray menu's item that starts a new Chat.
app-tray-new-chat = Neuer Chat
# The tray menu's item that opens Settings.
app-tray-settings = Einstellungen…
# The tray menu's last item: the only way to end the app (it keeps running with its windows closed).
app-tray-quit = Beenden
# The tray icon's tooltip while Tasks wait for the user to allow something or answer.
app-tray-waiting = { $count ->
    [one] Eine Aufgabe braucht Sie
   *[other] { $count } Aufgaben brauchen Sie
}

# The error notice or empty-state line when a request has no daemon to go to.
app-cant-reach-concierge-in-the-background = Concierge im Hintergrund nicht erreichbar.

# The notice when a Task is started while another is still being started.
app-concierge-is-already-starting-a-task = Concierge startet bereits eine Aufgabe.

# The start of a failure notice: starting a new Chat failed. A reason follows it.
app-couldnt-start-a-chat = Chat konnte nicht gestartet werden

# The start of a failure notice: starting a Cowork task failed. A reason follows it.
app-couldnt-start-a-cowork-task = Cowork-Aufgabe konnte nicht gestartet werden

# The start of a failure notice: starting a Task in a Project failed. A reason follows it.
app-couldnt-start-a-task = Aufgabe konnte nicht gestartet werden

# A failure notice: what failed (a sentence without its full stop, one of the "Couldn't ..." messages), then the reason from the daemon.
app-failed-try-again = { $failure }. Bitte erneut versuchen. ({ $error })

# The start of a failure notice: saving an Automation failed. A reason follows it.
app-couldnt-save-the-automation = Automation konnte nicht gespeichert werden

# The start of a failure notice: turning an Automation on failed. A reason follows it.
app-couldnt-enable-the-automation = Automation konnte nicht eingeschaltet werden

# The start of a failure notice: turning an Automation off failed. A reason follows it.
app-couldnt-disable-the-automation = Automation konnte nicht ausgeschaltet werden

# The start of a failure notice: renaming an Automation failed. A reason follows it.
app-couldnt-rename-the-automation = Automation konnte nicht umbenannt werden

# The start of a failure notice: moving an Automation failed. A reason follows it.
app-couldnt-move-the-automation = Automation konnte nicht verschoben werden

# The start of a failure notice: deleting an Automation failed. A reason follows it.
app-couldnt-delete-the-automation = Automation konnte nicht gelöscht werden

# The start of a failure notice: starting a Run of an Automation failed. A reason follows it.
app-couldnt-start-a-run = Lauf konnte nicht gestartet werden

# The start of a failure notice: making a new secret for an Automation's trigger failed. A reason follows it.
app-couldnt-make-a-new-secret = Neues Secret konnte nicht erstellt werden

# The notice when the Task's Project is gone from the daemon, so its folder can't be opened.
app-this-task-isnt-in-a-project-any = Diese Aufgabe gehört zu keinem Projekt mehr.

# The start of a failure notice: opening a folder in the file manager failed. A reason follows it.
app-couldnt-open-the-file-manager = Dateimanager konnte nicht geöffnet werden

# The start of a failure notice: opening a file failed. A reason follows it.
app-couldnt-open-the-file = Datei konnte nicht geöffnet werden

# The start of a failure notice: showing a file in its folder failed. A reason follows it.
app-couldnt-show-the-file-in-its-folder = Datei konnte nicht in ihrem Ordner angezeigt werden

# The notice when a file the user asked to open is gone. `name` is its file name.
app-file-gone = { $name } ist nicht mehr auf dem Datenträger. Sie wurde vielleicht verschoben oder gelöscht.

# What the picker says about a Share for a Task the daemon doesn't have. `task` is its id.
app-no-such-task = Concierge hat keine Aufgabe { $task }; wählen Sie eine andere.

# The reason shown when Settings can't open the global shortcuts' settings because the shortcut service isn't running. Lowercase: it follows a lead-in.
app-global-shortcuts-not-running = die globalen Tastenkürzel funktionieren nicht

# The start of a failure notice: restarting the daemon's service failed. A reason follows it.
app-couldnt-restart-the-service = Dienst konnte nicht neu gestartet werden

# The notice when a file chosen as a Skill couldn't be added. `name` is its file name, `reason` why.
app-couldnt-add-skill = { $name } konnte den Skills nicht hinzugefügt werden. ({ $reason })

# Why a chosen file isn't added as a Skill. Lowercase: it follows a lead-in.
app-skill-too-big = die Datei ist zu groß für einen Skill

# The start of a failure notice: renaming a Task failed. A reason follows it.
app-couldnt-rename-the-task = Aufgabe konnte nicht umbenannt werden

# The start of a failure notice: pinning a Task failed. A reason follows it.
app-couldnt-pin-the-task = Aufgabe konnte nicht angeheftet werden

# The start of a failure notice: unpinning a Task failed. A reason follows it.
app-couldnt-unpin-the-task = Angeheftete Aufgabe konnte nicht gelöst werden

# The start of a failure notice: moving a Task failed. A reason follows it.
app-couldnt-move-the-task = Aufgabe konnte nicht verschoben werden

# The start of a failure notice: deleting a Task failed. A reason follows it.
app-couldnt-delete-the-task = Aufgabe konnte nicht gelöscht werden

# The start of a failure notice: creating a Project failed. A reason follows it.
app-couldnt-create-the-project = Projekt konnte nicht erstellt werden

# The start of a failure notice: renaming a Project failed. A reason follows it.
app-couldnt-rename-the-project = Projekt konnte nicht umbenannt werden

# The start of a failure notice: deleting a Project failed. A reason follows it.
app-couldnt-delete-the-project = Projekt konnte nicht gelöscht werden

# The start of a failure notice: moving a Project failed. A reason follows it.
app-couldnt-move-the-project = Projekt konnte nicht verschoben werden

# The start of a failure notice: attaching a Folder to a Project failed. A reason follows it.
app-couldnt-attach-the-folder = Ordner konnte nicht angehängt werden

# The start of a failure notice: detaching a Folder from a Project failed. A reason follows it.
app-couldnt-detach-the-folder = Ordner konnte nicht gelöst werden

# The start of a failure notice: mapping a Folder to a place on this computer failed. A reason follows it.
app-couldnt-map-the-folder = Ordner konnte nicht zugeordnet werden

# The start of a failure notice: forgetting where a Folder is on this computer failed. A reason follows it.
app-couldnt-forget-where-the-folder-is = Ordnerpfad konnte nicht vergessen werden

# The start of a failure notice: opening a Project's Instructions failed. A reason follows it.
app-couldnt-open-the-instructions = Anweisungen konnten nicht geöffnet werden

# The notice when something is asked of Concierge before its setup is finished.
app-concierge-isnt-set-up-yet-finish-on = Concierge ist noch nicht eingerichtet. Schließen Sie zuerst die Einrichtung ab.

# The start of a failure notice: starting the install of Claude Code failed. A reason follows it.
app-couldnt-start-installing = Installation konnte nicht gestartet werden

# The start of a failure notice: stopping the install of Claude Code failed. A reason follows it.
app-couldnt-stop-installing = Installation konnte nicht gestoppt werden

# The start of a failure notice: starting Claude's sign-in failed. A reason follows it.
app-couldnt-start-signing-in = Anmeldung konnte nicht gestartet werden

# The start of a failure notice: cancelling Claude's sign-in failed. A reason follows it.
app-couldnt-cancel-signing-in = Anmeldung konnte nicht abgebrochen werden

# The name of the global shortcut that opens or closes the Quick panel, in the desktop's own shortcut settings.
app-open-or-close-the-concierge-quick-panel = Concierge-Schnellfenster öffnen oder schließen

# The name of the global shortcut that sends the copied text to Concierge (macOS), in the desktop's shortcut settings.
app-send-copied-text-to-concierge = Kopierten Text an Concierge senden

# The name of the global shortcut that sends the selected text to Concierge (Linux), in the desktop's shortcut settings.
app-send-selection-to-concierge = Auswahl an Concierge senden

# Why the daemon can't start: the app's code signature was refused. Shown in Settings after a lead-in.
app-bad-signature = macOS akzeptiert die Signatur dieser Kopie nicht; installieren Sie Concierge neu

# A refusal from macOS's background-service manager. `said` is the system's description, `code` its error code to look up.
app-service-error = { $said } (SMAppService-Fehler { $code })

# Why the daemon can't start from an app without its launch agent. Shown in Settings after a lead-in.
app-missing-part = dieser Kopie von Concierge fehlt ein Teil; installieren Sie sie neu

# Why the daemon doesn't start while the user has its launch agent turned off. `where` names the macOS settings page.
app-agent-turned-off = Concierge darf nicht im Hintergrund laufen; schalten Sie es in { $where } ein

# Shown when a pasted picture can't be kept (Linux). The two names are environment variables and stay as written.
app-nowhere-for-pictures-linux = Weder XDG_CACHE_HOME noch HOME ist gesetzt, daher gibt es keinen Ort für ein eingefügtes Bild.

# Shown when a pasted picture can't be kept (macOS). HOME is an environment variable and stays as written.
app-nowhere-for-pictures-macos = HOME ist nicht gesetzt, daher gibt es keinen Ort für ein eingefügtes Bild.

# Shown when a picture can't be copied because the desktop has no clipboard Concierge can reach.
app-no-clipboard = Es gibt keine Zwischenablage für das Bild: Der Desktop bietet weder Wayland-Datensteuerung noch X11.

# What the Automation form says once a save went through.
app-saved = Gespeichert.

# What the Automation form says once Run now started a Run on this computer.
app-started-a-run-it-shows-under-runs = Lauf gestartet. Er erscheint unter „Läufe“.

# What the Automation form says once its trigger's secret was replaced.
app-made-a-new-secret-the-old-one = Neues Secret erstellt. Das alte funktioniert nicht mehr.

# What the Automation editor says when there is nowhere to write the prompt file.
app-concierge-cant-find-your-cache-directory-so = Concierge findet Ihr Cache-Verzeichnis nicht und kann den Prompt daher nicht in Ihrem Editor öffnen.

# The start of a failure notice: opening an Automation's prompt in the user's editor failed. A reason follows it.
app-couldnt-open-the-prompt-in-your-editor = Prompt konnte nicht in Ihrem Editor geöffnet werden

# What the Automation editor says once it took in a save from the user's editor.
app-took-in-the-prompt-you-saved-in = Der in Ihrem Editor gespeicherte Prompt wurde übernommen. „Speichern“ behält ihn.

app-couldnt-read-the-prompt-you-saved = Der in Ihrem Editor gespeicherte Prompt konnte nicht gelesen werden

# The notice when the composer's @ file search failed. `error` says why.
app-couldnt-look-for-files = Dateisuche fehlgeschlagen. ({ $error })

# The start of a failure notice: sending the user's answer to a Computer use request failed. A reason follows it.
app-couldnt-send-your-answer = Antwort konnte nicht gesendet werden

# The start of a failure notice: stopping a Computer use session failed. A reason follows it.
app-couldnt-stop-computer-use = Computersteuerung konnte nicht gestoppt werden

# The start of a failure notice: starting a Computer use session failed. A reason follows it.
app-couldnt-start-computer-use = Computersteuerung konnte nicht gestartet werden

# What "Couldn't change ..." names when several Connectors were changed at once. Lowercase: it sits inside a sentence.
app-the-connectors = die Connectors

# The notice when saving a Connector's setting failed. `subject` is the Connector's name, or "the Connectors"; `error` says why.
app-couldnt-change-connectors = Änderung fehlgeschlagen ({ $subject }). Bitte erneut versuchen. ({ $error })

# The notice when reading Ensemblr's Projects failed. `what` is the sentence saying it, `error` why.
# Same as English.
app-links-read-failed = { $what }. ({ $error })

# The folder chooser's confirm button (it attaches the chosen Folder).
app-attach = Anhängen

# What the UI says when the folder chooser can't open on Linux. The portal package names stay as written.
app-no-file-chooser-linux = Concierge konnte keine Dateiauswahl öffnen. Installieren Sie ein XDG-Desktop-Portal, das eine hat, etwa xdg-desktop-portal-gtk oder xdg-desktop-portal-kde.

# What the UI says when the folder chooser can't open on macOS.
app-no-file-chooser-macos = Concierge konnte keine Dateiauswahl öffnen.

# What a picture's placeholder says when the daemon couldn't be asked about it.
app-couldnt-ask-for-it-it-shows-once = Anfrage fehlgeschlagen. Es erscheint, sobald Concierge wieder da ist.

# Why a picture isn't shown: it is outside the Task's Folders.
app-picture-its-outside-this-tasks-folders = Es liegt außerhalb der Ordner dieser Aufgabe.

# Why a picture isn't shown: loading pictures from the web is off.
app-picture-pictures-from-the-web-are-off-in = Bilder aus dem Web sind in den Einstellungen ausgeschaltet.

# Why a picture isn't shown: its web address isn't https.
app-picture-its-address-isnt-secure-so-it-wasnt = Die Adresse ist nicht sicher, daher wurde es nicht geladen.

# Why a picture isn't shown: the Task's Access level can't reach the web.
app-picture-this-tasks-access-level-doesnt-reach-the = Die Zugriffsstufe dieser Aufgabe erreicht das Web nicht.

# Why a picture isn't shown: the file doesn't exist.
app-picture-theres-no-such-file = Diese Datei gibt es nicht.

# Why a picture isn't shown: the file is over the size limit.
app-picture-its-larger-than-10-mb = Es ist größer als 10 MB.

# Why a picture isn't shown: the file isn't an image.
app-picture-it-isnt-a-picture = Es ist kein Bild.

# Why a picture isn't shown: the address didn't answer.
app-picture-couldnt-reach-it = Nicht erreichbar.

# Why a picture isn't shown: its address is on the local network, which answers can't reach.
app-picture-local-address = Es liegt im Netzwerk dieses Computers, das Antworten nicht erreichen können.

# What the dialog says when the Accounts pane was busy at its last step.
app-another-request-about-the-accounts-is-running = Eine andere Anfrage zu den Konten läuft. Versuchen Sie es gleich noch einmal.

# The notice when deleting a Memory file failed. `name` is the file's name, `error` why.
app-couldnt-delete-memory-file = { $name } konnte nicht gelöscht werden. Bitte erneut versuchen. ({ $error })

# The start of a failure notice: changing the Task's model failed. A reason follows it.
app-couldnt-change-the-model = Modell konnte nicht geändert werden

# The start of a failure notice: changing the Task's thinking level failed. A reason follows it.
app-couldnt-change-the-thinking-level = Denkstufe konnte nicht geändert werden

# The start of a failure notice: changing the Task's agent (Harness) failed. A reason follows it.
app-couldnt-change-the-agent-for-this-task = Agent dieser Aufgabe konnte nicht geändert werden

# The start of a failure notice: changing which Account a Task syncs to failed. A reason follows it.
app-couldnt-change-where-this-task-syncs = Abgleichsziel dieser Aufgabe konnte nicht geändert werden

# The start of a failure notice: changing the Task's Access level; `access` is the level's name failed. A reason follows it.
app-couldnt-change-access = Zugriffsstufe konnte nicht auf { $access } geändert werden

# The start of a failure notice: turning a Grant on for a Task failed. A reason follows it.
app-couldnt-switch-grant-on = { $grant } konnte nicht eingeschaltet werden

# The start of a failure notice: turning a Grant off for a Task failed. A reason follows it.
app-couldnt-switch-grant-off = { $grant } konnte nicht ausgeschaltet werden

# The open panel's button when Open with… asks which app to use.
app-open = Öffnen

# What the Share picker says when there is nothing to send.
app-theres-nothing-to-share = Es gibt nichts zu teilen.

# What the Share picker says when the shortcut found no selected text and the clipboard is empty.
app-no-text-is-selected-and-the-clipboard = Kein Text ist ausgewählt, und die Zwischenablage enthält keinen.

# Notice when the AppImage couldn't install itself as the app started. { $reason } is the system's own error, in English.
app-couldnt-set-up-start-at-login = Concierge konnte sich nicht für den Start bei der Anmeldung einrichten. Führen Sie zum erneuten Versuch das AppImage mit --install im Terminal aus. ({ $reason })
