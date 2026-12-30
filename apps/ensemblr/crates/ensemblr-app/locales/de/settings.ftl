## Phase 15's command labels, Settings pane names, theme names, and what a
## settings refusal or notice says.

# Menu and palette label: opens the Settings window.
settings-command-open-settings = Einstellungen…
# Menu and palette label: closes the Settings window.
settings-command-close-settings = Einstellungen schließen
# Menu and palette label: opens Repository Settings.
settings-command-open-repo-settings = Repository-Einstellungen…
# Menu and palette label: opens the command palette.
settings-command-show-palette = Befehlspalette…
# Menu and palette label: runs the setup wizard.
settings-command-run-setup-wizard = Einrichtungsassistent…
# Menu and palette label: checks the setup again.
settings-command-recheck-setup = Einrichtung erneut prüfen
# Menu and palette label: copies the diagnostics bundle to the clipboard.
settings-command-copy-diagnostics = Diagnosepaket kopieren
# Menu and palette label: opens the file config.json; keep config.json as it is.
settings-command-open-config-file = config.json öffnen
# Menu and palette label: opens the Workspace in the user's primary editor.
settings-command-open-in-primary = Im Editor öffnen
# Menu and palette label: opens the Open in menu.
settings-command-open-in-menu = Öffnen in…
# Palette label for opening in a specific app.
settings-command-open-in-target = Öffnen in
# Menu and palette label: copies the Workspace's path.
settings-command-copy-path = Pfad kopieren
# Menu and palette label: opens a repository from GitHub, GitLab or any git address as a Project.
settings-command-open-hosted-project = Repository öffnen…
# Menu and palette label: starts a Quick Start Project.
settings-command-quick-start = Schnellstart…

# View's submenu of Settings panes.
settings-submenu-settings = Einstellungen
# View's submenu of themes.
settings-submenu-appearance = Erscheinungsbild

# A Settings pane's name, in the nav and after "Settings:" in the palette.
settings-pane-about = Über
settings-pane-general = Allgemein
settings-pane-models = Modelle
# Same as English.
settings-pane-harnesses = Harnesses
# The panes of environment variables. Not "Environments", so they don't read as the Environments pane of Machines.
settings-pane-variables = Variablen
# Same as English.
settings-pane-git = Git
settings-pane-appearance = Erscheinungsbild
settings-pane-integrations = Integrationen
# The app menu's item that opens the Integrations pane.
settings-pane-integrations-menu = Integrationen…
# The pane of Machines (Environments).
settings-pane-environments = Umgebungen
settings-pane-diagnostics = Diagnose
settings-pane-shortcuts = Tastenkürzel
settings-pane-experimental = Experimentell
# Same as English.
settings-pane-secrets = Secrets

# The Repository pane that says which Linear and Kaneo issues belong to the repository.
# Same as English.
settings-pane-issues = Issues
settings-pane-scripts = Skripte
settings-pane-settings-file = Einstellungsdatei
settings-pane-actions = Aktionen
settings-pane-security = Sicherheit

# A theme's name. "Match System" follows the operating system's light or dark setting.
settings-theme-system = Wie im System
settings-theme-light = Hell
settings-theme-dark = Dunkel

# A refusal, shown in a toast or under the row it is about.
settings-failure-locked = Diese Einstellung wird für Sie verwaltet und lässt sich hier nicht ändern.
settings-failure-invalid = Dieser Wert passt nicht zur Einstellung, daher blieb der alte erhalten.
settings-failure-not-writable = Agenten können diese Einstellung nicht ändern. Sie können es in den Einstellungen.
settings-failure-config-changed = config.json änderte sich während des Speicherns durch Ensemblr ständig, daher wurde nichts gespeichert. Versuchen Sie es erneut.
# $variable is the name of an environment variable.
settings-failure-root-from-environment = { $variable } legt den Stammordner fest, daher lässt er sich hier nicht ändern.
settings-failure-unknown-open-target = Diese App ist nicht mehr da. Aktualisieren Sie die Liste und wählen Sie eine andere.
settings-failure-launch-failed = Die App wurde nicht gestartet.
# $status is the exit status number.
settings-failure-launch-exited = Die App wurde nicht gestartet: Sie endete mit Status { $status }.
settings-failure-preview-stale = Die Einstellungen haben sich nach der Vorschau geändert. Zeigen Sie den Merge erneut in der Vorschau.
# $count is the number of conflicts.
settings-failure-merge-conflicted = { $count ->
    [one] Der Merge hat { $count } Konflikt, daher wurde keine Datei geändert. Lösen Sie ihn von Hand.
   *[other] Der Merge hat { $count } Konflikte, daher wurde keine Datei geändert. Lösen Sie sie von Hand.
}
settings-failure-root-settings-staged = Die settings.toml des Projekts hat gestagte oder konfliktbehaftete Änderungen und wurde daher nicht wiederhergestellt.
# $forge is github, gitlab or other: the forge of the owner the repository was created under.
settings-failure-publish-failed = { $forge ->
    [github] GitHub hat das Repository nicht angelegt, daher wurde nichts erstellt.
    [gitlab] GitLab hat das Repository nicht angelegt, daher wurde nichts erstellt.
   *[other] Der Anbieter hat das Repository nicht angelegt, daher wurde nichts erstellt.
}

# Why a file wasn't written. $path is the file's path.
settings-write-permission-denied = Ensemblr darf { $path } nicht schreiben.
settings-write-no-space = Der Datenträger ist voll, daher wurde { $path } nicht geschrieben.
settings-write-read-only = { $path } liegt auf einem schreibgeschützten Datenträger.
settings-write-other = Ensemblr konnte { $path } nicht schreiben. Das Log nennt den Grund.

# Why a folder can't be the root.
settings-root-relative = Wählen Sie den Ordner über seinen vollständigen Pfad.
settings-root-not-a-directory = Das ist eine Datei, kein Ordner.
settings-root-not-writable = Ensemblr kann in diesen Ordner nicht schreiben.
# $entries is the number of other items in the folder.
settings-root-unmanaged-content = { $entries ->
    [one] Dieser Ordner enthält schon { $entries } anderes Element. Wählen Sie einen leeren Ordner oder einen, den Ensemblr zuvor nutzte.
   *[other] Dieser Ordner enthält schon { $entries } andere Elemente. Wählen Sie einen leeren Ordner oder einen, den Ensemblr zuvor nutzte.
}
settings-root-forbidden = Dieser Ordner gehört zu einer anderen App, etwa zu Concierge. Wählen Sie einen anderen.

# A notice: why a new Project wasn't published to GitHub.
settings-notice-publish-gh-missing = Das Projekt bleibt vorerst auf diesem Computer: gh ist nicht installiert.
settings-notice-publish-gh-signed-out = Das Projekt bleibt vorerst auf diesem Computer: gh ist nicht angemeldet.
# A notice: why a new Project wasn't published to GitLab.
settings-notice-publish-glab-missing = Das Projekt bleibt vorerst auf diesem Rechner: glab ist nicht installiert.
settings-notice-publish-glab-signed-out = Das Projekt bleibt vorerst auf diesem Rechner: glab ist nicht angemeldet.
settings-notice-publish-owner-refused = Das Projekt bleibt vorerst auf diesem Computer: Dieser Eigentümer nimmt keine neuen Repositories an.
# $forge is github, gitlab or other: the forge of the owner the repository was created under.
settings-notice-publish-failed = { $forge ->
    [github] Das Projekt bleibt vorerst auf diesem Computer: GitHub hat das Anlegen abgelehnt.
    [gitlab] Das Projekt bleibt vorerst auf diesem Computer: Die Veröffentlichung auf GitLab wurde nicht abgeschlossen. Das Repository existiert dort möglicherweise schon; prüfe es, bevor du es erneut versuchst.
   *[other] Das Projekt bleibt vorerst auf diesem Computer: Der Anbieter hat das Anlegen abgelehnt.
}
# A notice after the root moved. $count is the number of repositories in the new root's repos folder that aren't Projects yet.
settings-notice-unregistered-clones = { $count ->
    [one] Ein Repository im Ordner repos des neuen Stamms ist noch kein Projekt. Fügen Sie es mit „Projekt öffnen…“ hinzu.
   *[other] { $count } Repositories im Ordner repos des neuen Stamms sind noch keine Projekte. Fügen Sie sie mit „Projekt öffnen…“ hinzu.
}
# Open repository's title.
settings-open-title = Repository öffnen
# The label above its address field.
settings-open-address = Repository-Adresse
# Its address field's placeholder. Say that owner/name, a group path, a host path or any git URL all work.
settings-open-filter = Repositories suchen oder eine Adresse einfügen
# The label above its list, which holds the repositories of every forge the user is signed in to.
settings-open-recent = Ihre Repositories
# What the list says while the forges answer.
settings-open-loading = Ihre Repositories werden geladen…
# What the list says when nothing matches the address.
settings-open-no-results = Kein Repository passt. Fügen Sie eine Adresse ein, um es zu klonen.
# The pill of a project only the host's signed-in users see. Keep it short.
settings-gitlab-internal = Intern
# What the list says when the user isn't signed in to any forge. Calm, never an error: gh and glab are the tools.
settings-open-signed-out = Melden Sie sich bei gh oder glab an, um Ihre Repositories aufzulisten. Eine Adresse zum Klonen können Sie trotzdem einfügen.
# Quick start: the label above the owner select, which lists the owners of every forge the user is signed in to.
settings-quick-start-owner = Eigentümer
# Same as English.
settings-forge-mark = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] Git
} · { $host }
# The owner select while a forge is asked for its owners. $forge is `github` or `gitlab`.
settings-quick-start-loading = { $forge ->
    [gitlab] GitLab wird nach Ihren Gruppen gefragt…
   *[github] GitHub wird nach Ihren Konten gefragt…
}
# The owner select's only choice when no forge is signed in.
settings-quick-start-this-computer = Nur dieser Computer
# Quick start's note under it. Neither forge is signed in; `gh` and `glab` are the commands.
settings-quick-start-local-only = Melden Sie sich mit gh oder glab an, dann kann der Schnellstart das Projekt auch veröffentlichen.
# A GitLab namespace the user owns, among the owners. $path is the namespace.
settings-quick-start-gitlab-you = { $path } (Sie)
settings-command-open-repo-automations = Repository-Automatisierungen…

# A Settings page: what agents remember.
settings-pane-memory = Gedächtnis
