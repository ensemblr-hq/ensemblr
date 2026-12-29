## The right panel's words: its tabs, All files, Changes and Go to File.

# The source menu's first two items.
review-panel-all-changes = Alle Änderungen

# The uncommitted changes, as the source menu names them.
review-panel-uncommitted = Nicht committete Änderungen

# The source menu's group of commits.
# Same as English.
review-panel-commits = Commits

# The uncommitted changes, on the strip's chip that leaves them.
review-panel-uncommitted-short = Nicht committet

# The source menu's button.
review-panel-choose-source = Änderungen auswählen

# The chip that goes back to All changes.
review-panel-show-all = Alle Änderungen zeigen

# The grouping toggle, while the list is flat.
review-panel-group-by-folder = Nach Ordnern gruppieren

# The grouping toggle, while the list is by folder.
review-panel-show-as-list = Als Liste zeigen

# The Agents tab's toggle, while closed agents are hidden.
review-panel-show-closed-agents = Geschlossene Agenten zeigen

# The Agents tab's toggle, while closed agents show.
review-panel-hide-closed-agents = Geschlossene Agenten ausblenden

# The same toggle beside the count of closed agents: hides them.
review-panel-hide = Ausblenden

# The same toggle beside the count of closed agents: shows them.
review-panel-show = Zeigen

# How many of the Workspace's agents are closed.
review-panel-closed-agents = { $count ->
    [0] Keine geschlossenen Agenten
    [one] { $count } geschlossener Agent
   *[other] { $count } geschlossene Agenten
}

# What the banner offers.
review-panel-operation-next = Lösen Sie die Konflikte, um fortzufahren, oder bitten Sie den Agenten darum.

# The list is on its way.
review-panel-loading = Änderungen werden gelesen…

# A large folder: it doesn't open by itself.
review-panel-large = Großer Ordner. Zum Auflisten öffnen.

# The worktree's first page is on its way.
review-panel-listing = Wird aufgelistet…

# An open folder that holds nothing.
review-panel-empty-folder = Dieser Ordner ist leer.

# An empty worktree.
review-panel-empty-worktree = Dieser Worktree ist leer.

# Go to File's field.
review-panel-search-placeholder = Zur Datei

# All files' tool, which opens Go to File.
review-panel-go-to-file = Zur Datei

# Nothing matched.
review-panel-no-match = Keine passende Datei.

# The index is still being built.
review-panel-indexing = Der Worktree wird noch indiziert. Weitere Treffer können folgen.

# The panel with nothing to show: no Workspace.
review-panel-no-workspace = Wählen Sie einen Workspace, um seine Änderungen zu prüfen.

# A row's Viewed toggle on a file already viewed: what clicking it does.
review-panel-mark-not-viewed = Als ungesehen markieren

# A row's Viewed toggle on a file not yet viewed: what clicking it does.
review-panel-mark-viewed = Als gesehen markieren

# The heading over the conflicted files.
review-panel-group-conflicts = Konflikte

# The heading over the changed files.
review-panel-group-changes = Änderungen

# A file's status as one letter, which carries it without colour: added. Keep it to one character.
# Same as English.
review-panel-letter-added = A

# A file's status as one letter: untracked. Keep it to one character.
# Same as English.
review-panel-letter-untracked = U

# A file's status as one letter: modified. Keep it to one character.
# Same as English.
review-panel-letter-modified = M

# A file's status as one letter: deleted. Keep it to one character.
# Same as English.
review-panel-letter-deleted = D

# A file's status as one letter: renamed. Keep it to one character.
# Same as English.
review-panel-letter-renamed = R

# A file's status as one letter: conflicted. Keep it to one character.
# Same as English.
review-panel-letter-conflicted = !

# A file's status in words, the letter's tooltip and accessible name: added.
review-panel-status-added = Hinzugefügt

# A file's status in words: not tracked by git yet.
review-panel-status-untracked = Nicht verfolgt

# A file's status in words: modified.
review-panel-status-modified = Geändert

# A file's status in words: deleted.
review-panel-status-deleted = Gelöscht

# A file's status in words: renamed.
review-panel-status-renamed = Umbenannt

# A file's status in words: in conflict.
review-panel-status-conflicted = Im Konflikt

# A Changes row's accessible name. $name is the file, $status its status in words.
# Same as English.
review-panel-file-label = { $name }, { $status }

# The banner shown when a merge stopped on conflicts.
review-panel-operation-merge = Ein Merge wurde wegen Konflikten angehalten.

# The banner shown when a rebase stopped on conflicts.
review-panel-operation-rebase = Ein Rebase wurde wegen Konflikten angehalten.

# The banner shown when a cherry-pick stopped on conflicts.
review-panel-operation-cherry-pick = Ein Cherry-Pick wurde wegen Konflikten angehalten.

# The banner shown when a revert stopped on conflicts.
review-panel-operation-revert = Ein Revert wurde wegen Konflikten angehalten.

# Why the Changes list isn't the whole of what was asked: there is no base branch.
review-panel-degraded-no-base = Kein Basis-Branch bekannt, daher sind dies die nicht committeten Änderungen.

# Why the Changes list isn't the whole of what was asked: the repository couldn't be read.
review-panel-degraded-unreadable = Ensemblr konnte das Repository nicht lesen; dies ist die letzte Liste.

# The title of the empty state when the source shown has no changes.
review-panel-no-changes-title = Noch keine Änderungen

# The line under that title.
review-panel-no-changes-line = Änderungen erscheinen hier, sobald sie entstehen.

# The title of the empty state when there are no uncommitted changes.
review-panel-nothing-uncommitted-title = Alles committet

# The line under that title.
review-panel-nothing-uncommitted-line = Alles ist in einem Commit.

# A folder's unlisted rest. $count is how many entries are not shown.
review-panel-more = { $count } weitere

# What Go to File's keys do. $open and $attach are key chords such as ↵ and ⌘↵.
review-panel-search-hint = { $open } öffnet · { $attach } hängt an den Chat an
