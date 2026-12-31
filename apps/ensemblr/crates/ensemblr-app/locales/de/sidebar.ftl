## The sidebar's words: the nav, the rows' accessible names, the footer's health phrases, and the dialogs its rows open (phase 7, Builder B).

# The raised button at the top, and its menu's other two ways to add a Project (Open project… is [`OPEN_PROJECT`]).
sidebar-new-project = Neues Projekt
# Open repository: clones from GitHub, GitLab or any git address.
sidebar-open-hosted-project = Repository öffnen…
# Quick start.
sidebar-quick-start = Schnellstart…
# The search button's tooltip.
sidebar-search = Projekte und Workspaces suchen
# The filter field's placeholder.
sidebar-filter-placeholder = Projekte und Workspaces filtern
# The nav's rows.
# Same as English.
sidebar-board = Board
# History.
sidebar-history = Verlauf
# The Issues view, while a tracker account is connected.
# Same as English.
sidebar-issues = Issues
# Needs you.
sidebar-needs-you = Wartet auf Sie
# The pinned group's header.
sidebar-pinned = Angeheftet
# The Projects' header, below the pinned group.
sidebar-projects = Projekte
# A Project header's + button's tooltip, naming the Project it adds to.
sidebar-new-in = Neuer Workspace in { $project }
# A row's menu button.
sidebar-row-menu = Mehr
# The empty sidebar.
sidebar-no-projects = Noch keine Projekte.
# Its action.
sidebar-open-project = Projekt öffnen
# New project's menu item that opens a folder.
sidebar-open-project-item = Projekt öffnen…
# The folder picker's button.
sidebar-open-project-prompt = Öffnen
# A filter that matches nothing.
sidebar-no-matches = Keine passenden Projekte oder Workspaces.
# The footer's help button.
sidebar-shortcuts = Tastenkürzel
# The rename dialog.
sidebar-rename-title = Workspace umbenennen
# Its button.
sidebar-rename = Umbenennen
# Its note: what follows the name.
sidebar-rename-note = Ein von diesem Workspace angelegter Branch folgt dem neuen Namen.
# The archive dialog's title.
sidebar-archive-title = { $name } archivieren?
# Its body.
sidebar-archive-body = Der Worktree wird entfernt; der Verlauf behält die Arbeit zum Wiederherstellen. Von Git ignorierte Dateien werden gelöscht, außer .context und den Dateien, die „Dateien zum Kopieren“ erfasst.
# Its button.
sidebar-archive = Archivieren
# The delete dialog's title.
sidebar-delete-title = { $name } löschen?
# Its body.
sidebar-delete-body = Archivierte Arbeit, Worktree und der angelegte Branch werden endgültig entfernt.
# Its button.
sidebar-delete = Löschen
# A Harness's name. Case: claude-code.
# Same as English.
sidebar-harness-claude-code = Claude Code
# A Harness's name. Case: codex.
# Same as English.
sidebar-harness-codex = Codex
# A Harness's name. Case: pi.
# Same as English.
sidebar-harness-pi = Pi
# Muse Code's name.
# Same as English.
sidebar-harness-muse = Muse Code
# A Harness's name. Case: fake.
sidebar-harness-fake = Der Testagent
# What a mark says to a screen reader and in its tooltip. Case: idle.
sidebar-mark-name-idle = Inaktiv
# What a mark says to a screen reader and in its tooltip. Case: working.
sidebar-mark-name-working = Arbeitet
# What a mark says to a screen reader and in its tooltip. Case: needs-approval.
sidebar-mark-name-needs-approval = Wartet auf Sie: Freigabe
# What a mark says to a screen reader and in its tooltip. Case: needs-answer.
sidebar-mark-name-needs-answer = Wartet auf Sie: eine Frage
# What a mark says to a screen reader and in its tooltip. Case: needs-password.
sidebar-mark-name-needs-password = Wartet auf Sie: ein Passwort
# What a mark says to a screen reader and in its tooltip. Case: needs-review.
sidebar-mark-name-needs-review = Wartet auf Sie: ein Plan zum Prüfen
# What a mark says to a screen reader and in its tooltip. Case: needs-notification.
sidebar-mark-name-needs-notification = Wartet auf Sie: ein Agent hat eine Nachricht hinterlassen
# What a mark says to a screen reader and in its tooltip. Case: finished.
sidebar-mark-name-finished = Fertig, ungelesen
# A Workspace mark's tooltip for a failed Session: its `session`'s name ahead of what `said` says.
# Same as English.
sidebar-session-failed = { $session }: { $said }
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-number = { $forge ->
    [gitlab] Merge-Request !{ $number }
   *[other] Pull Request #{ $number }
}
# What a Workspace's pull request is called before its number is known.
sidebar-git-name-pull-request = { $forge ->
    [gitlab] Merge-Request
   *[other] Pull Request
}
# Where a Workspace's branch and pull request stand, in words. Case: branch.
sidebar-git-name-branch = { $forge ->
    [gitlab] Noch kein Merge-Request
   *[other] Noch kein Pull Request
}
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-draft = { $pr } · Entwurf
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-open = { $pr } offen
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-checking = { $pr } offen · Checks laufen
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-failing = { $pr } offen · Checks fehlgeschlagen
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-conflicting = { $pr } offen · Konflikt mit der Basis
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-ready = { $pr } offen · bereit zum Mergen
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-merged = { $pr } gemergt
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-closed = { $pr } geschlossen
# Where a Workspace's branch and pull request stand, in words. Case: done.
sidebar-git-name-done = Archiviert
# The footer's phrase and each popover line's. Case: ready.
sidebar-health-ready = Bereit
# The footer's phrase and each popover line's. Case: checking.
sidebar-health-checking = Agenten werden geprüft
# The footer's phrase and each popover line's. Case: connecting.
sidebar-health-connecting = Verbindet
# The footer's phrase and each popover line's. Case: unreachable.
sidebar-health-unreachable = Daemon läuft nicht
# The footer's phrase and each popover line's. Case: incompatible.
sidebar-health-incompatible = Daemon braucht einen Neustart
# The footer's phrase and each popover line's. Case: no-agent.
sidebar-health-no-agent = Kein Agent installiert
# The footer's phrase and each popover line's.
sidebar-health-setup = { $setup } muss behoben werden
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-installed = { $harness } nicht installiert
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-executable = { $harness } nicht ausführbar
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-version-unreadable = { $harness } nannte keine Version
# The footer's phrase: the Harness is older than Ensemblr can run. harness: its name.
sidebar-health-harness-too-old = { $harness } ist zu alt
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-signed-in = { $harness } nicht angemeldet
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-no-models = { $harness } bietet kein Modell
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-timed-out = { $harness } antwortete nicht
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-models-unreadable = Modelle von { $harness } unlesbar
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-installed = Nicht installiert
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-executable = Nicht ausführbar
# A popover line's state for a Harness with a problem.
sidebar-line-state-version-unreadable = Keine Version
# A Harness's state beside its name: older than Ensemblr can run.
sidebar-line-state-too-old = Zu alt
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-signed-in = Nicht angemeldet
# A popover line's state for a Harness with a problem.
sidebar-line-state-no-models = Bietet kein Modell
# A popover line's state for a Harness with a problem.
sidebar-line-state-timed-out = Antwortete nicht
# A popover line's state for a Harness with a problem.
sidebar-line-state-models-unreadable = Modelle unlesbar
# What a popover line is about. Case: daemon.
# Same as English.
sidebar-line-daemon = Daemon
# A popover line's state, after its subject. Case: ready.
sidebar-line-state-ready = Bereit
# A popover line's state, after its subject. Case: checking.
sidebar-line-state-checking = Prüft
# A popover line's state, after its subject. Case: connecting.
sidebar-line-state-connecting = Verbindet
# A popover line's state, after its subject. Case: unreachable.
sidebar-line-state-unreachable = Läuft nicht
# A popover line's state, after its subject. Case: incompatible.
sidebar-line-state-incompatible = Andere Version
# A popover line's state, after its subject. Case: no-agent.
sidebar-line-state-no-agent = Keiner installiert
# A popover line's state, after its subject. Case: setup.
sidebar-line-state-setup = Behebung nötig
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script-port = { $script } läuft auf :{ $port }
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script = { $script } läuft
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-shell = { $command } läuft in { $shell }
