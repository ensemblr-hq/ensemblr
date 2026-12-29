## The right panel's words: its tabs, All files, Changes and Go to File.

# The source menu's first two items.
review-panel-all-changes = Tous les changements

# The uncommitted changes, as the source menu names them.
review-panel-uncommitted = Changements non commités

# The source menu's group of commits.
# Same as English.
review-panel-commits = Commits

# The uncommitted changes, on the strip's chip that leaves them.
review-panel-uncommitted-short = Non commités

# The source menu's button.
review-panel-choose-source = Choisir les changements à afficher

# The chip that goes back to All changes.
review-panel-show-all = Afficher tous les changements

# The grouping toggle, while the list is flat.
review-panel-group-by-folder = Grouper par dossier

# The grouping toggle, while the list is by folder.
review-panel-show-as-list = Afficher en liste

# The Agents tab's toggle, while closed agents are hidden.
review-panel-show-closed-agents = Afficher les agents fermés

# The Agents tab's toggle, while closed agents show.
review-panel-hide-closed-agents = Masquer les agents fermés

# The same toggle beside the count of closed agents: hides them.
review-panel-hide = Masquer

# The same toggle beside the count of closed agents: shows them.
review-panel-show = Afficher

# How many of the Workspace's agents are closed.
review-panel-closed-agents = { $count ->
    [0] Aucun agent fermé
    [one] { $count } agent fermé
   *[other] { $count } agents fermés
}

# What the banner offers.
review-panel-operation-next = Résolvez les conflits pour continuer, ou demandez à l'agent de le faire.

# The list is on its way.
review-panel-loading = Lecture des changements…

# A large folder: it doesn't open by itself.
review-panel-large = Dossier volumineux. Ouvrez-le pour le lister.

# The worktree's first page is on its way.
review-panel-listing = Listage…

# An open folder that holds nothing.
review-panel-empty-folder = Ce dossier est vide.

# An empty worktree.
review-panel-empty-worktree = Ce worktree est vide.

# Go to File's field.
review-panel-search-placeholder = Aller au fichier

# All files' tool, which opens Go to File.
review-panel-go-to-file = Aller au fichier

# Nothing matched.
review-panel-no-match = Aucun fichier ne correspond.

# The index is still being built.
review-panel-indexing = Indexation du worktree en cours ; d'autres résultats peuvent apparaître.

# The panel with nothing to show: no Workspace.
review-panel-no-workspace = Sélectionnez un espace de travail pour relire ses changements.

# A row's Viewed toggle on a file already viewed: what clicking it does.
review-panel-mark-not-viewed = Marquer comme non vu

# A row's Viewed toggle on a file not yet viewed: what clicking it does.
review-panel-mark-viewed = Marquer comme vu

# The heading over the conflicted files.
review-panel-group-conflicts = Conflits

# The heading over the changed files.
review-panel-group-changes = Changements

# A file's status as one letter, which carries it without colour: added. Keep it to one character.
# Same as English.
review-panel-letter-added = A

# A file's status as one letter: untracked. Keep it to one character.
review-panel-letter-untracked = N

# A file's status as one letter: modified. Keep it to one character.
# Same as English.
review-panel-letter-modified = M

# A file's status as one letter: deleted. Keep it to one character.
review-panel-letter-deleted = S

# A file's status as one letter: renamed. Keep it to one character.
# Same as English.
review-panel-letter-renamed = R

# A file's status as one letter: conflicted. Keep it to one character.
# Same as English.
review-panel-letter-conflicted = !

# A file's status in words, the letter's tooltip and accessible name: added.
review-panel-status-added = Ajouté

# A file's status in words: not tracked by git yet.
review-panel-status-untracked = Non suivi

# A file's status in words: modified.
review-panel-status-modified = Modifié

# A file's status in words: deleted.
review-panel-status-deleted = Supprimé

# A file's status in words: renamed.
review-panel-status-renamed = Renommé

# A file's status in words: in conflict.
review-panel-status-conflicted = En conflit

# A Changes row's accessible name. $name is the file, $status its status in words.
# Same as English.
review-panel-file-label = { $name }, { $status }

# The banner shown when a merge stopped on conflicts.
review-panel-operation-merge = Une fusion s'est arrêtée sur des conflits.

# The banner shown when a rebase stopped on conflicts.
review-panel-operation-rebase = Un rebase s'est arrêté sur des conflits.

# The banner shown when a cherry-pick stopped on conflicts.
review-panel-operation-cherry-pick = Un cherry-pick s'est arrêté sur des conflits.

# The banner shown when a revert stopped on conflicts.
review-panel-operation-revert = Un revert s'est arrêté sur des conflits.

# Why the Changes list isn't the whole of what was asked: there is no base branch.
review-panel-degraded-no-base = Aucune branche de base n'est connue : ce sont donc les changements non commités.

# Why the Changes list isn't the whole of what was asked: the repository couldn't be read.
review-panel-degraded-unreadable = Ensemblr n'a pas pu lire le dépôt ; voici la dernière liste.

# The title of the empty state when the source shown has no changes.
review-panel-no-changes-title = Aucun changement pour l'instant

# The line under that title.
review-panel-no-changes-line = Les modifications apparaissent ici au fur et à mesure.

# The title of the empty state when there are no uncommitted changes.
review-panel-nothing-uncommitted-title = Rien de non commité

# The line under that title.
review-panel-nothing-uncommitted-line = Tout est dans un commit.

# A folder's unlisted rest. $count is how many entries are not shown.
review-panel-more = { $count } de plus

# What Go to File's keys do. $open and $attach are key chords such as ↵ and ⌘↵.
review-panel-search-hint = { $open } ouvre · { $attach } joint à la discussion
