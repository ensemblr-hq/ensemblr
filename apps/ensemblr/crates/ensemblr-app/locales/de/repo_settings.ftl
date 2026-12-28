## The Repository Settings panes: Git, Scripts, Actions, Security and the layers behind each value.

# Shown when no Project is picked in the Repository Settings list.
repo-settings-no-project = Wählen Sie links in der Liste ein Projekt, um seine Einstellungen zu sehen.
# Shown while the Project's settings load.
repo-settings-loading = Einstellungen des Projekts werden gelesen…
# Over a pane, when the values come from a Workspace's branch. $branch is the branch name. Keep the `backticks` and the file name.
repo-settings-reading-branch = Die Werte stammen aus `.ensemblr/settings.toml` auf `{ $branch }`, Ihren eigenen Einstellungen für dieses Projekt und config.json.
# Over a pane, when the values come from the Project's checkout. Keep the `backticks` and the file name.
repo-settings-reading-checkout = Die Werte stammen aus `.ensemblr/settings.toml` im Checkout des Projekts, Ihren eigenen Einstellungen für dieses Projekt und config.json.
# Shown when the Project has no committed settings file. Keep the `backticks` and the file name.
repo-settings-no-file = Das Projekt committet keine `.ensemblr/settings.toml`, daher stammen die Werte aus Ihren eigenen Einstellungen für dieses Projekt und config.json.
# Shown when settings.toml doesn't parse. $line and $column say where. Keep the `backticks` and the file name.
repo-settings-unparseable = `.ensemblr/settings.toml` lässt sich nicht parsen (Zeile { $line }, Spalte { $column }), daher werden ihre Werte ignoriert und nichts wird hineingeschrieben, bis es behoben ist.

# A layer's name, as a row says where its value comes from. Keep file names as they are.
# Same as English.
repo-settings-source-worktreeinclude = .worktreeinclude
# Same as English.
repo-settings-source-committed = settings.toml
repo-settings-source-personal = Ihr eigener Wert
repo-settings-source-user-rule = eine config.json-Regel
# Same as English.
repo-settings-source-user-default = config.json
repo-settings-source-built-in = der Standard

# Where a layered row's effective value comes from, in "In effect: value · from".
repo-settings-in-effect-default = Standard
repo-settings-in-effect-override = Ihre Überschreibung
# What a layered row leads with. $value is the value in effect, $from where it comes from.
repo-settings-in-effect = Wirksam: { $value } · { $from }

# The small label over the user's own field on a layered row.
repo-settings-your-override = Ihre Überschreibung
# Over a Setup or Archive field: it edits the file the repository shares.
repo-settings-script-shared = Geteilt in settings.toml
# The disclosure that hides the list of layers of a key.
repo-settings-layers-hide = Herkunft ausblenden
# The disclosure that lists every layer of a key. $count is the number of layers.
repo-settings-layers-show = { $count ->
    [one] An { $count } Stelle gesetzt
   *[other] An { $count } Stellen gesetzt
}
# A layer's own name in the list of layers.
repo-settings-layer-yours = Ihre
# One layer in that list. $source is the layer's name, $value its value.
# Same as English.
repo-settings-layer-line = { $source }: { $value }
# The layer whose value is in effect, in that list.
repo-settings-layer-line-winning = { $source }: { $value }, wirksam

# A setting's value shown as a word.
repo-settings-value-on = An
repo-settings-value-off = Aus
# An empty list of values.
repo-settings-value-nothing = nichts
# How many variables a setting holds. $count is the number.
repo-settings-variables = { $count ->
    [one] { $count } Variable
   *[other] { $count } Variablen
}

# Section titles of the Git pane.
# Same as English.
repo-settings-branches = Branches
repo-settings-archive-and-merge = Archivieren und Mergen
repo-settings-upstream = Push und Issues
repo-settings-new-workspaces = Neue Workspaces

# Git pane rows: each setting's label, then the line under it.
repo-settings-git-branch-from = Abzweigen von
repo-settings-git-branch-from-hint = Neue Workspaces zweigen von diesem Branch ab.
repo-settings-git-branch-prefix = Branch-Präfix
repo-settings-git-branch-prefix-hint = Beginnt den Namen jedes Branches, den ein Workspace anlegt.
# Same as English.
repo-settings-git-remote = Remote
repo-settings-git-remote-hint = Das Remote, von dem Workspaces abrufen und zu dem sie pushen.
repo-settings-git-delete-branch = Branch beim Archivieren löschen
repo-settings-git-delete-branch-hint = Beim Archivieren eines Workspace wird der lokale Branch gelöscht, den er angelegt hat. Der Remote-Branch bleibt.
repo-settings-git-archive-after-merge = Nach dem Merge archivieren
repo-settings-git-archive-after-merge-hint = Ein Workspace, dessen Pull- oder Merge-Request gemergt wird, wird archiviert.
# The Git pane's forge row: its label, then the line under it. Say that the host decides when it is left on automatic.
# Same as English.
repo-settings-git-forge = Forge
repo-settings-git-forge-hint = Auf welcher Forge dieses Repository liegt, wenn der Host es nicht verrät. Selbst gehostetes GitLab braucht hier GitLab oder eine glab-Anmeldung.
# The forge row's choices: the name, then the line under it. Keep each short.
repo-settings-git-forge-auto = Automatisch
repo-settings-git-forge-auto-line = Anhand des Hosts bestimmt
# Same as English.
repo-settings-git-forge-github = GitHub
repo-settings-git-forge-github-line = Pull Requests über gh
# Same as English.
repo-settings-git-forge-gitlab = GitLab
repo-settings-git-forge-gitlab-line = Merge-Requests über glab
repo-settings-git-forge-none = Keine
repo-settings-git-forge-none-line = Keine Pull- oder Merge-Requests
# The forge section's title in the Git pane.
# Same as English.
repo-settings-forge = Forge
repo-settings-git-update-base = Basis nach dem Merge aktualisieren
repo-settings-git-update-base-hint = Ein Merge spult den lokalen Basis-Branch vor. Einer mit eigenen Commits bleibt unberührt.
repo-settings-git-set-upstream = Upstream beim Push setzen
repo-settings-git-set-upstream-hint = Ein einfaches git push aus einem neuen Workspace setzt den Upstream seines Branches.
repo-settings-git-upstream-issues = Upstream-Issues
repo-settings-git-upstream-issues-hint = In einem Fork stammen Issues aus dem Repository, von dem er geforkt wurde.
repo-settings-git-files-to-copy = Dateien zum Kopieren
repo-settings-git-files-to-copy-hint = Ignorierte Dateien, die ein neuer Workspace aus dem Checkout bekommt. Muster mit Kommas trennen.

# What a text field shows while it is empty and has nothing to fall back to.
repo-settings-not-set = Nicht gesetzt
# Branch from's first choice. $branch is the branch the layers below set.
repo-settings-branch-from-default = Standard ({ $branch })
repo-settings-branch-from-default-hint = Übernimmt den Branch aus settings.toml oder config.json.
repo-settings-branch-from-project-default = Standard-Branch des Projekts
repo-settings-branch-from-project-default-hint = Der Branch, den das Remote als Standard nennt.
# The first choice of a switch a layer below may decide.
repo-settings-follow-on = Standard (an)
repo-settings-follow-off = Standard (aus)
repo-settings-follow = Standard
repo-settings-follow-hint = Übernimmt den Wert aus settings.toml, config.json oder dem Standard.
# A switch's own choices.
repo-settings-switch-on = An
repo-settings-switch-off = Aus
repo-settings-switch-hint = Für dieses Projekt, was auch immer config.json sagt.
repo-settings-committed-switch-hint = In die settings.toml des Workspace geschrieben.

# The Scripts pane: the row that names the Workspace written to, then its line.
repo-settings-writes-to = Schreibt nach
repo-settings-writes-to-hint = Der Workspace, dessen settings.toml Ihre Änderungen aufnimmt. Sie erreichen das Projekt, wenn sein Branch gemergt wird.

# A Workspace picker with none chosen.
repo-settings-choose-workspace = Workspace wählen
# The default run script picker with none set.
repo-settings-no-default-script = Keines
# A Workspace in that picker. $branch is its branch name; a long one is cut to 30 characters, so keep this short.
repo-settings-on-branch = Auf Branch { $branch }
# Title shown when there is no live Workspace to write scripts onto.
repo-settings-no-workspace-title = Kein Workspace zum Schreiben
# Why there is no Workspace to write to. Keep the `backticks` and the file name.
repo-settings-no-workspace = Skripte werden in der `.ensemblr/settings.toml` eines Workspace gespeichert und erreichen das Projekt, wenn dieser Branch gemergt wird. Ensemblr schreibt nie in den eigenen Checkout des Projekts.
# Button: make a Workspace and stay here to write to it.
repo-settings-new-workspace = Workspace für Skripte erstellen
# The same button while the Workspace is being made.
repo-settings-creating-workspace = Erstellt…
# Section title for the lifecycle scripts.
repo-settings-lifecycle = Lebenszyklus
# The setup script's row: label, then the line under it.
# Same as English.
repo-settings-setup = Setup
repo-settings-setup-hint = Läuft beim Öffnen eines Workspace, außer es hat sich nichts geändert, wovon es abhängt.
# The archive script's row: label, then the line under it.
repo-settings-archive = Archiv
repo-settings-archive-hint = Läuft, bevor ein Workspace archiviert wird.
# A command field's empty text.
repo-settings-no-command = Kein Befehl
# The run mode row: label, then the line under it.
repo-settings-run-mode = Run-Skripte laufen in
repo-settings-run-mode-hint = Ob ein Run-Skript in mehreren Workspaces gleichzeitig laufen darf.
# A run mode's name, then the line under it.
repo-settings-run-mode-concurrent = Mehreren Workspaces gleichzeitig
repo-settings-run-mode-concurrent-hint = Beim Start läuft das Skript in anderen Workspaces weiter.
repo-settings-run-mode-nonconcurrent = Einem Workspace nach dem anderen
repo-settings-run-mode-nonconcurrent-hint = Beim Start werden die Run-Skripte in den anderen Workspaces des Projekts gestoppt.
# The "run after setup" row: label, then the line under it.
repo-settings-auto-run = Nach dem Setup ausführen
repo-settings-auto-run-hint = Startet das Standard-Run-Skript, sobald das Setup fertig ist.

# Section title of the Run scripts list.
repo-settings-run-scripts = Run-Skripte
# The line under that title. "Run tab" is the Dock's tab of that name.
repo-settings-run-scripts-line = Befehle, die der Run-Tab des Docks startet.
# Shown when the Project has no run script yet.
repo-settings-no-run-scripts = Noch keine Run-Skripte.
# A run script's line when it is the default and has places. $places is a comma-separated list of places.
repo-settings-run-script-default-available = Das Standardskript. Verfügbar auf { $places }.
# A run script's line when it is the default.
repo-settings-run-script-default = Das Standardskript.
# A run script's line. $places is a comma-separated list of places.
repo-settings-run-script-available = Verfügbar auf { $places }.
# The default script's row: label, then the line under it.
repo-settings-default-script = Standardskript
repo-settings-default-script-hint = Dieses Skript startet das Dock zuerst. Es läuft auch bei „Nach dem Setup ausführen“.
# The icon picker's tooltip. $icon is the icon's name, such as "Shield check".
repo-settings-icon-tip = Symbol: { $icon }
# Remove a run script (a button's accessible label). $name is the script's name.
repo-settings-remove = { $name } entfernen
# The question before removing a run script. $name is the script's name.
repo-settings-remove-question = { $name } entfernen?
# The remove button.
repo-settings-remove-button = Entfernen
# Shown when a new script has no name.
repo-settings-needs-name = Geben Sie dem Skript einen Namen.
# Shown when a new script has no command.
repo-settings-needs-command = Geben Sie dem Skript einen Befehl zum Ausführen.
# Shown when a new script's name is already used.
repo-settings-name-taken = Ein Run-Skript hat diesen Namen schon.
# Shown when a request is made while the computer that holds the Project isn't connected.
repo-settings-not-connected = Der Computer mit diesem Projekt ist nicht verbunden, daher wurde nichts gelesen oder gespeichert.
# Shown when the settings file changed since it was read.
repo-settings-scripts-changed = Die Datei hat sich seit dem Lesen geändert, daher wurde nichts gespeichert. Nehmen Sie die Änderung erneut vor.
# The line under the question before removing a run script. Keep the file name.
repo-settings-remove-script-line = Es verschwindet aus der settings.toml dieses Projekts. Fügen Sie es erneut hinzu, um es zurückzuholen.
# The new script's name field label.
# Same as English.
repo-settings-new-name = Name
# The new script's command field label.
repo-settings-new-command = Befehl
# The button that adds the new script.
repo-settings-add = Hinzufügen
# The new script's row: label, then the line under it. "dev" is an example script name.
repo-settings-add-script = Run-Skript hinzufügen
repo-settings-add-script-hint = Ein Name, etwa dev, und der Befehl, den es ausführt.

# Settings file pane: the section about edits made in the checkout.
repo-settings-stranded-section = Änderungen im Checkout
# The checkout's file has edits that are on no branch. Keep the `backticks` and the file name.
repo-settings-stranded = Die `.ensemblr/settings.toml` des Checkouts hat Änderungen, die auf keinem Branch liegen. Veröffentlichen Sie sie in einem Workspace, dann erreichen sie das Projekt, wenn sein Branch gemergt wird.
# Nothing is stranded in the checkout. Keep the `backticks` and the file name.
repo-settings-not-stranded = Die `.ensemblr/settings.toml` des Checkouts entspricht ihrem letzten Commit: Nichts zu veröffentlichen.
# The Workspace picker's row here: label, then the line under it.
repo-settings-publish-to = Veröffentlichen in
repo-settings-publish-to-hint = Der Workspace, dessen settings.toml die Änderungen des Checkouts aufnimmt.
# Button: preview the merge.
repo-settings-preview = Merge-Vorschau

# Button: publish the checkout's edits onto a Workspace. $workspace is its name.
repo-settings-publish = In { $workspace } veröffentlichen
# What the preview's diff is. $workspace is the Workspace's name. Keep the file name.
repo-settings-preview-heading = Diese Zeilen ändern sich in der settings.toml von { $workspace }:
# The merge changes nothing. $workspace is the Workspace's name.
repo-settings-nothing-to-merge = Nichts zu mergen: { $workspace } hat diese Einstellungen schon.
# The merge conflicts. $count is the number of conflicts, $workspace the Workspace's name.
repo-settings-conflicted = { $count ->
    [one] Der Merge hat { $count } Konflikt, daher wurde keine Datei geändert. Bearbeiten Sie die Datei von { $workspace } von Hand.
   *[other] Der Merge hat { $count } Konflikte, daher wurde keine Datei geändert. Bearbeiten Sie die Datei von { $workspace } von Hand.
}
# Published, with where the old file is. $workspace is the Workspace's name, $path where its file from before is kept. Keep the `backticks`.
repo-settings-published = In { $workspace } veröffentlicht. Die frühere Datei liegt unter `{ $path }`.
# The restore row: label, then the line under it.
repo-settings-restore = Kopie des Checkouts wiederherstellen
repo-settings-restore-hint = Setzt die Datei des Checkouts auf ihren letzten Commit zurück, sobald die Änderungen sicher auf einem Branch liegen.
# The restore button.
repo-settings-restore-button = Wiederherstellen
# The question before restoring. Keep the `backticks` and the file name.
repo-settings-restore-question = Die `.ensemblr/settings.toml` des Checkouts auf ihren letzten Commit zurücksetzen? Zuvor wird eine Kopie der geänderten Datei aufbewahrt.
# The restore dialog's confirm button.
repo-settings-restore-confirm = Wiederherstellen
# The restore dialog's cancel button.
repo-settings-cancel = Abbrechen
# Restored, with where the edited copy is. $path is that copy's path. Keep the `backticks`.
repo-settings-restored = Wiederhergestellt. Die geänderte Kopie des Checkouts liegt unter `{ $path }`.

# Actions pane: the line over the prompts. Keep the file name.
repo-settings-actions-line = Ihr eigener Text steuert jede Aktion nur für Sie. Ihr Team bekommt den gemeinsamen Text aus settings.toml.
# Actions pane: the prompts' section title.
repo-settings-prompts = Aktions-Prompts
# A prompt's label, then the line under it.
repo-settings-prompt-code-review = Code-Review
repo-settings-prompt-code-review-hint = Steuert die Review-Schaltfläche.
repo-settings-prompt-create-pr = Pull- oder Merge-Request erstellen
repo-settings-prompt-create-pr-hint = Steuert „Pull- oder Merge-Request erstellen“.
repo-settings-prompt-fix-errors = Fehler beheben
repo-settings-prompt-fix-errors-hint = Steuert „Fehler beheben“.
repo-settings-prompt-resolve-conflicts = Konflikte lösen
repo-settings-prompt-resolve-conflicts-hint = Steuert „Konflikte lösen“.
repo-settings-prompt-branch-rename = Branch-Namen
repo-settings-prompt-branch-rename-hint = Steuert die Namen, die Agenten Branches geben.
repo-settings-prompt-general = Jeder neue Chat
repo-settings-prompt-general-hint = Steht vor der ersten Nachricht jedes neuen Chats in diesem Projekt.
# The committed text's label. Keep the file name.
repo-settings-shared = Geteilt in settings.toml
# The chip of a prompt whose committed text applies. Keep the file name.
repo-settings-from-settings-toml = Aus settings.toml
# Where the shared text comes from instead, when it isn't committed. $source is a layer's name.
repo-settings-shared-from = Aus { $source }
# Shown when a prompt has no shared text.
repo-settings-no-shared = Kein gemeinsamer Text.
# The user's own text's label.
repo-settings-yours-label = Ihr Text
# The user's own text's empty field.
repo-settings-yours-placeholder = Ihr eigener Text für diese Aktion
# Says that the user's own text wins over the shared text.
repo-settings-yours-wins = Ihr Text ersetzt den gemeinsamen Text nur für Sie.

# Security pane: the section title.
repo-settings-permission-mode = Berechtigungsmodus
# The line under it.
repo-settings-permission-line = Wie weit die Agenten dieses Projekts auf diesem Computer ohne Nachfrage handeln. Der eigene Modus eines Workspace hat Vorrang.
# The choice that follows the lower layers. Keep the file name.
repo-settings-follow-config = config.json folgen
# The same choice naming the mode it gives now. $mode is a Permission mode's name.
repo-settings-follow-config-mode = config.json folgen: { $mode }
repo-settings-follow-config-hint = Der Modus, den config.json diesem Projekt gibt.
# A Permission mode's name, then the line under it.
repo-settings-mode-workspace-trusted = Workspace vertraut
repo-settings-mode-workspace-trusted-hint = Arbeit im Workspace läuft frei; ihn zu verlassen fragt zuerst.
repo-settings-mode-approval-required = Freigabe nötig
repo-settings-mode-approval-required-hint = Jedes Schreiben fragt zuerst.
repo-settings-mode-read-only = Nur lesen
repo-settings-mode-read-only-hint = Agenten ändern nichts.

# Environment pane: the variables in effect.
repo-settings-variables-in-effect = Wirksam
# The line under them.
repo-settings-variables-in-effect-line = Was die Agenten, Run-Skripte und Terminals dieses Projekts bekommen, und woher jedes stammt.
# Shown when the Project has no variables.
repo-settings-no-variables = Keine Variablen für dieses Projekt.
# A variable that is the user's own.
repo-settings-variable-yours = Ihre
# A variable's source. $source is a layer's name.
repo-settings-variable-from = Aus { $source }
# A variable's source when a higher layer hides the user's own. $from is the text of the source above.
repo-settings-variable-shadowed = { $from }, über Ihrer
# The user's own variables, as a section title.
repo-settings-yours = Ihre
# The line under them. Keep NAME=value and the file names as they are.
repo-settings-yours-line = Ein NAME=value pro Zeile, für dieses Projekt auf diesem Computer. settings.toml hat Vorrang vor ihnen, Name für Name; sie haben Vorrang vor config.json.
# A line that isn't NAME=value. $line is its number. Keep NAME=value as it is.
repo-settings-bad-variable = Zeile { $line } ist kein NAME=value mit einem Namen aus Buchstaben, Ziffern und _, daher wurde nichts gespeichert.
