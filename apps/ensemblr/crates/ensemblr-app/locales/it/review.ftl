## Phase 10's words (Builder C): its commands' labels, its submenus, why a.

# File's submenu of pull request actions.
review-menu-pull-request = Pull request o richiesta di merge

# File's submenu of Changes actions.
review-menu-changes = Modifiche

# Mark Viewed's item on a file already viewed.
review-mark-not-viewed = Segna come non visto

# Keep Preview Tab Open's item in a row's menu, which opens that row.
review-keep-open = Tieni aperta

# The command that signs GitHub's CLI in, shown in the command chip wherever
# gh isn't signed in.
# Same as English.
review-gh-sign-in = gh auth login
# The command that signs GitLab's CLI in to a host, shown in the command chip
# wherever glab isn't signed in. $host is the GitLab host, such as gitlab.com.
# Same as English.
review-glab-sign-in = glab auth login --hostname { $host }
# The command that signs GitLab's CLI in when the host isn't known.
# Same as English.
review-glab-sign-in-any = glab auth login

# The menu item that runs the search files command.
review-label-search-files = Vai al file…

# The menu item that runs the keep preview tab open command.
review-label-keep-preview-tab-open = Tieni aperta la scheda di anteprima

# The menu item that runs the push branch command.
review-label-push-branch = Push del branch

# The menu item that runs the commit and push command.
review-label-commit-and-push = Commit e push

# The menu item that runs the create or update pr command.
review-label-create-or-update-pr = Crea o aggiorna pull request o richiesta di merge…

# The menu item that runs the create draft pr command.
review-label-create-draft-pr = Crea bozza di pull request o richiesta di merge…

# The menu item that runs the create pr manually command.
review-label-create-pr-manually = Crea pull request o richiesta di merge sulla piattaforma

# The menu item that runs the mark pr ready command.
review-label-mark-pr-ready = Segna come pronta per la revisione

# The menu item that runs the merge pr command.
review-label-merge-pr = Unisci…

# The menu item that runs the resolve conflicts command.
review-label-resolve-conflicts = Risolvi conflitti

# The menu item that runs the fix errors command.
review-label-fix-errors = Correggi i controlli non superati

# The menu item that runs the review changes command.
review-label-review-changes = Rivedi modifiche

# The menu item that runs the refresh checks command.
review-label-refresh-checks = Aggiorna controlli

# The menu item that runs the discard all uncommitted command.
review-label-discard-all-uncommitted = Scarta tutte le modifiche senza commit…

# The menu item that runs the add all comments to chat command.
review-label-add-all-comments-to-chat = Aggiungi tutti i commenti alla chat

# The menu item that runs the show agents command.
review-label-show-agents = Agenti

# The menu item that runs the show all files command.
review-label-show-all-files = Tutti i file

# The menu item that runs the show changes command.
review-label-show-changes = Modifiche

# The menu item that runs the show checks command.
review-label-show-checks = Controlli

# The menu item that runs the show uncommitted command.
review-label-show-uncommitted = Modifiche senza commit

# The menu item that runs the toggle split command.
review-label-toggle-split = Diff affiancato

# The menu item that runs the toggle wrap command.
review-label-toggle-wrap = A capo automatico

# The menu item that runs the toggle hidden chars command.
review-label-toggle-hidden-chars = Mostra caratteri nascosti

# The menu item that runs the toggle file mode command.
review-label-toggle-file-mode = Mostra tutto il file

# The menu item that runs the toggle markdown source command.
review-label-toggle-markdown-source = Mostra sorgente Markdown

# The menu item that runs the toggle viewed command.
review-label-toggle-viewed = Segna come visto

# The menu item that runs the next change command.
review-label-next-change = Modifica successiva

# The menu item that runs the previous change command.
review-label-previous-change = Modifica precedente
review-label-next-file = File modificato successivo
review-label-previous-file = File modificato precedente

# The menu item that runs the add comment command.
review-label-add-comment = Aggiungi commento

# The menu item that runs the submit comment command.
review-label-submit-comment = Pubblica commento

# The menu item that runs the open diff command.
review-label-open-diff = Apri diff

# The menu item that runs the open file command.
review-label-open-file = Apri file

# The menu item that runs the attach to chat command.
review-label-attach-to-chat = Allega alla chat

# The menu item that runs the attach diff to chat command.
review-label-attach-diff-to-chat = Allega il diff alla chat

# The menu item that runs the discard file command.
review-label-discard-file = Scarta modifiche…

# The menu item that runs the copy path command.
review-label-copy-path = Copia percorso

# The menu item that runs the add comment to chat command.
review-label-add-comment-to-chat = Aggiungi alla chat

# The menu item that runs the resolve comment command.
review-label-resolve-comment = Risolvi

# The menu item that runs the reply to comment command.
review-label-reply-to-comment = Rispondi

# The menu item that runs the delete comment command.
review-label-delete-comment = Elimina commento
# The menu item that runs the open on forge command. It is in the app's menus,
# where no Project is chosen, so it names no forge.
review-label-open-on-forge = Apri sulla piattaforma

# Why a review command is disabled: the branch has no pull request.
review-reason-no-pull-request = Questo branch non ha ancora una pull request né una richiesta di merge.

# Why a review command is disabled: the branch already has an open pull request.
review-reason-pull-request-open = Il branch ha già una pull request o richiesta di merge aperta.

# Why a review command is disabled: the pull request isn't a draft.
review-reason-not-draft = La pull request o richiesta di merge non è una bozza.

# Why a review command is disabled: the pull request is a draft.
review-reason-draft = La pull request o richiesta di merge è una bozza. Segnala prima come pronta.

# Why a review command is disabled: the pull request is merged or closed.
review-reason-not-open = La pull request o richiesta di merge è già unita o chiusa.

# Why a review command is disabled: no check is failing.
review-reason-no-failing-checks = Nessun controllo fallito.

# Why a review command is disabled: the Workspace has no changes.
review-reason-no-changes = Questo spazio di lavoro non ha modifiche.

# A file's size under 1 KB. $value is the number of bytes.
# Same as English.
review-size-bytes = { $value } B

# A file's size in kilobytes. $value is a number with one decimal.
# Same as English.
review-size-kilobytes = { $value } KB

# A file's size in megabytes. $value is a number with one decimal.
# Same as English.
review-size-megabytes = { $value } MB

# How long ago something happened: under a minute.
review-ago-just-now = adesso

# How long ago something happened, in minutes. Keep it short.
review-ago-minutes = { $count } min fa

# How long ago something happened, in hours. Keep it short.
review-ago-hours = { $count } h fa

# How long ago something happened: between one and two days.
review-ago-yesterday = ieri

# How long ago something happened, in days.
review-ago-days = { $count ->
    [one] { $count } giorno fa
   *[other] { $count } giorni fa
}

# A toast: a path was refused. $why is the reason, one of the review-path-* messages.
review-failure-invalid-path = Questo percorso non è valido: { $why }.

# A toast: the path is not a file. $path is the path.
review-failure-not-a-file = { $path } non è un file.

# A toast: the path is not a folder. $path is the path.
review-failure-not-a-directory = { $path } non è una cartella.

# A toast: a file couldn't be read. $path is the path.
review-failure-file-unreadable = Ensemblr non è riuscito a leggere { $path }.

# A toast: the file changed under the open view.
review-failure-text-gone = Quel file è cambiato. Aprilo di nuovo.

# A toast: the commit isn't on this branch.
review-failure-unknown-commit = Quel commit non si trova su questo branch.

# A toast: the comment no longer exists.
review-failure-unknown-comment = Quel commento non esiste più.

# A toast: the todo no longer exists.
review-failure-unknown-todo = Quella voce da fare non esiste più.

# A toast: a comment with no text was submitted.
review-failure-empty-body = Scrivi prima qualcosa.

# A toast: a comment is too long. $max is the limit in characters.
review-failure-body-too-long = Non superare i { $max } caratteri.

# A toast: too many comments at once. $max is the limit.
review-failure-too-many-comments = Aggiungi al massimo { $max } commenti contemporaneamente.

# A toast: a comment's line is no longer in the file.
review-failure-line-out-of-range = Quella riga non è più nel file.

# A toast: the files changed between the preview and the discard.
review-failure-discard-stale = I file sono cambiati da quando li hai visti. Controlla di nuovo cosa verrà scartato.

# A toast: the remote isn't GitHub.
review-failure-not-github = Ensemblr non identifica questo remoto. Usa un host riconosciuto o imposta questo repository come predefinito di gh.

# A notice: GitHub's CLI isn't signed in. A command to run sits beside it.
review-failure-gh-not-authenticated = { $forge ->
    [gitlab] Non hai effettuato l’accesso alla CLI di GitLab su { $host }. Esegui questo in un terminale, poi riprova.
   *[other] Non hai effettuato l’accesso alla CLI di GitHub. Esegui questo in un terminale, poi riprova.
}

# A toast: GitHub is limiting requests.
review-failure-gh-rate-limited = { $forge ->
    [gitlab] GitLab sta limitando le richieste. Ensemblr riproverà a breve.
   *[other] GitHub sta limitando le richieste. Ensemblr riproverà a breve.
}

# A toast: the branch has no pull request.
review-failure-no-pull-request = { $forge ->
    [gitlab] Questo branch non ha ancora una richiesta di merge.
   *[other] Questo branch non ha ancora una pull request.
}

# A toast: the pull request is a draft.
review-failure-pull-request-is-draft = { $forge ->
    [gitlab] La richiesta di merge è una bozza. Segnala prima come pronta.
   *[other] La pull request è una bozza. Segnala prima come pronta.
}

# A toast: the pull request isn't open.
review-failure-pull-request-not-open = { $forge ->
    [gitlab] La richiesta di merge non è aperta.
   *[other] La pull request non è aperta.
}

# A toast: new commits arrived after the merge summary was made.
review-failure-head-moved = Sono arrivati nuovi commit dopo il riepilogo e il merge non è stato eseguito. Controlla di nuovo.

# A toast: checks are failing or still running.
review-failure-checks-block-merge = { $forge ->
    [gitlab] Alcuni controlli non sono superati o sono ancora in corso.
   *[other] Alcuni controlli non sono superati o sono ancora in corso. Esegui comunque il merge solo se sei sicuro.
}

# A toast: the pull request conflicts with its base.
review-failure-merge-conflicts = { $forge ->
    [gitlab] La richiesta di merge è in conflitto con il branch di destinazione. Risolvi prima i conflitti.
   *[other] La pull request è in conflitto con la sua base. Risolvi prima i conflitti.
}

# A toast: the branch has no upstream.
review-failure-no-upstream = Il branch non ha un upstream. Attiva l’impostazione dell’upstream durante il push o impostane uno.

# A toast: there is nothing to push.
review-failure-nothing-to-push = Non c’è nulla di nuovo da inviare con push.

# A toast: a git command failed.
review-failure-git = Git ha restituito un errore. Il log di Ensemblr riporta il motivo.

# A toast: GitHub's CLI failed.
review-failure-gh = La CLI di GitHub ha restituito un errore. Il log di Ensemblr riporta il motivo.
# A toast: GitLab's CLI isn't installed or won't start.
review-failure-glab-unavailable = La CLI di GitLab (glab) non è installata o non si avvia.
# A toast: GitLab's CLI failed.
review-failure-glab = Errore della CLI di GitLab. Il motivo è nel log di Ensemblr.

# Why a path was refused, after "That path won't do:": it is empty.
review-path-empty = è vuoto

# Why a path was refused: it starts at the root.
review-path-absolute = inizia dalla radice

# Why a path was refused: it contains . or .. segments.
review-path-relative = contiene . o ..

# Why a path was refused: it reaches into the .git folder.
review-path-git-dir = punta dentro .git

# Why a path was refused: a part of it starts with a dash.
review-path-dash = una sua parte inizia con -

# Why a path was refused: it has a backslash or a NUL character.
review-path-character = contiene una barra rovesciata o un carattere NUL

# Why a path was refused: it is too long.
review-path-too-long = è troppo lungo

# Why GitHub refused a merge: the branch rules.
review-merge-refused-policy = { $forge ->
    [gitlab] Le regole di merge di GitLab hanno rifiutato il merge.
   *[other] Le regole dei branch di GitHub hanno rifiutato il merge.
}

# Why GitHub refused a merge: the account's permissions.
review-merge-refused-permissions = { $forge ->
    [gitlab] Il tuo account GitLab non può unire questa richiesta di merge.
   *[other] Il tuo account GitHub non può unire questa pull request.
}

# Why GitHub refused a merge: the merge queue.
review-merge-refused-queue = { $forge ->
    [gitlab] Il merge train ha rifiutato la richiesta di merge.
   *[other] La coda di merge ha rifiutato la pull request.
}

# Why GitHub refused a merge: no known reason.
review-merge-refused-other = { $forge ->
    [gitlab] GitLab ha rifiutato il merge. Il motivo è nel log di Ensemblr.
   *[other] GitHub ha rifiutato il merge. Il motivo è nel log di Ensemblr.
}

# Why the remote refused a push: it has commits this branch hasn't.
review-push-rejected-non-fast-forward = Il repository remoto ha commit che questo branch non ha. Esegui prima un pull o un rebase.

# Why the remote refused a push: a hook.
review-push-rejected-hook = Un hook del repository remoto ha rifiutato il push.

# Why the remote refused a push: credentials.
review-push-rejected-auth = Il repository remoto non ha accettato le tue credenziali.

# Why the remote refused a push: the branch is protected.
review-push-rejected-protected = Il branch è protetto sul repository remoto.

# Why the remote refused a push: no known reason.
review-push-rejected-other = Il repository remoto ha rifiutato il push. Il log di Ensemblr riporta il motivo.
