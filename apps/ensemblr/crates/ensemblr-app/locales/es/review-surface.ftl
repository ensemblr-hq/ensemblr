## The code surface's words: its toolbar, its notices, a gap's buttons.

# The toolbar's toggles.
review-surface-unified = Unificada

# Side by side.
review-surface-split = En paralelo

# Why split is off.
review-surface-split-narrow = La vista en paralelo necesita 900 px de ancho. Amplía la ventana o cierra un panel.

# The wrap toggle's tooltip: long lines wrap.
review-surface-wrap = Ajustar líneas largas

# The hidden characters toggle's tooltip.
review-surface-hidden = Mostrar caracteres ocultos

# The whole file toggle's tooltip: the whole file around the changes.
review-surface-whole = Mostrar archivo completo

# The file is viewed.
review-surface-viewed = Visto

# The menu that holds wrap, hidden characters and whole file on a narrow
# surface.
review-surface-view = Ver

# Its items, in Title Case as menu items are.
review-surface-menu-wrap = Ajustar líneas

# Hidden characters, in the View menu.
review-surface-menu-hidden = Mostrar caracteres ocultos

# The whole file, in the View menu.
review-surface-menu-whole = Mostrar archivo completo

# A Markdown file's source.
review-surface-source = Código fuente

# A Markdown file's preview.
review-surface-preview = Vista previa

# A file outside the worktree: read-only.
review-surface-outside = Fuera del espacio de trabajo

# A gap's buttons.
# Same as English.
review-surface-gap-up = ↑ 20

# From its bottom.
# Same as English.
review-surface-gap-down = ↓ 20

# The document is on its way.
review-surface-loading = Abriendo…

# Nothing changed in it.
review-surface-no-diff = Este archivo no tiene cambios.

# A picture whose file couldn't be read from its Machine.
review-surface-picture-unfetched = No se ha podido cargar esta imagen.

# An empty file.
review-surface-empty-file = Este archivo está vacío.

# The composer.
review-surface-composer-placeholder = Deja un comentario

# Its send button.
review-surface-post = Comentar

# Its cancel button.
review-surface-cancel = Cancelar

# While it sends.
review-surface-posting = Publicando…

# A comment on the whole file.
review-surface-on-file = En este archivo

# A thread's actions.
review-surface-resolve = Resolver

# Open it again.
review-surface-reopen = Reabrir

# Answer it.
review-surface-reply = Responder

# The reply field, empty.
review-surface-reply-placeholder = Escribe una respuesta…

# To the chat.
review-surface-to-chat = Agregar al chat

# The file's diff, from a thread.
review-surface-open-diff = Abrir diferencias

# Gone.
review-surface-delete = Eliminar
# A thread's action: open it on its forge. $forge is github, gitlab or other.
review-surface-on-forge = Abrir en { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] la plataforma
}

# The row menu's copy items.
review-surface-copy-line = Copiar línea

# The whole hunk.
review-surface-copy-hunk = Copiar bloque de cambios

# A comment on the line.
review-surface-comment-here = Comentar en esta línea

# Its one action.
review-surface-ask-agent = Pedir al agente que lo resuelva

# A dialog that couldn't load: asks again.
review-surface-try-again = Reintentar

# A notice: a side is over the display limit. $lines is the side's line count, already formatted with separators.
review-surface-truncated = Se muestran las primeras 20 000 de { $lines } líneas. El resto es demasiado grande para mostrarse aquí.

# A binary file's line. $old and $new are the sizes before and after, such as 14.2 KB.
review-surface-binary-changed = Archivo binario. Antes: { $old }. Después: { $new }.

# A binary file's line when it is new. $size is its size.
review-surface-binary-added = Archivo binario de { $size }.

# A binary file's line when it was deleted. $size is its former size.
review-surface-binary-deleted = Archivo binario de { $size }, eliminado.

# A binary file's line with no sizes.
review-surface-binary = Archivo binario.

# A gap's button when one line is hidden.
review-surface-gap-all-one = Mostrar 1 línea oculta

# A gap's button for all of its hidden lines. $lines is the count, formatted with separators.
review-surface-gap-all = Mostrar { $lines } líneas ocultas

# The reply dialog's title when the user answers their own comment.
review-surface-reply-to-you = Respuesta a tu comentario

# The reply dialog's title. $author is whoever wrote the comment, such as @mkovacs.
review-surface-reply-to = Respuesta a { $author }

# A resolved thread, collapsed. $by is who resolved it.
review-surface-resolved-by = Resuelto por { $by }

# The conflict view's line during a merge or rebase, with the sides next to each other.
review-surface-conflict-in-progress-split = Sin fusionar. Nuestros cambios a la izquierda y los suyos a la derecha.

# The conflict view's line during a merge or rebase, with one side above the other.
review-surface-conflict-in-progress = Sin fusionar. Primero nuestros cambios, luego los suyos.

# The conflict view's line for a branch that would conflict with its base, sides next to each other.
review-surface-conflict-against-base-split = Habría conflictos con la base. Esta rama a la izquierda y la base a la derecha.

# The conflict view's line for a branch that would conflict with its base, one side above the other.
review-surface-conflict-against-base = Habría conflictos con la base. Primero esta rama, luego la base.
