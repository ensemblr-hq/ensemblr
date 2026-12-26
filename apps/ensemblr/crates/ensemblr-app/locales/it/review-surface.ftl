## The code surface's words: its toolbar, its notices, a gap's buttons.

# The toolbar's toggles.
review-surface-unified = Unificato

# Side by side.
review-surface-split = Affiancato

# Why split is off.
review-surface-split-narrow = La vista affiancata richiede 900 px di larghezza. Allarga la finestra o chiudi un pannello.

# The wrap toggle's tooltip: long lines wrap.
review-surface-wrap = Manda a capo le righe lunghe

# The hidden characters toggle's tooltip.
review-surface-hidden = Mostra caratteri nascosti

# The whole file toggle's tooltip: the whole file around the changes.
review-surface-whole = Mostra tutto il file

# The file is viewed.
review-surface-viewed = Visto

# The menu that holds wrap, hidden characters and whole file on a narrow
# surface.
review-surface-view = Visualizza

# Its items, in Title Case as menu items are.
review-surface-menu-wrap = A capo automatico

# Hidden characters, in the View menu.
review-surface-menu-hidden = Mostra caratteri nascosti

# The whole file, in the View menu.
review-surface-menu-whole = Mostra tutto il file

# A Markdown file's source.
review-surface-source = Sorgente

# A Markdown file's preview.
review-surface-preview = Anteprima

# A file outside the worktree: read-only.
review-surface-outside = Fuori dallo spazio di lavoro

# A gap's buttons.
# Same as English.
review-surface-gap-up = ↑ 20

# From its bottom.
# Same as English.
review-surface-gap-down = ↓ 20

# The document is on its way.
review-surface-loading = Apertura…

# Nothing changed in it.
review-surface-no-diff = Nessuna modifica nel file.

# A picture whose file couldn't be read from its Machine.
review-surface-picture-unfetched = Impossibile caricare questa immagine.

# An empty file.
review-surface-empty-file = Questo file è vuoto.

# The composer.
review-surface-composer-placeholder = Scrivi un commento

# Its send button.
review-surface-post = Commenta

# Its cancel button.
review-surface-cancel = Annulla

# While it sends.
review-surface-posting = Pubblicazione…

# A comment on the whole file.
review-surface-on-file = Su questo file

# A thread's actions.
review-surface-resolve = Risolvi

# Open it again.
review-surface-reopen = Riapri

# Answer it.
review-surface-reply = Rispondi

# The reply field, empty.
review-surface-reply-placeholder = Scrivi una risposta…

# To the chat.
review-surface-to-chat = Aggiungi alla chat

# The file's diff, from a thread.
review-surface-open-diff = Apri diff

# Gone.
review-surface-delete = Elimina
# A thread's action: open it on its forge. $forge is github, gitlab or other.
review-surface-on-forge = Apri su { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] la piattaforma
}

# The row menu's copy items.
review-surface-copy-line = Copia riga

# The whole hunk.
review-surface-copy-hunk = Copia blocco

# A comment on the line.
review-surface-comment-here = Commenta la riga

# Its one action.
review-surface-ask-agent = Chiedi all’agente di risolvere

# A dialog that couldn't load: asks again.
review-surface-try-again = Riprova

# A notice: a side is over the display limit. $lines is the side's line count, already formatted with separators.
review-surface-truncated = Vengono mostrate le prime 20.000 righe su { $lines }: il resto è troppo grande per essere mostrato qui.

# A binary file's line. $old and $new are the sizes before and after, such as 14.2 KB.
review-surface-binary-changed = File binario: { $old } prima, { $new } dopo.

# A binary file's line when it is new. $size is its size.
review-surface-binary-added = File binario, { $size }.

# A binary file's line when it was deleted. $size is its former size.
review-surface-binary-deleted = File binario, { $size }, eliminato.

# A binary file's line with no sizes.
review-surface-binary = File binario.

# A gap's button when one line is hidden.
review-surface-gap-all-one = Mostra 1 riga nascosta

# A gap's button for all of its hidden lines. $lines is the count, formatted with separators.
review-surface-gap-all = Mostra { $lines } righe nascoste

# The reply dialog's title when the user answers their own comment.
review-surface-reply-to-you = Rispondi al tuo commento

# The reply dialog's title. $author is whoever wrote the comment, such as @mkovacs.
review-surface-reply-to = Rispondi a { $author }

# A resolved thread, collapsed. $by is who resolved it.
review-surface-resolved-by = Risolto da { $by }

# The conflict view's line during a merge or rebase, with the sides next to each other.
review-surface-conflict-in-progress-split = Merge incompleto. A sinistra le nostre modifiche, a destra le loro.

# The conflict view's line during a merge or rebase, with one side above the other.
review-surface-conflict-in-progress = Merge incompleto. Prima le nostre modifiche, poi le loro.

# The conflict view's line for a branch that would conflict with its base, sides next to each other.
review-surface-conflict-against-base-split = Sarebbe in conflitto con il branch di base. A sinistra questo branch, a destra il branch di base.

# The conflict view's line for a branch that would conflict with its base, one side above the other.
review-surface-conflict-against-base = Sarebbe in conflitto con il branch di base. Prima questo branch, poi il branch di base.
