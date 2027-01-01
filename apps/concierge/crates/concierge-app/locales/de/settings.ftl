
## Settings: the model and state layers (defaults, storage, network, about, shortcuts, skills, open at login, keys)

# Defaults for new Tasks, line at the top of the pane. `concierge chat` is a command; keep it in backticks.
settings-m-defaults-applies-to = Gilt für neue Aufgaben aus dem Hauptfenster, dem Schnellfenster und `concierge chat`. Automationen behalten ihre eigenen Einstellungen.

# Defaults for new Tasks, note under the "Follow my last choice" switch.
settings-m-defaults-follow-note = Wenn Sie Zugriffsstufe oder Freigabemodus einer Aufgabe wechseln, starten auch neue Aufgaben damit.

# Note after a change switched Grants off. { $name } is a Grant such as Browser control, { $level } the Access level.
settings-m-defaults-off-one = { $name } ist jetzt aus: { $level } erlaubt es nicht.

# Same for several Grants. { $names } is a list of Grants.
settings-m-defaults-off-many = { $names } sind jetzt aus: { $level } erlaubt sie nicht.

# Confirm dialog title before every new Task starts at Full access.
settings-m-defaults-full-title = Jede neue Aufgabe mit Vollzugriff starten?

# Confirm dialog text for Full access.
settings-m-defaults-full-detail = Neue Aufgaben handeln als Sie, ohne Abschirmung.

# Confirm button for Full access.
settings-m-defaults-full-confirm = Vollzugriff verwenden

# Confirm dialog title before every new Task starts in Never ask mode.
settings-m-defaults-never-ask-title = Jede neue Aufgabe mit „Nie fragen“ starten?

# Confirm dialog title before every new Task starts in Auto mode.
settings-m-defaults-auto-title = Jede neue Aufgabe mit „Auto“ starten?

# Confirm dialog text for Auto mode.
settings-m-defaults-auto-detail = Neue Aufgaben führen alles innerhalb ihrer Zugriffsstufe ohne Rückfrage aus.

# Confirm button for Auto mode.
settings-m-defaults-auto-confirm = „Auto“ verwenden

# Confirm dialog title before a Grant is on for every new Task. { $grant } is the Grant's name.
settings-m-defaults-grant-title = Jede neue Aufgabe mit { $grant } starten?

# Confirm dialog text for the browser control Grant.
settings-m-defaults-grant-detail-browser = Neue Aufgaben können Ihren echten, angemeldeten Browser nutzen.

# Confirm dialog text for the computer use Grant.
settings-m-defaults-grant-detail-computer = Mit Ihrer Erlaubnis können neue Aufgaben Ihren Bildschirm sehen und Maus und Tastatur steuern. Die Erlaubnis gilt jeweils für einen Turn.

# Confirm button for a Grant. { $grant } is the Grant's name.
settings-m-defaults-grant-confirm = { $grant } einschalten

# Access level row note. { $note } is what the level allows, { $names } the Grants it switches off.
settings-m-defaults-level-switches-off = { $note } Schaltet { $names } aus.

# Approval mode row note for Ask.
settings-m-defaults-mode-ask = Fragt vor jedem Schreiben, Shell-Befehl und jeder ausgehenden Aktion.

# Approval mode row note for Auto.
settings-m-defaults-mode-auto = Macht weiter, fragt aber vor dem endgültigen Löschen außerhalb des eigenen Scratch der Aufgabe.

# Approval mode row note for Never ask. Ask first is a Connector setting.
settings-m-defaults-mode-never-ask = Hält nicht zum Fragen an, außer bei Connectors auf „Erst fragen“.

# Model and thinking level lists, first row: Claude Code's own default.
settings-m-defaults-claude-code-default = Standard von Claude Code

# Model list, shown while Claude Code has not said which models it offers.
settings-m-defaults-models-unknown = Die Modelle erscheinen, sobald Claude gestartet ist.

# Model list, line under the first row when Claude Code gives no description.
settings-m-defaults-whichever-model = Das Modell, das Claude Code wählt.

# Model list, line under the first row when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-in-use-until = In Gebrauch, bis Claude Code { $name } wieder anbietet.

# Model list, warning when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-no-longer-offered = Claude Code bietet { $name } nicht mehr an. Neue Aufgaben starten mit dem Standard von Claude Code.

# Model name with the 1M token context suffix. { $name } is the model alias, such as Sonnet.
settings-m-defaults-wide-context = { $name } (1M Kontext)

# Thinking level row, line under Claude Code default.
settings-m-defaults-think-default-detail = Claude Code entscheidet, wie lange es nachdenkt.

# Thinking level row name.
settings-m-defaults-think-low = Niedrig

# Thinking level row, line under Low.
settings-m-defaults-think-low-detail = Am schnellsten

# Thinking level row name.
settings-m-defaults-think-medium = Mittel

# Thinking level row, line under Medium.
settings-m-defaults-think-medium-detail = Ausgewogen

# Thinking level row name.
settings-m-defaults-think-high = Hoch

# Thinking level row, line under High.
settings-m-defaults-think-high-detail = Gründlicher

# Thinking level row name.
settings-m-defaults-think-xhigh = Sehr hoch

# Thinking level row, line under Extra high.
settings-m-defaults-think-xhigh-detail = Noch gründlicher

# Thinking level row name.
settings-m-defaults-think-max = Maximal

# Thinking level row, line under Max.
settings-m-defaults-think-max-detail = Am gründlichsten

# Storage settings, line at the top of the pane.
settings-m-storage-intro = Ihre Aufgaben und alles, was Concierge und seine Aufgaben auf diesem Computer ablegen, auch gelöschte Aufgaben. Hier entfernte Dateien landen im Papierkorb.

# Storage settings, line under the "Clean up deleted Tasks" button: what it takes and what it leaves.
settings-m-storage-cleanup-line = Ihr Scratch und die Sitzungsdateien ihrer Agenten. Dateien, die sie in Ihren Ordnern oder im Home-Verzeichnis erstellt haben, bleiben: Entfernen Sie diese einzeln unter „Aufgaben“.

# Storage settings, line above the list of Tasks.
settings-m-storage-tasks-line = Jede aktive Aufgabe und jede gelöschte, die noch Dateien auf dem Datenträger hat, samt dem, was sie belegt. Wählen Sie mehrere aus, um sie gemeinsam zu löschen.

# Storage settings, line above the orphans: files that belong to no Task.
settings-m-storage-orphans-line = Scratch-Ordner und Claude-Code-Dateien, die zu keiner Aufgabe gehören, die Concierge kennt.

# Storage settings, note under the speech model row: what removing it costs.
settings-m-storage-speech-model-note = Das Diktat lädt das benötigte Modell bei der nächsten Nutzung erneut.

# Storage settings, tooltip on a disabled Move to trash button for a live Task's Scratch or Claude Code files.
settings-m-storage-in-use = Diese Daten werden noch von der Aufgabe verwendet. Um sie zu entfernen, löschen Sie die Aufgabe.

# Storage settings, tooltip on a disabled Move to trash button for an Output outside the cleanable folders.
settings-m-storage-outside = Es liegt außerhalb der Ordner, die Concierge bereinigen darf.

# Storage settings, title for a Task that has no title yet.
settings-m-storage-untitled = Ohne Titel

# Storage settings, filter choice: all Tasks, live and deleted.
settings-m-storage-shown-all = Alle

# Storage settings, filter choice: only Tasks that were not deleted.
settings-m-storage-shown-live = Aktiv

# Storage settings, filter choice: only deleted Tasks.
settings-m-storage-shown-deleted = Gelöscht

# Storage settings, sort choice: largest first.
settings-m-storage-sort-size = Größe

# Storage settings, sort choice: latest first.
settings-m-storage-sort-date = Datum

# Storage settings, Project filter choice for a Project without a name.
settings-m-storage-unnamed-project = Unbenanntes Projekt

# Storage settings, Project filter choice for Tasks in no Project.
settings-m-storage-no-project = Kein Projekt

# Storage settings, Project filter button when no Project is picked.
settings-m-storage-all-projects = Alle Projekte

# Dialog title before a deleted Task is removed from the Sync server. { $title } is the Task's title.
settings-m-storage-remove-title = „{ $title }“ vom Server entfernen?

# Dialog text under that title. { $server } is the Sync server's host.
settings-m-storage-remove-note = Verlauf, Dateien und veröffentlichte Kopien werden endgültig von { $server } gelöscht. Ihre Rechner und die der Personen, mit denen Sie diese Inhalte geteilt haben, behalten ihre Kopien bis zum nächsten Abgleich. Dann werden auch diese Kopien gelöscht. Das lässt sich nicht rückgängig machen.

# Task title used inside the remove-from-server question when the Task has no title.
settings-m-storage-untitled-task = Aufgabe ohne Titel

# Line under a Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-active = Aktiv { $when }

# Line under a deleted Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-deleted = Gelöscht { $when }

# Storage totals bar legend: Task Scratch folders.
# Same as English.
settings-m-storage-share-scratch = Scratch

# Storage totals bar legend: files attached to messages.
settings-m-storage-share-attachments = Anhänge

# Storage totals bar legend: Outputs kept outside a Scratch folder.
settings-m-storage-share-outputs-elsewhere = Ausgaben außerhalb von Scratch

# Storage totals bar legend: Claude Code session files.
settings-m-storage-share-claude-sessions = Claude-Code-Sitzungen

# Storage totals bar legend: Codex session files.
settings-m-storage-share-codex-sessions = Codex-Sitzungen

# Storage totals bar legend: Pi session files.
settings-m-storage-share-pi-sessions = Pi-Sitzungen

# Storage totals bar legend: Muse Code session files.
settings-m-storage-share-muse-sessions = Muse-Code-Sitzungen

# Storage totals bar legend: downloaded speech models.
settings-m-storage-share-speech-models = Sprachmodelle

# Storage totals bar legend: Concierge's database.
settings-m-storage-share-database = Datenbank

# Storage item kind label: a Scratch folder.
# Same as English.
settings-m-storage-kind-scratch = Scratch

# Storage item kind label: an Output the Task created.
settings-m-storage-kind-created = Erstellt

# Storage item kind label: an Output the Task changed.
settings-m-storage-kind-changed = Geändert

# Storage item kind label: a folder the Task works in.
settings-m-storage-kind-work-folder = Arbeitsordner

# Storage item kind label: the downloaded speech model.
settings-m-storage-kind-speech-model = Sprachmodelle

# Storage item line when the file is gone.
settings-m-storage-missing = Fehlt

# Storage item line. { $size } is a size such as 2.1 MB.
settings-m-storage-in-attachments = { $size } in Anhängen

# Storage item line for an Output or work folder inside the Task's Scratch.
settings-m-storage-in-scratch = In ihrem Scratch

# Summary of files a bulk action moves to the trash, such as "3 items, 2.1 MB".
settings-m-storage-batch-summary = { $count ->
    [one] { $count } Element, { $size }
   *[other] { $count } Elemente, { $size }
}

# Count of files, such as "3 items".
settings-m-storage-items = { $count ->
    [one] { $count } Element
   *[other] { $count } Elemente
}

# Message after files were moved to the trash. { $size } is the space freed.
settings-m-storage-trashed = { $count ->
    [one] { $count } Element ({ $size }) in den Papierkorb gelegt.
   *[other] { $count } Elemente ({ $size }) in den Papierkorb gelegt.
}

# Storage settings, tooltip on a deleted Task that can't be picked for bulk cleanup.
settings-m-storage-nothing-to-clean = Es sind nur Dateien in Ihren Ordnern oder im Home-Verzeichnis übrig: Entfernen Sie sie einzeln.

settings-m-storage-hidden-tasks = { $count ->
    [one] { $count } gelöschte Aufgabe ohne Dateien auf der Festplatte ist ausgeblendet.
   *[other] { $count } gelöschte Aufgaben ohne Dateien auf der Festplatte sind ausgeblendet.
}

# Storage settings, bulk summary under the list. "Tasks" are Concierge Tasks.
settings-m-storage-bulk-summary = { $count ->
    [one] { $count } Aufgabe, { $size }
   *[other] { $count } Aufgaben, { $size }
}

# Dialog title before deleting one picked Task. { $title } is the Task's title.
settings-m-storage-bulk-delete-one = „{ $title }“ löschen?

# Dialog title before deleting several picked Tasks.
settings-m-storage-bulk-delete-many = { $count ->
    [one] { $count } Aufgabe löschen?
   *[other] { $count } Aufgaben löschen?
}

# Dialog text when the one picked Task was deleted already. { $size } is the space its files take.
settings-m-storage-bulk-description-already-one = Sie wurde schon gelöscht. Ihr Scratch und ihre Sitzungsdateien ({ $size }) kommen in den Papierkorb. Dateien, die sie in Ihren Ordnern oder im Home-Verzeichnis erstellt hat, bleiben.

# Dialog text when every picked Task was deleted already.
settings-m-storage-bulk-description-already-many = Sie wurden schon gelöscht. Ihr Scratch und ihre Sitzungsdateien ({ $size }) kommen in den Papierkorb. Dateien, die sie in Ihren Ordnern oder im Home-Verzeichnis erstellt haben, bleiben.

# Dialog text when the one picked Task is live.
settings-m-storage-bulk-description-live-one = Ihre Unterhaltung geht verloren, ihr Scratch und ihre Sitzungsdateien ({ $size }) kommen in den Papierkorb. Dateien, die sie in Ihren Ordnern oder im Home-Verzeichnis erstellt hat, bleiben.

# Dialog text when several live Tasks are picked.
settings-m-storage-bulk-description-live-many = Ihre Unterhaltungen gehen verloren, ihr Scratch und ihre Sitzungsdateien ({ $size }) kommen in den Papierkorb. Dateien, die sie in Ihren Ordnern oder im Home-Verzeichnis erstellt haben, bleiben.

# Dialog text when live Tasks are picked together with exactly one that was deleted already.
settings-m-storage-bulk-description-mixed-one = Ihre Unterhaltungen gehen verloren, ihr Scratch und ihre Sitzungsdateien ({ $size }) kommen in den Papierkorb. 1 davon wurde schon gelöscht und hat nur noch Dateien. Dateien, die sie in Ihren Ordnern oder im Home-Verzeichnis erstellt haben, bleiben.

# Dialog text when live Tasks are picked together with { $already } that were deleted already (two or more).
settings-m-storage-bulk-description-mixed-many = Ihre Unterhaltungen gehen verloren, ihr Scratch und ihre Sitzungsdateien ({ $size }) kommen in den Papierkorb. { $already } davon wurden schon gelöscht und haben nur noch Dateien. Dateien, die sie in Ihren Ordnern oder im Home-Verzeichnis erstellt haben, bleiben.

# Storage settings, row over the list while nothing is picked.
settings-m-storage-select-all = Alle auswählen

# Storage settings, row over the list. { $picked } of { $selectable } Tasks are picked and take { $size }.
settings-m-storage-selection-line = { $picked } von { $selectable } ausgewählt · { $size }

# Message after Tasks were deleted from the Storage list.
settings-m-storage-bulk-deleted = { $count ->
    [one] { $count } Aufgabe gelöscht.
   *[other] { $count } Aufgaben gelöscht.
}

# Error when the one live Task could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-one = Die Aufgabe konnte nicht gelöscht werden. ({ $error })

# Error when some of several live Tasks could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-many = { $failed } von { $asked } Aufgaben konnten nicht gelöscht werden. ({ $error })

# Delete Task dialog text when the Task's storage was not read yet.
settings-m-storage-deletion-general = Ihre Unterhaltung geht verloren, ihr Scratch und ihre Sitzungsdateien kommen in den Papierkorb. Dateien, die sie in Ihren Ordnern geändert hat, bleiben.

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-scratch = ihr Scratch ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-claude = ihre Claude-Code-Sitzung ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-codex = ihre Codex-Sitzung ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-pi = ihre Pi-Sitzung ({ $size })

# Part of the delete question: the Muse Code session. { $size } is its size, such as 48 KB.
settings-m-storage-deletion-muse = ihre Muse-Code-Sitzung ({ $size })

# Delete Task dialog text when no files go to the trash.
settings-m-storage-deletion-nothing = Ihre Unterhaltung geht verloren.

# Delete Task dialog text when one thing goes to the trash. { $what } is such as "its Scratch (2.1 MB)".
settings-m-storage-deletion-one = Ihre Unterhaltung geht verloren, und { $what } kommt in den Papierkorb.

# Delete Task dialog text when two things go to the trash.
settings-m-storage-deletion-two = Ihre Unterhaltung geht verloren, und { $first } und { $second } kommen in den Papierkorb.

# Delete Task dialog, added after the text above when the Task created Outputs outside its Scratch.
settings-m-storage-deletion-with-outputs = { $moved } Die Aufgabe hat auch die folgenden Dateien erstellt. Nur ausgewählte Dateien werden mit entfernt.

# Network settings, line at the top of the pane: what the lists are for and when a change takes hold.
settings-m-network-applies-to = Gilt für jede Aufgabe und jeden Lauf unterhalb von Home-Zugriff, beim nächsten Start ihres Agenten. Ein bereits laufender behält die Hosts, mit denen er gestartet ist.

# Network settings note on what no list can do. `:28981` is a port.
settings-m-network-ports-note = Unterhalb von Home-Zugriff erreichen Aufgaben nur die Ports 80 und 443. Für einen anderen Port, etwa Paperless auf `:28981`, nutzen Sie Home-Zugriff.

# Network settings note on why a host on this computer can stay blocked after it was added.
settings-m-network-localhost-note = Ein Name, der nur auf diesen Computer zeigt, bleibt gesperrt, solange nicht auch `localhost` oder seine Adresse aufgeführt ist.

# Network settings line above the user's own hosts. Folder access and Sandboxed are access levels.
settings-m-network-your-hosts-line = Aufgaben mit Ordnerzugriff können diese Hosts erreichen. Abgeschirmte Aufgaben erreichen nur die Hosts, die ihr Harness benötigt.

# Network settings line above a Connector's hosts. Home access, Sandboxed are access levels.
settings-m-network-servers-line = Jeder Connector erreicht seine Hosts in jeder Stufe unterhalb von Home-Zugriff, Abgeschirmt eingeschlossen.

# Network settings line above the built-in hosts.
settings-m-network-built-in-line = Jede Aufgabe hat diese bereits.

# Network settings line above the hosts a Task's proxy refused.
settings-m-network-refused-line = Aufgaben wurde der Zugriff auf diese Hosts verweigert. Fügen Sie einen Host hinzu, um ihn für Aufgaben mit Ordnerzugriff freizugeben.

# Alert note when the network settings file is invalid; what is wrong with the file shows under it.
settings-m-network-problem-note = Aufgaben unterhalb von Vollzugriff können nicht starten, bis die Netzwerkeinstellungsdatei repariert ist. Öffnen Sie sie, beheben Sie unten das Problem und versuchen Sie es erneut.

# Placeholder of the host field while it is empty.
# Same as English.
settings-m-network-placeholder = example.com

# Refusal under the host field when the host is already listed. { $host } is the typed host.
settings-m-network-already-in-list = `{ $host }` steht schon in dieser Liste.

# Refusal under the host field when a listed pattern covers the typed host.
settings-m-network-list-covers = `{ $listed }` in dieser Liste deckt `{ $host }` schon ab.

settings-m-network-invalid = `{ $host }` ist weder ein Hostname noch ein `*.`-Platzhalter noch eine IP-Adresse.
settings-m-network-apex = Das deckt die Subdomains von { $apex } ab, nicht { $apex } selbst. Fügen Sie { $apex } zusätzlich hinzu, wenn Sie es auch brauchen.
settings-m-network-shared-service = { $service } hostet Websites für beliebige Personen, daher erreichen Aufgaben mit *.{ $service } jede davon, auch die von Fremden. Tragen Sie stattdessen den genauen Host ein.
settings-m-network-top-level = *.{ $domain } deckt jede Website unter .{ $domain } ab. Tragen Sie stattdessen die Hosts ein, die Sie brauchen.

# Refusal under the host field when a built-in host is reached at every access level.
settings-m-network-reached-every-level = Jede Stufe erreicht `{ $host }` schon.

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-every-level-through = Jede Stufe erreicht `{ $host }` schon, über `{ $through }`.

# Refusal under the host field when a built-in host is reached by Folder access.
settings-m-network-reached-folder-access = Ordnerzugriff erreicht `{ $host }` schon.

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-folder-access-through = Ordnerzugriff erreicht `{ $host }` schon, über `{ $through }`.

# About, and the copied version info: the build of a development build.
settings-m-about-development-build = Entwicklungs-Build

# About, "Installed" row: the app was built from source, not installed as an AppImage or from Nix.
settings-m-about-install-mac-app = Mac-App
settings-m-about-install-source = Aus dem Quellcode gebaut

# Copied version info line. { $build } is a commit and date, or the development build text.
# Same as English.
settings-m-about-build-line = Build: { $build }

# Copied version info line. { $install } is AppImage, Nix or the built-from-source text.
settings-m-about-installed-line = Installiert: { $install }

# Copied version info line. { $id } is the app id, such as dev.ensemblr.concierge.
settings-m-about-app-id-line = App-ID: { $id }

# Copied version info line. { $version } is the daemon's version.
settings-m-about-service-line = Hintergrunddienst: { $version }

# Row label in the report's App section.
# Same as English.
settings-m-about-row-version = Version

# Row label in the report's App section.
# Same as English.
settings-m-about-row-build = Build

# Row label in the report's App section.
settings-m-about-row-installed = Installiert

# Row label in the report's App section.
settings-m-about-row-app-id = App-ID

# Shortcuts settings, command name: start a new chat.
settings-m-shortcuts-label-new-chat = Neuer Chat

# Shortcuts settings, command name: open Settings.
settings-m-shortcuts-label-open-settings = Einstellungen öffnen

# Shortcuts settings, command name: search across all Tasks.
settings-m-shortcuts-label-search-tasks = Alle Aufgaben durchsuchen

# Shortcuts settings, command name: go to the previous Task in the sidebar.
settings-m-shortcuts-label-previous-task = Vorherige Aufgabe

# Shortcuts settings, command name: go to the next Task in the sidebar.
settings-m-shortcuts-label-next-task = Nächste Aufgabe

# Shortcuts settings, command name: scroll to the message the user wrote before.
settings-m-shortcuts-label-previous-prompt = Vorheriger Prompt

# Shortcuts settings, command name: scroll to the message the user wrote after.
settings-m-shortcuts-label-next-prompt = Nächster Prompt

# Shortcuts settings, command name: toggle the sidebar.
settings-m-shortcuts-label-toggle-sidebar = Seitenleiste ein- oder ausblenden

# Shortcuts settings, command name: toggle the Outputs panel.
settings-m-shortcuts-label-toggle-outputs = Ausgaben ein- oder ausblenden

# Shortcuts settings, command name on macOS: the app stays in the menu bar, so this closes windows only.
settings-m-shortcuts-label-close-all-windows = Alle Fenster schließen

# Shortcuts settings, command name on Linux: quit the app.
settings-m-shortcuts-label-quit = Beenden

# Shortcuts settings, line under the search command.
settings-m-shortcuts-description-search-tasks = Setzt den Cursor ins Suchfeld der Seitenleiste.

# Shortcuts settings, line under the previous and next prompt commands.
settings-m-shortcuts-description-prompt-jump = Scrollt die offene Aufgabe zu der Nachricht, die Sie davor oder danach geschrieben haben.

# Shortcuts settings, line under the close-all-windows command on macOS.
settings-m-shortcuts-description-quit-mac = Concierge läuft weiter in der Menüleiste. Beenden Sie es über das Menüleistensymbol.

# Shortcuts settings, line under the quit command on Linux.
settings-m-shortcuts-description-quit = Funktioniert in jedem Concierge-Fenster.

# Shortcuts settings, warning under a command whose keystroke another command has. { $command } is that command's name.
settings-m-shortcuts-clash-command = Auch das Kürzel für { $command }

# Shortcuts settings, warning under a command whose keystroke text fields act on.
settings-m-shortcuts-clash-text-fields = Textfelder nutzen diese Taste

# Send key setting, detail under the Enter option on Linux.
settings-m-shortcuts-detail-enter-linux = Umschalt+Eingabe fügt eine neue Zeile ein.

# Send key setting, detail under the Enter option on macOS. ⇧ is the Shift key glyph.
settings-m-shortcuts-detail-enter-mac = ⇧Eingabe fügt eine neue Zeile ein.

# Send key setting, detail under the Ctrl+Enter (⌘Enter on macOS) option.
settings-m-shortcuts-detail-ctrl-enter = Eingabe fügt eine neue Zeile ein.

# Composer hint. { $keys } is the key that sends, such as Enter or Ctrl+Enter.
settings-m-shortcuts-hint-send = { $keys } zum Senden

# Quick panel hint under an answer. { $keys } is the key that sends.
settings-m-shortcuts-hint-quick-panel = { $keys } fragt · Esc schließt

# Skills section, text under the section title. Scratch is a Task's own folder.
settings-m-skills-intro = Skills sind Anweisungen, die jeder Agent lädt, wenn die Aufgabe passt. Sie werden mit Ihren anderen Rechnern abgeglichen. Unterhalb von Vollzugriff legt eine Aufgabe neue Skills in ihrem Scratch ab, damit Sie sie hinzufügen.

# Skills section, line under the Concierge Skills title.
settings-m-skills-concierge-line = Neue Aufgaben bekommen die eingeschalteten, neben den eigenen jedes Agenten.

# Skills section, shown when the list of Concierge Skills is empty.
settings-m-skills-none-yet = Noch keine Concierge-Skills. Fügen Sie einen hinzu, und jeder Agent kann ihn nutzen.

# Skills section, line under the agents' own skills title.
settings-m-skills-harnesses-line = Von den Agenten selbst verwaltet, daher listet Concierge sie nur auf. Fügen Sie sie im Agenten hinzu oder entfernen Sie sie dort.

# Skills section, shown when an agent's list holds none.
settings-m-skills-no-own = Noch keine eigenen Skills.

# Delete dialog title. { $name } is the Skill's name.
settings-m-skills-delete-title = „{ $name }“ löschen?

# Delete dialog text under the title.
settings-m-skills-delete-note = Neue Aufgaben bekommen ihn nicht mehr, auf jedem Rechner Ihres Kontos. Das lässt sich nicht rückgängig machen.

# Count of an agent's own skills, next to its name.
settings-m-skills-counted = { $count ->
    [0] Keine Skills
    [one] { $count } Skill
   *[other] { $count } Skills
}

# Where an agent keeps its skills, one folder. { $directory } is a path in backticks, drawn as code.
settings-m-skills-looks-in-one = Sucht in { $directory }.

# Where an agent keeps its skills, several folders. { $first } is a comma-separated list of paths in backticks, { $last } the final one.
settings-m-skills-looks-in-many = Sucht in { $first } und { $last }.

# Skill editor title for a new Skill.
settings-m-skills-new-title = Neuer Skill

# Skill editor title for an existing Skill. { $name } is the Skill's name.
settings-m-skills-edit-title = { $name } bearbeiten

# Where on macOS the user turns Concierge back on after turning it off. Match the wording of the system's own Settings app.
settings-m-open-at-login-login-items = Systemeinstellungen › Allgemein › Anmeldeobjekte & Erweiterungen

# Open at login row where a Nix configuration decides.
settings-m-open-at-login-managed-by-nix = Wird von Ihrer Nix-Konfiguration verwaltet.

# Open at login row when the user turned the Mac app off in System Settings. { $where } is the System Settings path.
settings-m-open-at-login-system-settings = Concierge ist in { $where } ausgeschaltet. Schalten Sie es dort wieder ein.

# Open at login row on Linux where home-manager decides. { $option } is a home-manager option name.
settings-m-open-at-login-nix-linux = Ändern Sie es mit `{ $option }`.

# Open at login row on macOS where a Nix configuration decides.
settings-m-open-at-login-nix-mac = Ändern Sie es dort, wo Ihre Nix-Konfiguration Concierge startet.

# Open at login row when the AppImage leaves the autostart entry to another installation.
settings-m-open-at-login-other-installation = Concierge ist hier auch auf anderem Weg installiert, etwa mit home-manager, und das AppImage lässt diese Installation in Ruhe. Ändern Sie es dort, wo diese Installation eingerichtet ist.

# Open at login row on Linux for a build that is neither the AppImage nor started by Nix.
settings-m-open-at-login-nothing-linux = Nur das AppImage oder Concierge aus Nix öffnet sich bei der Anmeldung. Dieser Build ist keins von beidem.

# Open at login row on macOS for a binary run outside its app bundle.
settings-m-open-at-login-nothing-mac = Nur Concierge.app in Programme öffnet sich bei der Anmeldung. Dieser Build läuft außerhalb des App-Bundles.

# Recovery key field, while it is empty. Shows the shape of the key; keep the groups of four.
# Same as English.
settings-m-keys-placeholder = XXXX-XXXX-XXXX-…

# Recovery key row while signing in to an Account that exists already.
settings-m-keys-sign-in-key-line = Alles im Konto ist damit verschlüsselt. Ohne ihn meldet sich dieser Rechner an, gleicht aber nichts ab.

# Row that unlocks an Account. The key is 32 letters and digits.
settings-m-keys-unlock-line = 32 Buchstaben und Ziffern, wie Sie ihn notiert haben.

# Fingerprint row in Settings. Collaborators are the people a Task is shared with.
settings-m-keys-fingerprint-line = Diesen Fingerabdruck sehen Ihre Mitwirkenden. Teilen Sie erst wieder Inhalte, wenn der angezeigte Fingerabdruck auf beiden Seiten übereinstimmt.

# Recovery key row of an Account that can make a new key.
settings-m-keys-recovery-row-line = Öffnet dieses Konto auf einem neuen Rechner.

# Dialog title before a new Recovery key replaces the old one.
settings-m-keys-new-key-title = Neuen Wiederherstellungsschlüssel erstellen?

# Dialog note under the new-key question.
settings-m-keys-new-key-note = Der Wiederherstellungsschlüssel, den Sie jetzt haben, funktioniert dann nicht mehr. Ein neuer Rechner kann das Konto nur noch mit dem neuen Schlüssel lesen. Bereits angemeldete Rechner gleichen weiter ab.

# Title of the screen that shows a Recovery key made with the Account.
settings-m-keys-save-title = Wiederherstellungsschlüssel sichern

# Title of the screen that shows a Recovery key that replaced another.
settings-m-keys-save-new-title = Neuen Wiederherstellungsschlüssel sichern

# Line on the Recovery key screen saying what the key is for.
settings-m-keys-save-line = Ein neuer Rechner braucht diesen Schlüssel, um etwas im Konto zu lesen. Bewahren Sie ihn in einem Passwortmanager auf oder schreiben Sie ihn auf. Er wird nur dieses eine Mal angezeigt.

# Line on the Recovery key screen saying the old key no longer works.
settings-m-keys-old-key-gone = Der alte Wiederherstellungsschlüssel funktioniert nicht mehr.

# Warning on the Recovery key screen about losing the key.
settings-m-keys-loss-warning = Verlieren Sie diesen Schlüssel und jeden im Konto angemeldeten Rechner, sind die Daten endgültig weg. Niemand kann sie wiederherstellen, auch nicht der Betreiber des Servers.

# Checkbox label that has to be ticked before the Recovery key screen closes.
settings-m-keys-kept-label = Ich habe ihn sicher aufbewahrt

# Line above the fingerprints in a shared Task's Collaborator list.
settings-m-keys-compare-line = Vergleichen Sie die Fingerabdrücke außerhalb von Concierge mit der jeweiligen Person. Stimmen sie nicht überein, wurde womöglich ein Schlüssel ausgetauscht: Teilen Sie nichts, bis sie übereinstimmen.

# Warning under a Collaborator whose key changed after they were invited.
settings-m-keys-changed-since-invited = Der Schlüssel dieser Person hat sich seit ihrer Einladung geändert. Prüfen Sie diesen Fingerabdruck mit der Person, bevor Sie mehr teilen.

# Warning under the Task's starter whose key changed after the Collaborator joined.
settings-m-keys-changed-since-joined = Der Schlüssel dieser Person hat sich seit Ihrem Beitritt geändert. Prüfen Sie diesen Fingerabdruck mit der Person, bevor Sie mehr teilen.

# Line under the Recovery key screen's title. { $email } is the Account's email, { $host } the server.
settings-m-keys-for-line = Für `{ $email }` auf `{ $host }`.

# Defaults for new Tasks, error line when a change failed. { $error } is the daemon's reason.
settings-m-defaults-change-failed = Die Standards konnten nicht geändert werden. Bitte erneut versuchen. ({ $error })

# Network settings, error line when a change to the hosts failed. { $error } is the daemon's reason.
settings-m-network-change-failed = Die Hosts konnten nicht geändert werden. Bitte erneut versuchen. ({ $error })

# Skills section, error line when turning a Skill on or off failed. { $error } is the daemon's reason.
settings-m-skills-toggle-failed = Der Skill konnte nicht ein- oder ausgeschaltet werden. Bitte erneut versuchen. ({ $error })

# Skills section, error line when deleting a Skill failed. { $error } is the daemon's reason.
settings-m-skills-delete-failed = Der Skill konnte nicht gelöscht werden. Bitte erneut versuchen. ({ $error })

# Skills section, error line when reading a Skill failed. { $error } is the daemon's reason.
settings-m-skills-read-failed = Der Skill konnte nicht gelesen werden. ({ $error })

# Storage settings, error line when removing a Task from the Sync server failed. { $error } is the reason.
settings-m-storage-remove-failed = Vom Server konnte es nicht entfernt werden. Bitte erneut versuchen. ({ $error })

# Storage settings, error line when moving files to the trash failed. { $error } is the reason.
settings-m-storage-trash-failed = Sie konnten nicht in den Papierkorb gelegt werden. Bitte erneut versuchen. ({ $error })

# Storage settings, error line when moving deleted Tasks' files to the trash failed. { $error } is the reason.
settings-m-storage-bulk-trash-failed = Ihre Dateien konnten nicht in den Papierkorb gelegt werden. ({ $error })

# Open at login row, error line when changing the setting failed. { $error } is the reason.
settings-m-open-at-login-change-failed = Die Einstellung, ob Concierge bei der Anmeldung öffnet, konnte nicht geändert werden. Bitte erneut versuchen. ({ $error })

# Open at login row, error line when reading what starts at login failed. { $error } is the reason.
settings-m-open-at-login-read-failed = Was bei der Anmeldung startet, konnte nicht gelesen werden. ({ $error })

## Settings panes: General, Hotkeys, Network, Storage, Skills, About, Defaults, Ensemblr Bridge, Connectors, and the parts they share.

# General pane, the Open at login row's description.
settings-general-open-at-login-description = Concierge bei der Anmeldung starten.

# General pane, under the Startup heading (macOS).
settings-general-startup-line-macos = Concierge startet bei der Anmeldung in der Menüleiste, ohne offenes Fenster. Automationen laufen bei der Anmeldung in jedem Fall.

# General pane, under the Startup heading (Linux).
settings-general-startup-line-other = Concierge startet bei der Anmeldung im Tray, ohne offenes Fenster. Automationen laufen bei der Anmeldung in jedem Fall.

# General pane, shown while the system hasn't answered yet.
settings-general-checking = Prüfe, was bei der Anmeldung startet…

# General pane, the locked value when a Nix configuration turns Open at login on; keep it short.
settings-general-on = An

# General pane, the locked value when a Nix configuration turns Open at login off; keep it short.
settings-general-off = Aus

# General pane, the label of the Open at login row.
settings-general-open-at-login = Bei Anmeldung öffnen

# General pane, button that reads the login list again after a failure.
settings-general-try-again = Erneut versuchen

# General pane, the section heading.
settings-general-startup = Start

# Settings panes, button that loads a pane again after a failure.
settings-parts-try-again = Erneut versuchen

# Settings panes, the failure line: what failed, then why. $what is the pane's own sentence, $reason the daemon's words.
# Same as English.
settings-parts-failed-with-reason = { $what }: { $reason }

# About pane, under the name. { $version } is the version number.
# Same as English.
settings-about-version = Version { $version }

# About pane, row label for the build.
# Same as English.
settings-about-build = Build

# About pane, row label for how Concierge was installed.
settings-about-installed = Installiert

# About pane, row label for who made Concierge.
settings-about-creator = Entwickler

# About pane, row label for the application id.
settings-about-app-id = App-ID

# About pane, row label for the background service.
settings-about-background-service = Hintergrunddienst

# About pane, row label for the license.
settings-about-license = Lizenz

# About pane, row label for the Rust crates' licenses.
settings-about-rust-crates = Rust-Crates

# About pane, heading of the open source software section.
settings-about-open-source = Open-Source-Software

# About pane, button that copies the version info; keep it short.
settings-about-copy-version = Versionsinfo kopieren

# About pane, shown beside the Copy button for a moment after copying.
settings-about-copied = Kopiert

# About pane, tooltip of the Quit button. { $keys } is the shortcut.
settings-about-quit-tooltip = Concierge beenden ({ $keys })

# About pane, button that quits the app; keep it short.
settings-about-quit = Concierge beenden

# Connectors pane, heading of the section with the default for every Task.
settings-connectors-default-title = Standard für jede Aufgabe

# Connectors pane, shown when reading the Connectors failed, before the reason.
settings-connectors-waiting-failed = Die Connectors konnten nicht gelesen werden

# Connectors pane, shown while the Connectors load.
settings-connectors-waiting-loading = Connectors werden gelesen…

# Connectors pane, button that shows or hides how a Connector starts and its tools' own names.
settings-connectors-technical = Technische Details

# Connectors pane, shown under an open Connector that listed no tools.
settings-connectors-no-tools = Beim letzten Verbinden hat er keine Werkzeuge angeboten.

# Connectors pane, in an opened Connector that isn't connected and has no known tools.
settings-connectors-tools-once-connected = Seine Werkzeuge erscheinen, sobald er verbunden ist.

# Connectors pane, button that shows or hides a Connector's tools. { $count } is how many.
settings-connectors-tools-count = Werkzeuge · { $count }

# Ensemblr Bridge pane, the line under the default section's heading.
settings-ensemblr-default-line = Was jede Aufgabe bekommt, sofern ihr Projekt oder die Aufgabe es nicht ändert. Eine Aufgabe braucht außerdem ein verknüpftes Ensemblr-Projekt: Verknüpfen Sie eines im Ensemblr-Tab eines Projekts oder mit der Bridge-Taste im Eingabefeld.

# Ensemblr Bridge pane, the line under the Messages heading.
settings-ensemblr-messages-line = Ensemblr-Agenten können hier an eine Aufgabe schreiben.

# Ensemblr Bridge pane, heading of the section that says how Ensemblr is.
# Same as English.
settings-ensemblr-status = Status

# Ensemblr Bridge pane, heading of the section with the default for every Task.
settings-ensemblr-default-title = Standard für jede Aufgabe

# Ensemblr Bridge pane, heading of the section that picks the Task that takes Ensemblr's agents' messages.
settings-ensemblr-messages = Nachrichten

# Defaults pane, shown when reading the defaults failed, before the reason.
settings-defaults-waiting-failed = Die Standards konnten nicht gelesen werden

# Defaults pane, shown while the defaults load.
settings-defaults-waiting-loading = Standards werden gelesen…

# Defaults pane, the Harness row's description.
settings-defaults-harness-line = Der Agent, mit dem eine neue Aufgabe startet. Bis zur ersten Nachricht lässt er sich wechseln.

# Defaults pane, under the model section's heading.
settings-defaults-model-line = Womit eine neue Claude-Code-Aufgabe läuft und wie lange sie vor der Antwort nachdenkt. Aufgaben mit anderen Agenten starten mit deren eigenen Standards. Bietet ein Modell die gewählte Denkstufe nicht an, nutzt es die nächstliegende.

# Defaults pane, heading of the Access level section.
settings-defaults-access-title = Zugriffsstufe

# Defaults pane, under the Access level heading.
settings-defaults-access-line = Wie weit eine neue Aufgabe reicht.

# Defaults pane, heading of the Approval mode section.
settings-defaults-approval-title = Freigabemodus

# Defaults pane, under the Approval mode heading. Ask, Auto and Never ask are the mode names.
settings-defaults-approval-line = Ob eine neue Aufgabe vor dem Handeln fragt. Bei „Fragen“ und „Auto“ bittet die Aufgabe um Erlaubnis für Aktionen außerhalb ihrer Zugriffsstufe. Bei „Nie fragen“ werden solche Aktionen abgelehnt.

# Defaults pane, heading of the Grants section.
settings-defaults-grants-title = Freigaben

# Defaults pane, under the Grants heading.
settings-defaults-grants-line = Was eine neue Aufgabe über ihre Zugriffsstufe hinaus erreicht.

# Defaults pane, the Model row's description when the chosen model has none.
settings-defaults-model-fallback = Das Modell, mit dem eine neue Aufgabe startet.

# Defaults pane, label of the Model row.
settings-defaults-model = Modell

# Defaults pane, title of the section on the Subagents a Task's agent starts.
# Same as English.
settings-defaults-agents-title = Subagents

# Defaults pane, under that title.
settings-defaults-agents-line = Agenten, die der Agent einer Aufgabe startet, um sich die Arbeit zu teilen. Eine Änderung gilt für jede Aufgabe auf diesem Computer ab ihrem nächsten Turn.

# Defaults pane, label of the switch that lets a Task's agent start Subagents on other agents than its own, such as Codex from Claude Code.
settings-defaults-cross-harness = Harness-übergreifende Orchestrierung

# Defaults pane, that switch's description.
settings-defaults-cross-harness-line = Der Agent einer Aufgabe kann Subagents auf jedem hier installierten Agenten starten. Ist das aus, startet er sie nur auf seinem eigenen.

# Defaults pane, label of the switch for the Subagents an agent has itself. `{ $harness }` is its name, such as Codex.
settings-defaults-native-subagents = Eigene Subagents von { $harness }

# Defaults pane, that switch's description.
settings-defaults-native-subagents-line = { $harness } kann Subagents auch mit eigenen Werkzeugen starten. Ist das aus, startet es sie nur über Concierge.

# Defaults pane, label of the row for Muse Code's Contributor mode, a setting of Muse Code's own.
settings-defaults-contributor = Contributor-Modus

# Defaults pane, the Contributor mode row's description.
settings-defaults-contributor-line = Mit einem Muse-Abo darf Meta seine Modelle mit Ihren Prompts, Ihrem Code und den Antworten trainieren. Dafür erhalten Sie mehr Nutzung.

# Defaults pane, Contributor mode: the choice that follows Muse Code's own setting.
settings-defaults-contributor-as-in-muse = Wie in Muse Code eingestellt

# Under that choice in the menu. /settings is a command in Muse Code; keep it.
settings-defaults-contributor-as-in-muse-line = Folgt der Einstellung unter /settings in Muse selbst.

# Defaults pane, Contributor mode: the choice that turns it off for every Muse Code Task.
settings-defaults-contributor-off = Aus

# Under that choice in the menu.
settings-defaults-contributor-off-line = Meta trainiert nicht mit dem, was Ihre Aufgaben senden. Gilt ab dem nächsten Start einer Aufgabe.

# Defaults pane, heading of the model and thinking level section.
settings-defaults-model-title = Modell und Denkstufe

# Defaults pane, label of the Harness row.
# Same as English.
settings-defaults-harness = Harness

# Defaults pane, label of the Thinking level row.
settings-defaults-thinking = Denkstufe

# Defaults pane, label of the switch that makes a Task's last level or mode the default.
settings-defaults-follow = Meiner letzten Wahl folgen

# Hotkeys pane, the recorder's button text while it waits for the new keys; keep it short, it sits in a button.
settings-hotkeys-recording = Neues Kürzel drücken · Esc bricht ab

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Linux keyboards.
settings-hotkeys-needs-modifier-linux = Halten Sie Strg, Alt oder Super mit der Taste gedrückt oder nutzen Sie eine F-Taste.

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Mac keyboards.
settings-hotkeys-needs-modifier-mac = Halten Sie Control, Option oder Command mit der Taste gedrückt oder nutzen Sie eine F-Taste.

# Hotkeys pane, what an unbound global shortcut shows; keep it short.
settings-hotkeys-not-set = Nicht festgelegt

# Hotkeys pane, under a global shortcut whose keys change only in the desktop's settings.
settings-hotkeys-change-in-desktop = Ändern Sie es in den Tastatureinstellungen Ihres Desktops.

# Hotkeys pane, macOS: under a global shortcut that couldn't be registered.
settings-hotkeys-keys-taken = Eine andere App nutzt diese Tasten bereits. Das Schnellfenster öffnet sich weiterhin über das Menüleistensymbol.

# Hotkeys pane, macOS: under a shortcut other than the Quick panel's that couldn't be registered.
settings-hotkeys-keys-taken-other = Eine andere App nutzt diese Tasten bereits.

# Hotkeys pane, heading of the global shortcuts section.
settings-hotkeys-global-title = Globale Tastenkürzel

# Hotkeys pane, under the global shortcuts heading.
settings-hotkeys-global-line = Ihr Desktop verwaltet diese Tasten. Sie funktionieren in jeder App, solange Concierge läuft.

# Hotkeys pane, macOS: under the global shortcuts heading.
settings-hotkeys-global-line-mac = Concierge legt diese Tasten fest. Sie funktionieren in jeder App, solange Concierge läuft.

# Hotkeys pane, heading of the section that picks the key that sends a message.
settings-hotkeys-send-title = Nachrichten senden mit

# Hotkeys pane, under the Send messages with heading.
settings-hotkeys-send-line = Im Hauptfenster und im Schnellfenster.

# Hotkeys pane, button that resets every in-app shortcut.
settings-hotkeys-reset-all = Alle zurücksetzen

# Hotkeys pane, heading of the in-app shortcuts section.
settings-hotkeys-in-app-title = Kürzel in der App

# Hotkeys pane, under the in-app shortcuts heading.
settings-hotkeys-in-app-line = Klicken Sie auf ein Kürzel oder wählen Sie es mit der Eingabetaste aus. Drücken Sie dann die neue Tastenkombination.

# Hotkeys pane, tooltip of a shortcut's keys button. { $command } is the command's name.
settings-hotkeys-change-for = Kürzel für { $command } ändern

# Hotkeys pane, tooltip of the button that resets one shortcut. { $keys } are its default keys.
settings-hotkeys-back-to = Zurück zu { $keys }

# Hotkeys pane, shown while the global shortcuts are being set up.
settings-hotkeys-setting-up = Wird eingerichtet…

# Hotkeys pane, button that opens the desktop's shortcut settings; keep it short.
settings-hotkeys-change = Ändern…

# Hotkeys pane, warning when the desktop's shortcut settings couldn't be opened. { $failure } is the reason.
settings-hotkeys-settings-failed = Die Kürzel-Einstellungen Ihres Desktops konnten nicht geöffnet werden. ({ $failure })

# Hotkeys pane, the value of a global shortcut that is turned off; keep it short.
settings-hotkeys-off = Aus

# Hotkeys pane, under a turned-off global shortcut. { $switch } is an environment variable name.
settings-hotkeys-turned-off = Ausgeschaltet durch { $switch }.

# Hotkeys pane, above the command to bind by hand.
settings-hotkeys-bind-by-hand = Legen Sie diesen Befehl in den Einstellungen Ihres Desktops auf eine Taste:

# Network pane, button that adds a refused host to the allowed hosts; keep it short.
settings-network-add = Hinzufügen

# Network pane, button that hides the refused hosts; keep it short.
settings-network-dismiss = Schließen

# Network pane, heading of the section that lists hosts a Task's proxy refused.
settings-network-refused-title = Blockierte Zugriffsversuche

# Network pane, shown in an empty host list the user can add to.
settings-network-none-yet = Noch keine.

# Network pane, shown in an empty host list the user can't change.
settings-network-none = Keine.

# Network pane, heading of the section with the hosts the user allows.
settings-network-your-hosts-title = Ihre Hosts

# Network pane, heading of the section with the hosts each Connector may reach.
# Same as English.
settings-network-connectors-title = Connectors

# Network pane, row label for the hosts every level may reach.
settings-network-every-level = Jede Stufe

# Network pane, row label for the hosts Folder access adds.
settings-network-folder-access-adds = Ordnerzugriff ergänzt

# Network pane, heading of the section with the hosts that are always allowed.
settings-network-built-in-title = Eingebaut

# Network pane, row label for the path of the settings file.
settings-network-file = Datei

# Network pane, row label for the path a settings file link points to.
settings-network-links-to = Verweist auf

# Network pane, button that opens the settings file; keep it short.
settings-network-open-settings-file = Einstellungsdatei öffnen

# Network pane, note under the lists. { $path } is where the list is kept; the backticks show it in the code font.
settings-network-kept-in = Concierge führt diese Liste in `{ $path }`.

# Network pane, button that reads the network settings again; keep it short.
settings-network-try-again = Erneut versuchen

# Network pane, shown when the settings couldn't be read. { $failure } is the reason.
settings-network-load-failed = Die Netzwerkeinstellungen konnten nicht gelesen werden. Bitte erneut versuchen. ({ $failure })

# Network pane, shown while the network settings load.
settings-network-loading = Netzwerkeinstellungen werden gelesen…

# Network pane, tooltip of the button that takes a host out of a list.
settings-network-remove = Entfernen

# Network pane, label before the paths a Connector may read; keep it short, it has a fixed width.
settings-network-reads = Liest

# Network pane, label before the paths a Connector may write; keep it short, it has a fixed width.
settings-network-writes = Schreibt

# Network pane, Pictures section, the switch row's description.
settings-network-pictures-load-line = Zeigt die Bilder, auf die eine Antwort verweist. Concierge lädt jedes einmal, über eine sichere Verbindung und ohne Cookies, und behält es bei seiner Aufgabe. Solange das aus ist, wartet jedes Bild darauf, dass Sie „Bild laden“ wählen.

# Network pane, Pictures section, under its heading.
settings-network-pictures-line = Bilder in Antworten stammen aus Ihren Ordnern, den Dateien einer Aufgabe und dem Web.

# Network pane, Pictures section, label of the switch row.
settings-network-pictures-load = Bilder aus dem Web laden

# Network pane, heading of the Pictures section.
settings-network-pictures-title = Bilder

# Skills pane, shown when listing the Skills failed, before the reason.
settings-skills-waiting-failed = Die Skills konnten nicht aufgelistet werden

# Skills pane, shown while the Skills load.
settings-skills-waiting-loading = Skills werden gelesen…

# Skills pane, button that starts a new Skill; keep it short.
settings-skills-new = Neuer Skill

# Skills pane, heading of the section with the Skills every agent gets.
settings-skills-concierge-title = Concierge-Skills

# Skills pane, heading of the section with the skills each installed agent keeps itself.
settings-skills-harnesses-title = Eigene Skills jedes Agenten

# Skills pane, button that hides a refusal message; keep it short.
settings-skills-dismiss = Schließen

# Skills pane, under a Skill's description when the Machine has several Accounts. { $account } is the Account's name.
# Same as English.
settings-skills-in-account = In { $account }

# Skills pane, tooltip of the button that moves a Skill to another Account.
settings-skills-move = Zu Konto verschieben…

# Skills pane, tooltip of the button that edits a Skill.
settings-skills-edit = Bearbeiten

# Skills pane, tooltip of the button that deletes a Skill. The dots mean a question follows.
settings-skills-delete = Löschen…

# Skills pane, the editor's line under its title. name: and description: are the SKILL.md front matter keys, which stay as they are.
settings-skills-editor-line = Die ganze SKILL.md. Das name: im Front Matter benennt den Skill, und description: sagt, wann ein Agent ihn nutzen soll.

# Skills pane, the editor's label before the Account picker.
settings-skills-account = Konto

# Skills pane, editor button that saves the Skill; keep it short.
settings-skills-save = Speichern

# Skills pane, editor button that closes the editor without saving; keep it short.
settings-skills-cancel = Abbrechen

# Skills pane, the confirm button of the dialog that deletes a Skill; keep it short.
settings-skills-delete-confirm = Löschen

# Storage pane, shown when measuring failed, before the reason.
settings-storage-waiting-failed = Der von Concierge belegte Speicher konnte nicht gemessen werden

# Storage pane, shown while the daemon measures.
settings-storage-waiting-loading = Der von Concierge belegte Speicher wird gemessen…

# Storage pane, label of the measure-again button while it measures; keep it short.
settings-storage-measuring = Größe wird ermittelt…

# Storage pane, label of the button that measures again; keep it short.
settings-storage-refresh = Aktualisieren

# Storage pane, button that hides the notices after a move to the trash; keep it short.
settings-storage-dismiss = Schließen

# Storage pane, warning heading over the files the daemon kept. { $what } is a count with its noun, such as "2 files".
settings-storage-stayed = { $what } blieb, wo es war:

# Storage pane, the cleanup row's description when no deleted Task has files left.
settings-storage-nothing-to-clean = Nichts zu bereinigen.

# Storage pane, button that opens the question about cleaning up deleted Tasks; keep it short.
settings-storage-clean-up = Bereinigen…

# Storage pane, label of the cleanup row.
settings-storage-deleted-files = Dateien gelöschter Aufgaben

# Storage pane, heading of the cleanup section.
settings-storage-cleanup-title = Gelöschte Aufgaben bereinigen

# Storage pane, button that opens the question about removing every orphan; keep it short.
settings-storage-remove-all = Alle entfernen…

# Storage pane, title of the question about removing every orphan.
settings-storage-remove-orphans-title = Alle verwaisten Dateien entfernen?

# Storage pane, heading of the orphans section.
settings-storage-orphans-title = Verwaist

# Storage pane, heading of the speech model section.
settings-storage-speech-title = Sprachmodelle

# Storage pane, title of the question about cleaning up deleted Tasks.
settings-storage-cleanup-question = Gelöschte Aufgaben bereinigen?

# Storage pane, tooltip of the button that opens a file or folder.
settings-storage-open = Öffnen

# Storage pane, tooltip of the button that shows a file or folder in the file manager.
settings-storage-show = Im Dateimanager zeigen

# Storage pane, tooltip of the button that moves a file or folder to the trash.
settings-storage-move-to-trash = In den Papierkorb

# Storage pane, title of the question before moving one file or folder to the trash. { $name } is its name.
settings-storage-move-question = „{ $name }“ in den Papierkorb legen?

# Storage pane, button that opens the question about deleting the picked Tasks; keep it short.
settings-storage-delete = Löschen…

# Storage pane, heading of the totals section.
settings-storage-on-disk = Auf Datenträger

# Storage pane, small text after the total size, as in "1.2 GB in total".
settings-storage-in-total = insgesamt

# Storage pane, the confirm button of the question about moving files to the trash; keep it short.
settings-storage-confirm-trash = In den Papierkorb

# Storage pane, the confirm button of the question about deleting the picked Tasks; keep it short.
settings-storage-confirm-delete = Löschen

# Storage pane, beside a Task in the delete question when the Task is already deleted.
settings-storage-deleted-already = Bereits gelöscht

# Storage pane, under the list in the trash questions. { $summary } is a count and a size, such as "3 items, 2.1 MB".
settings-storage-total = Gesamt: { $summary }

# Storage pane, shown in the Tasks list when the filters match no Task.
settings-storage-no-match = Keine Aufgabe passt.

# Storage pane, shown in the Tasks list when the Tasks that remain keep no files.
settings-storage-no-files = Keine Aufgabe belegt etwas auf dem Datenträger.

# Storage pane, shown in the Tasks list when there are no Tasks.
settings-storage-no-tasks = Noch keine Aufgaben.

# Storage pane, heading of the Tasks section.
settings-storage-tasks-title = Aufgaben

# Storage pane, label before the sort buttons.
settings-storage-sort-by = Sortieren nach

# Storage pane, button on a deleted Task that removes it from the Sync server.
settings-storage-remove-from-server = Vom Server entfernen

# Storage pane, the confirm button of the question about removing a Task from the Sync server; keep it short.
settings-storage-remove = Entfernen

# Storage pane, small mark beside a deleted Task's title; keep it short.
settings-storage-deleted = Gelöscht

# Storage pane, shown under an open Task that keeps no files.
settings-storage-nothing-on-disk = Nichts auf dem Datenträger.

# Settings, the line under the Ensemblr Bridge page's title.
settings-view-ensemblr-intro = Lässt Aufgaben hier Agenten in Ensemblr starten und steuern, und diese Agenten zurückschreiben.

# Settings, tooltip of the Back button in the narrow header. (Esc) is the key that does the same.
settings-view-back-tip = Zurück (Esc)

# Settings, the word before the section's name in the narrow header; keep it short.
settings-view-title = Einstellungen

# Settings, the Back button at the top of the section list; keep it short.
settings-view-back = Zurück

## Settings, General pane: the Language section (ADR 0212).

# General pane, heading of the Language section.
settings-language-title = Sprache

# General pane, the label of the row that picks the language.
settings-language-row = Sprache

# General pane, the line under the Language row's label.
settings-language-description = Die Sprache, in der Concierge seine Texte anzeigt.

# General pane, first choice of the language picker: follow the computer's language. Other choices are language names in their own language and are not translated.
settings-language-system = Systemsprache

# General pane, heading of the dictation section.
settings-dictation-title = Diktat

# General pane, label of the row that picks the speech model dictation uses.
settings-dictation-model = Sprachmodell
