## Phase 10's words (Builder C): its commands' labels, its submenus, why a.

# File's submenu of pull request actions.
review-menu-pull-request = Pull request ou demande de fusion

# File's submenu of Changes actions.
review-menu-changes = Changements

# Mark Viewed's item on a file already viewed.
review-mark-not-viewed = Marquer comme non vu

# Keep Preview Tab Open's item in a row's menu, which opens that row.
review-keep-open = Garder ouvert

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
review-label-search-files = Aller au fichier…

# The menu item that runs the keep preview tab open command.
review-label-keep-preview-tab-open = Garder l'onglet d'aperçu ouvert

# The menu item that runs the push branch command.
review-label-push-branch = Pousser la branche

# The menu item that runs the commit and push command.
review-label-commit-and-push = Valider et pousser

# The menu item that runs the create or update pr command.
review-label-create-or-update-pr = Créer ou mettre à jour la pull request ou la demande de fusion…

# The menu item that runs the create draft pr command.
review-label-create-draft-pr = Créer une pull request ou demande de fusion brouillon…

# The menu item that runs the create pr manually command.
review-label-create-pr-manually = Créer la pull request ou la demande de fusion sur la forge

# The menu item that runs the mark pr ready command.
review-label-mark-pr-ready = Marquer comme prête pour la revue

# The menu item that runs the merge pr command.
review-label-merge-pr = Fusionner…

# The menu item that runs the resolve conflicts command.
review-label-resolve-conflicts = Résoudre les conflits

# The menu item that runs the fix errors command.
review-label-fix-errors = Corriger les vérifications en échec

# The menu item that runs the review changes command.
review-label-review-changes = Relire les changements

# The menu item that runs the refresh checks command.
review-label-refresh-checks = Actualiser les vérifications

# The menu item that runs the discard all uncommitted command.
review-label-discard-all-uncommitted = Abandonner tous les changements non commités…

# The menu item that runs the add all comments to chat command.
review-label-add-all-comments-to-chat = Ajouter tous les commentaires à la discussion

# The menu item that runs the show agents command.
# Same as English.
review-label-show-agents = Agents

# The menu item that runs the show all files command.
review-label-show-all-files = Tous les fichiers

# The menu item that runs the show changes command.
review-label-show-changes = Changements

# The menu item that runs the show checks command.
review-label-show-checks = Vérifications

# The menu item that runs the show uncommitted command.
review-label-show-uncommitted = Changements non commités

# The menu item that runs the toggle split command.
review-label-toggle-split = Diff en deux colonnes

# The menu item that runs the toggle wrap command.
review-label-toggle-wrap = Retour à la ligne

# The menu item that runs the toggle hidden chars command.
review-label-toggle-hidden-chars = Afficher les caractères masqués

# The menu item that runs the toggle file mode command.
review-label-toggle-file-mode = Afficher le fichier entier

# The menu item that runs the toggle markdown source command.
review-label-toggle-markdown-source = Afficher la source Markdown

# The menu item that runs the toggle viewed command.
review-label-toggle-viewed = Marquer comme vu

# The menu item that runs the next change command.
review-label-next-change = Changement suivant

# The menu item that runs the previous change command.
review-label-previous-change = Changement précédent
review-label-next-file = Fichier modifié suivant
review-label-previous-file = Fichier modifié précédent

# The menu item that runs the add comment command.
review-label-add-comment = Ajouter un commentaire

# The menu item that runs the submit comment command.
review-label-submit-comment = Publier le commentaire

# The menu item that runs the open diff command.
review-label-open-diff = Ouvrir le diff

# The menu item that runs the open file command.
review-label-open-file = Ouvrir le fichier

# The menu item that runs the attach to chat command.
review-label-attach-to-chat = Joindre à la discussion

# The menu item that runs the attach diff to chat command.
review-label-attach-diff-to-chat = Joindre le diff à la discussion

# The menu item that runs the discard file command.
review-label-discard-file = Abandonner les changements…

# The menu item that runs the copy path command.
review-label-copy-path = Copier le chemin

# The menu item that runs the add comment to chat command.
review-label-add-comment-to-chat = Ajouter à la discussion

# The menu item that runs the resolve comment command.
review-label-resolve-comment = Résoudre

# The menu item that runs the reply to comment command.
review-label-reply-to-comment = Répondre

# The menu item that runs the delete comment command.
review-label-delete-comment = Supprimer le commentaire
# The menu item that runs the open on forge command. It is in the app's menus,
# where no Project is chosen, so it names no forge.
review-label-open-on-forge = Ouvrir sur la forge

# Why a review command is disabled: the branch has no pull request.
review-reason-no-pull-request = Cette branche n'a pas encore de pull request ni de demande de fusion.

# Why a review command is disabled: the branch already has an open pull request.
review-reason-pull-request-open = La branche a déjà une pull request ou une demande de fusion ouverte.

# Why a review command is disabled: the pull request isn't a draft.
review-reason-not-draft = La pull request ou demande de fusion n'est pas un brouillon.

# Why a review command is disabled: the pull request is a draft.
review-reason-draft = La pull request ou demande de fusion est un brouillon. Marquez-la d'abord comme prête.

# Why a review command is disabled: the pull request is merged or closed.
review-reason-not-open = La pull request ou demande de fusion est fusionnée ou fermée.

# Why a review command is disabled: no check is failing.
review-reason-no-failing-checks = Aucune vérification n'est en échec.

# Why a review command is disabled: the Workspace has no changes.
review-reason-no-changes = Cet espace de travail n'a aucun changement.

# A file's size under 1 KB. $value is the number of bytes.
review-size-bytes = { $value } o

# A file's size in kilobytes. $value is a number with one decimal.
review-size-kilobytes = { $value } Ko

# A file's size in megabytes. $value is a number with one decimal.
review-size-megabytes = { $value } Mo

# How long ago something happened: under a minute.
review-ago-just-now = à l'instant

# How long ago something happened, in minutes. Keep it short.
review-ago-minutes = il y a { $count } min

# How long ago something happened, in hours. Keep it short.
review-ago-hours = il y a { $count } h

# How long ago something happened: between one and two days.
review-ago-yesterday = hier

# How long ago something happened, in days.
review-ago-days = { $count ->
    [one] il y a { $count } jour
   *[other] il y a { $count } jours
}

# A toast: a path was refused. $why is the reason, one of the review-path-* messages.
review-failure-invalid-path = Ce chemin ne convient pas : { $why }.

# A toast: the path is not a file. $path is the path.
review-failure-not-a-file = { $path } n'est pas un fichier.

# A toast: the path is not a folder. $path is the path.
review-failure-not-a-directory = { $path } n'est pas un dossier.

# A toast: a file couldn't be read. $path is the path.
review-failure-file-unreadable = Ensemblr n'a pas pu lire { $path }.

# A toast: the file changed under the open view.
review-failure-text-gone = Ce fichier a changé. Rouvrez-le.

# A toast: the commit isn't on this branch.
review-failure-unknown-commit = Ce commit n'est pas sur cette branche.

# A toast: the comment no longer exists.
review-failure-unknown-comment = Ce commentaire n'existe plus.

# A toast: the todo no longer exists.
review-failure-unknown-todo = Cette tâche n'existe plus.

# A toast: a comment with no text was submitted.
review-failure-empty-body = Écrivez d'abord quelque chose.

# A toast: a comment is too long. $max is the limit in characters.
review-failure-body-too-long = Écrivez moins de { $max } caractères.

# A toast: too many comments at once. $max is the limit.
review-failure-too-many-comments = Ajoutez au plus { $max } commentaires à la fois.

# A toast: a comment's line is no longer in the file.
review-failure-line-out-of-range = Cette ligne n'est plus dans le fichier.

# A toast: the files changed between the preview and the discard.
review-failure-discard-stale = Les fichiers ont changé depuis votre consultation. Vérifiez à nouveau ce qui sera abandonné.

# A toast: the remote isn't GitHub.
review-failure-not-github = Ensemblr ne peut pas identifier ce distant. Utilisez un hôte reconnu ou définissez ce dépôt par défaut dans gh.

# A notice: GitHub's CLI isn't signed in. A command to run sits beside it.
review-failure-gh-not-authenticated = { $forge ->
    [gitlab] La CLI de GitLab n'est pas connectée à { $host }. Exécutez ceci dans un terminal, puis réessayez.
   *[other] La CLI de GitHub n'est pas connectée. Exécutez ceci dans un terminal, puis réessayez.
}

# A toast: GitHub is limiting requests.
review-failure-gh-rate-limited = { $forge ->
    [gitlab] GitLab limite les requêtes. Ensemblr réessaiera sous peu.
   *[other] GitHub limite les requêtes. Ensemblr réessaiera sous peu.
}

# A toast: the branch has no pull request.
review-failure-no-pull-request = { $forge ->
    [gitlab] Cette branche n'a pas encore de demande de fusion.
   *[other] Cette branche n'a pas encore de pull request.
}

# A toast: the pull request is a draft.
review-failure-pull-request-is-draft = { $forge ->
    [gitlab] La demande de fusion est un brouillon. Marquez-la d'abord comme prête.
   *[other] La pull request est un brouillon. Marquez-la d'abord comme prête.
}

# A toast: the pull request isn't open.
review-failure-pull-request-not-open = { $forge ->
    [gitlab] La demande de fusion n'est pas ouverte.
   *[other] La pull request n'est pas ouverte.
}

# A toast: new commits arrived after the merge summary was made.
review-failure-head-moved = De nouveaux commits sont arrivés depuis le résumé : rien n'a été fusionné. Regardez à nouveau.

# A toast: checks are failing or still running.
review-failure-checks-block-merge = { $forge ->
    [gitlab] Des vérifications sont en échec ou encore en cours.
   *[other] Des vérifications sont en échec ou encore en cours. Vérifiez que vous souhaitez poursuivre la fusion.
}

# A toast: the pull request conflicts with its base.
review-failure-merge-conflicts = { $forge ->
    [gitlab] La demande de fusion est en conflit avec sa cible. Résolvez d'abord les conflits.
   *[other] La pull request est en conflit avec sa base. Résolvez d'abord les conflits.
}

# A toast: the branch has no upstream.
review-failure-no-upstream = Cette branche n'a pas de branche amont. Définissez-la manuellement ou activez sa configuration automatique au premier push.

# A toast: there is nothing to push.
review-failure-nothing-to-push = Il n'y a rien de nouveau à pousser.

# A toast: a git command failed.
review-failure-git = Git a échoué. Le journal d'Ensemblr en donne la raison.

# A toast: GitHub's CLI failed.
review-failure-gh = La CLI de GitHub a échoué. Le journal d'Ensemblr en donne la raison.
# A toast: GitLab's CLI isn't installed or won't start.
review-failure-glab-unavailable = La CLI de GitLab, glab, n'est pas installée ou ne démarre pas.
# A toast: GitLab's CLI failed.
review-failure-glab = La CLI de GitLab a échoué. Le journal d'Ensemblr en donne la raison.

# Why a path was refused, after "That path won't do:": it is empty.
review-path-empty = il est vide

# Why a path was refused: it starts at the root.
review-path-absolute = il part de la racine

# Why a path was refused: it contains . or .. segments.
review-path-relative = il contient . ou ..

# Why a path was refused: it reaches into the .git folder.
review-path-git-dir = il pointe dans .git

# Why a path was refused: a part of it starts with a dash.
review-path-dash = l'une de ses parties commence par -

# Why a path was refused: it has a backslash or a NUL character.
review-path-character = il contient une barre oblique inverse ou un caractère NUL

# Why a path was refused: it is too long.
review-path-too-long = il est trop long

# Why GitHub refused a merge: the branch rules.
review-merge-refused-policy = { $forge ->
    [gitlab] Les règles de fusion de GitLab ont refusé la fusion.
   *[other] Les règles de branche de GitHub ont refusé la fusion.
}

# Why GitHub refused a merge: the account's permissions.
review-merge-refused-permissions = { $forge ->
    [gitlab] Votre compte GitLab ne peut pas fusionner cette demande de fusion.
   *[other] Votre compte GitHub ne peut pas fusionner cette pull request.
}

# Why GitHub refused a merge: the merge queue.
review-merge-refused-queue = { $forge ->
    [gitlab] Le train de fusion a refusé la demande de fusion.
   *[other] La file de fusion a refusé la pull request.
}

# Why GitHub refused a merge: no known reason.
review-merge-refused-other = { $forge ->
    [gitlab] GitLab a refusé la fusion. Le journal d'Ensemblr en donne la raison.
   *[other] GitHub a refusé la fusion. Le journal d'Ensemblr en donne la raison.
}

# Why the remote refused a push: it has commits this branch hasn't.
review-push-rejected-non-fast-forward = Le dépôt distant a des commits que cette branche n'a pas. Faites d'abord un pull ou un rebase.

# Why the remote refused a push: a hook.
review-push-rejected-hook = Un hook du dépôt distant a refusé le push.

# Why the remote refused a push: credentials.
review-push-rejected-auth = Le dépôt distant n'a pas accepté vos identifiants.

# Why the remote refused a push: the branch is protected.
review-push-rejected-protected = La branche est protégée sur le dépôt distant.

# Why the remote refused a push: no known reason.
review-push-rejected-other = Le dépôt distant a refusé le push. Le journal d'Ensemblr en donne la raison.
