## The code surface's words: its toolbar, its notices, a gap's buttons.

# The toolbar's toggles.
review-surface-unified = Unifié

# Side by side.
review-surface-split = Fractionné

# Why split is off.
review-surface-split-narrow = L'affichage fractionné demande 900 px de largeur. Élargissez la fenêtre ou fermez un panneau.

# The wrap toggle's tooltip: long lines wrap.
review-surface-wrap = Retour à la ligne des lignes longues

# The hidden characters toggle's tooltip.
review-surface-hidden = Afficher les caractères masqués

# The whole file toggle's tooltip: the whole file around the changes.
review-surface-whole = Afficher le fichier entier

# The file is viewed.
review-surface-viewed = Vu

# The menu that holds wrap, hidden characters and whole file on a narrow
# surface.
review-surface-view = Affichage

# Its items, in Title Case as menu items are.
review-surface-menu-wrap = Retour à la ligne

# Hidden characters, in the View menu.
review-surface-menu-hidden = Afficher les caractères masqués

# The whole file, in the View menu.
review-surface-menu-whole = Afficher le fichier entier

# A Markdown file's source.
# Same as English.
review-surface-source = Source

# A Markdown file's preview.
review-surface-preview = Aperçu

# A file outside the worktree: read-only.
review-surface-outside = Hors de l'espace de travail

# A gap's buttons.
# Same as English.
review-surface-gap-up = ↑ 20

# From its bottom.
# Same as English.
review-surface-gap-down = ↓ 20

# The document is on its way.
review-surface-loading = Ouverture…

# Nothing changed in it.
review-surface-no-diff = Aucun changement dans ce fichier.

# A picture whose file couldn't be read from its Machine.
review-surface-picture-unfetched = Impossible de charger cette image.

# An empty file.
review-surface-empty-file = Ce fichier est vide.

# The composer.
review-surface-composer-placeholder = Laisser un commentaire

# Its send button.
review-surface-post = Commenter

# Its cancel button.
review-surface-cancel = Annuler

# While it sends.
review-surface-posting = Publication…

# A comment on the whole file.
review-surface-on-file = Sur ce fichier

# A thread's actions.
review-surface-resolve = Résoudre

# Open it again.
review-surface-reopen = Rouvrir

# Answer it.
review-surface-reply = Répondre

# The reply field, empty.
review-surface-reply-placeholder = Écrire une réponse…

# To the chat.
review-surface-to-chat = Ajouter à la discussion

# The file's diff, from a thread.
review-surface-open-diff = Ouvrir le diff

# Gone.
review-surface-delete = Supprimer
# A thread's action: open it on its forge. $forge is github, gitlab or other.
review-surface-on-forge = Ouvrir sur { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] la forge
}

# The row menu's copy items.
review-surface-copy-line = Copier la ligne

# The whole hunk.
review-surface-copy-hunk = Copier le bloc

# A comment on the line.
review-surface-comment-here = Commenter la ligne

# Its one action.
review-surface-ask-agent = Demander à l'agent de résoudre

# A dialog that couldn't load: asks again.
review-surface-try-again = Réessayer

# A notice: a side is over the display limit. $lines is the side's line count, already formatted with separators.
review-surface-truncated = Affichage des 20 000 premières lignes sur { $lines } ; le reste est trop volumineux pour être affiché ici.

# A binary file's line. $old and $new are the sizes before and after, such as 14.2 KB.
review-surface-binary-changed = Fichier binaire : { $old } avant, { $new } après.

# A binary file's line when it is new. $size is its size.
review-surface-binary-added = Fichier binaire, { $size }.

# A binary file's line when it was deleted. $size is its former size.
review-surface-binary-deleted = Fichier binaire, { $size }, supprimé.

# A binary file's line with no sizes.
review-surface-binary = Fichier binaire.

# A gap's button when one line is hidden.
review-surface-gap-all-one = Afficher 1 ligne masquée

# A gap's button for all of its hidden lines. $lines is the count, formatted with separators.
review-surface-gap-all = Afficher { $lines } lignes masquées

# The reply dialog's title when the user answers their own comment.
review-surface-reply-to-you = Répondre à votre commentaire

# The reply dialog's title. $author is whoever wrote the comment, such as @mkovacs.
review-surface-reply-to = Répondre à { $author }

# A resolved thread, collapsed. $by is who resolved it.
review-surface-resolved-by = Résolu par { $by }

# The conflict view's line during a merge or rebase, with the sides next to each other.
review-surface-conflict-in-progress-split = Non fusionné : le nôtre à gauche, le leur à droite.

# The conflict view's line during a merge or rebase, with one side above the other.
review-surface-conflict-in-progress = Non fusionné : le nôtre d'abord, puis le leur.

# The conflict view's line for a branch that would conflict with its base, sides next to each other.
review-surface-conflict-against-base-split = Serait en conflit avec la base : cette branche à gauche, la base à droite.

# The conflict view's line for a branch that would conflict with its base, one side above the other.
review-surface-conflict-against-base = Serait en conflit avec la base : cette branche d'abord, puis la base.
