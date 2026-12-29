## The right panel's words: its tabs, All files, Changes and Go to File.

# The source menu's first two items.
review-panel-all-changes = Tutte le modifiche

# The uncommitted changes, as the source menu names them.
review-panel-uncommitted = Modifiche senza commit

# The source menu's group of commits.
review-panel-commits = Commit

# The uncommitted changes, on the strip's chip that leaves them.
review-panel-uncommitted-short = Senza commit

# The source menu's button.
review-panel-choose-source = Scegli le modifiche da mostrare

# The chip that goes back to All changes.
review-panel-show-all = Mostra tutte le modifiche

# The grouping toggle, while the list is flat.
review-panel-group-by-folder = Raggruppa per cartella

# The grouping toggle, while the list is by folder.
review-panel-show-as-list = Mostra come elenco

# The Agents tab's toggle, while closed agents are hidden.
review-panel-show-closed-agents = Mostra gli agenti chiusi

# The Agents tab's toggle, while closed agents show.
review-panel-hide-closed-agents = Nascondi gli agenti chiusi

# The same toggle beside the count of closed agents: hides them.
review-panel-hide = Nascondi

# The same toggle beside the count of closed agents: shows them.
review-panel-show = Mostra

# How many of the Workspace's agents are closed.
review-panel-closed-agents = { $count ->
    [0] Nessun agente chiuso
    [one] { $count } agente chiuso
   *[other] { $count } agenti chiusi
}

# What the banner offers.
review-panel-operation-next = Risolvi i conflitti per continuare, o chiedi all’agente di farlo.

# The list is on its way.
review-panel-loading = Lettura delle modifiche…

# A large folder: it doesn't open by itself.
review-panel-large = Cartella grande. Aprila per elencarne il contenuto.

# The worktree's first page is on its way.
review-panel-listing = Elenco in corso…

# An open folder that holds nothing.
review-panel-empty-folder = Questa cartella è vuota.

# An empty worktree.
review-panel-empty-worktree = Questo worktree è vuoto.

# Go to File's field.
review-panel-search-placeholder = Vai al file

# All files' tool, which opens Go to File.
review-panel-go-to-file = Vai al file

# Nothing matched.
review-panel-no-match = Nessun file corrispondente.

# The index is still being built.
review-panel-indexing = Indicizzazione del worktree in corso: a breve potrebbero esserci altri risultati.

# The panel with nothing to show: no Workspace.
review-panel-no-workspace = Seleziona uno spazio di lavoro per rivederne le modifiche.

# A row's Viewed toggle on a file already viewed: what clicking it does.
review-panel-mark-not-viewed = Segna come non visto

# A row's Viewed toggle on a file not yet viewed: what clicking it does.
review-panel-mark-viewed = Segna come visto

# The heading over the conflicted files.
review-panel-group-conflicts = Conflitti

# The heading over the changed files.
review-panel-group-changes = Modifiche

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
review-panel-status-added = Aggiunto

# A file's status in words: not tracked by git yet.
review-panel-status-untracked = Non tracciato

# A file's status in words: modified.
review-panel-status-modified = Modificato

# A file's status in words: deleted.
review-panel-status-deleted = Eliminato

# A file's status in words: renamed.
review-panel-status-renamed = Rinominato

# A file's status in words: in conflict.
review-panel-status-conflicted = In conflitto

# A Changes row's accessible name. $name is the file, $status its status in words.
# Same as English.
review-panel-file-label = { $name }, { $status }

# The banner shown when a merge stopped on conflicts.
review-panel-operation-merge = Il merge si è fermato a causa di conflitti.

# The banner shown when a rebase stopped on conflicts.
review-panel-operation-rebase = Il rebase si è fermato a causa di conflitti.

# The banner shown when a cherry-pick stopped on conflicts.
review-panel-operation-cherry-pick = Il cherry-pick si è fermato a causa di conflitti.

# The banner shown when a revert stopped on conflicts.
review-panel-operation-revert = Il revert si è fermato a causa di conflitti.

# Why the Changes list isn't the whole of what was asked: there is no base branch.
review-panel-degraded-no-base = Il branch di base è sconosciuto, quindi vengono mostrate le modifiche senza commit.

# Why the Changes list isn't the whole of what was asked: the repository couldn't be read.
review-panel-degraded-unreadable = Ensemblr non è riuscito a leggere il repository. Questo è l’ultimo elenco disponibile.

# The title of the empty state when the source shown has no changes.
review-panel-no-changes-title = Ancora nessuna modifica

# The line under that title.
review-panel-no-changes-line = Le modifiche compaiono qui man mano che vengono apportate.

# The title of the empty state when there are no uncommitted changes.
review-panel-nothing-uncommitted-title = Nessuna modifica senza commit

# The line under that title.
review-panel-nothing-uncommitted-line = È tutto in un commit.

# A folder's unlisted rest. $count is how many entries are not shown.
review-panel-more = Altri { $count }

# What Go to File's keys do. $open and $attach are key chords such as ↵ and ⌘↵.
review-panel-search-hint = { $open } apre · { $attach } allega alla chat
