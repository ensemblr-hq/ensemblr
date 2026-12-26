## Builder C's words (ADR 0115): the Backlog's and the Workspaces from issues' codes, the Board's issue cards and toolbar, and the new Workspace dialog's Issues tab.

# What `failure` says. Case: no-linked-issue.
integrations-trackers-failure-no-linked-issue = Dieser Workspace wurde nicht aus einem Issue erstellt.
# What `failure` says. Case: issue-not-taken.
integrations-trackers-failure-issue-not-taken = Dieses Issue gehört nicht zu diesem Repository. Wählen Sie ein anderes Repository oder fügen Sie das Team oder Projekt des Issues unter Einstellungen › { settings-rows-repository } › { settings-pane-issues } hinzu.
integrations-trackers-failure-issue-links-unreadable = Die Auswahl für dieses Repository unter Einstellungen › { settings-rows-repository } › { settings-pane-issues } ist nicht lesbar. Es nimmt keine Issues an, und die Auswahl lässt sich auf diesem Rechner nicht ändern.
# A change under Repository → Issues was refused, because it would have copied a list the settings file has a mistake in. $key is where, such as linear.projects.
integrations-trackers-failure-issue-links-file-unread = Nichts wurde geändert: { $key } in .ensemblr/settings.toml ist nicht lesbar. Korrigieren Sie den Eintrag dort und versuchen Sie es erneut.
# The same for a settings file that doesn't parse at all.
integrations-trackers-failure-issue-links-file-unparseable = Nichts wurde geändert: .ensemblr/settings.toml ist nicht lesbar. Korrigieren Sie die Datei und versuchen Sie es erneut.
# What `notice` says.
integrations-trackers-notice-team-key-ambiguous = Das Team-Kürzel { $key } wird in { $organizations } verwendet. Wählen Sie das gemeinte Team unter Einstellungen › { settings-rows-repository } › { settings-pane-issues }.
# The toast after a dismissal.
integrations-trackers-dismissed = Issue im Backlog dieses Computers ausgeblendet.
# The source facet's choices. Case: all.
integrations-trackers-source-all = Alle Issues
# The source facet's choices. Case: linear.
# Same as English.
integrations-trackers-source-linear = Linear
# The source facet's choices. Case: github.
# Same as English.
integrations-trackers-source-github = GitHub
# The source facet's choices. Case: gitlab.
# Same as English.
integrations-trackers-source-gitlab = GitLab
# The sort's choices. Case: priority.
integrations-trackers-sort-priority = Priorität
# The sort's choices. Case: updated.
integrations-trackers-sort-updated = Zuletzt aktualisiert
# The Assignee filter with nobody chosen.
integrations-trackers-anyone = Alle
# The Assignee filter's signed-in user.
integrations-trackers-me = Ich
# The Assignee filter's nobody.
integrations-trackers-unassigned = Unzugewiesen
# The Assignee menu's heading over the people.
integrations-trackers-assignee = Zugewiesen an
# The issue view menu's heading over its sources.
integrations-trackers-source = Quelle
# The issue view menu's heading over its sorts.
integrations-trackers-sort-by = Sortierung
# Refresh, the toolbar's.
integrations-trackers-refresh = Issues aktualisieren
# The toolbar's Refresh tooltip with when the issues were last refreshed. $stamp says it.
integrations-trackers-refresh-stamped = Issues aktualisieren · { $stamp }
# The stamp before the sources answered once.
integrations-trackers-never-updated = Noch nicht aktualisiert
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-stale = Zuletzt abgerufen { $ago }
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-fresh = Aktualisiert { $ago }
# One banner: the sources folded, and why they couldn't be read.
integrations-trackers-banner-sources = { $count } Quellen
# One banner: the sources folded, and why they couldn't be read. Case: forge-missing. $forge is github or gitlab; gh and glab are the forges' command-line tools and stay as written.
integrations-trackers-banner-forge-missing = { $forge ->
    [gitlab] { $what } ließ sich nicht lesen: glab ist nicht installiert. Gezeigt werden die zuletzt abgerufenen Issues.
   *[other] { $what } ließ sich nicht lesen: gh ist nicht installiert. Gezeigt werden die zuletzt abgerufenen Issues.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-not-authenticated. $forge is github or gitlab.
integrations-trackers-banner-forge-not-authenticated = { $forge ->
    [gitlab] { $what } ließ sich nicht lesen: glab ist nicht angemeldet. Gezeigt werden die zuletzt abgerufenen Issues.
   *[other] { $what } ließ sich nicht lesen: gh ist nicht angemeldet. Gezeigt werden die zuletzt abgerufenen Issues.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-rate-limited. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-banner-forge-rate-limited = { $forge ->
    [gitlab] { $what } ließ sich nicht lesen: GitLab begrenzt die Anfragen. Versuchen Sie es später erneut. Gezeigt werden die zuletzt abgerufenen Issues.
   *[other] { $what } ließ sich nicht lesen: GitHub begrenzt die Anfragen. Versuchen Sie es später erneut. Gezeigt werden die zuletzt abgerufenen Issues.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-failed. $forge is github or gitlab.
integrations-trackers-banner-forge-failed = { $forge ->
    [gitlab] { $what } ließ sich nicht lesen: glab ist fehlgeschlagen. Das Log nennt den Grund. Gezeigt werden die zuletzt abgerufenen Issues.
   *[other] { $what } ließ sich nicht lesen: gh ist fehlgeschlagen. Das Log nennt den Grund. Gezeigt werden die zuletzt abgerufenen Issues.
}
# One banner: the sources folded, and why they couldn't be read. Case: linear.
integrations-trackers-banner-linear = { $what } ließ sich nicht lesen: Linear antwortete nicht. Gezeigt werden die zuletzt abgerufenen Issues.
# A priority's name, Linear's scale.
integrations-trackers-priority-urgent = Dringend
# A priority's name, Linear's scale.
integrations-trackers-priority-high = Hoch
# A priority's name, Linear's scale.
integrations-trackers-priority-medium = Mittel
# A priority's name, Linear's scale.
integrations-trackers-priority-low = Niedrig
# A priority's name, Linear's scale.
integrations-trackers-priority-no-priority = Keine Priorität
# The empty Backlog when no tracker is connected.
integrations-trackers-no-trackers = Noch keine Issues. Verbinden Sie in den Einstellungen ein Linear- oder Kaneo-Konto oder fügen Sie ein GitHub- oder GitLab-Repository hinzu.
# Where a card's issue comes from: its tracker, then its Linear project, else its team's key, or its GitHub repository's name, short enough to stay whole on a narrow card.
# Same as English.
integrations-trackers-origin = { $tracker } · { $place }
# The card menu's.
integrations-trackers-open-in-linear = In Linear öffnen
# The card menu's. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-open-in-forge = { $forge ->
    [gitlab] In GitLab öffnen
   *[other] In GitHub öffnen
}
# The card menu's.
integrations-trackers-create-workspace = Workspace aus Issue erstellen…
# The card menu's.
integrations-trackers-dismiss = Aus Backlog ausblenden
# How to start work on a Board issue.
integrations-trackers-issue-card-tip = Doppelklicken oder nach „{ board-column-in-progress }“ ziehen, um einen Workspace zu erstellen.
# A card waiting for its Workspace.
integrations-trackers-creating = Workspace wird erstellt…
# The repository choice's title.
integrations-trackers-choose-repository = Für welches Repository?
# The Issues dialog's title.
integrations-trackers-picker-title = Neuer Workspace aus Issue
# Its repository picker's label.
# Same as English.
# Its button.
integrations-trackers-picker-create = Workspace erstellen
# Its cancel button.
integrations-trackers-picker-cancel = Abbrechen
# Its list with nothing in it.
integrations-trackers-picker-empty = Für dieses Repository warten keine Issues auf Bearbeitung.
# Its list when the search matches nothing.
integrations-trackers-picker-no-match = Für dieses Repository warten keine passenden Issues auf Bearbeitung.
# Its list with no Project yet.
integrations-trackers-picker-no-project = Öffnen Sie zuerst ein Projekt.
# Why no Workspace was made on another Machine. $machine is its name.
integrations-trackers-issue-not-signed-in = { $machine } ist nicht im Konto dieses Vorgangs angemeldet, deshalb wurde dort kein Workspace erstellt. Melde dich dort an und versuche es erneut.
# How many issues the picker lists.
integrations-trackers-picker-count = { $count ->
        [one] { $count } Issue
       *[other] { $count } Issues
    }

# The chip of a linked issue from a tracker the app has no name for; keep it short.
# Same as English.
integrations-trackers-linked-issue-label = Issue
# Same as English.
integrations-trackers-source-kaneo = Kaneo
integrations-trackers-open-in-kaneo = In Kaneo öffnen
integrations-trackers-kaneo-column = Spalte
integrations-trackers-kaneo-labels = Etiketten

integrations-trackers-kaneo-due = Fälligkeitsdatum
integrations-trackers-kaneo-no-due = Kein Fälligkeitsdatum
