## Phase 10's words (Builder C): its commands' labels, its submenus, why a.

# File's submenu of pull request actions.
# Same as English.
review-menu-pull-request = Pull- oder Merge-Request

# File's submenu of Changes actions.
review-menu-changes = Änderungen

# Mark Viewed's item on a file already viewed.
review-mark-not-viewed = Als ungesehen markieren

# Keep Preview Tab Open's item in a row's menu, which opens that row.
review-keep-open = Offen lassen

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
review-label-search-files = Zur Datei…

# The menu item that runs the keep preview tab open command.
review-label-keep-preview-tab-open = Vorschau-Tab offen lassen

# The menu item that runs the push branch command.
review-label-push-branch = Branch pushen

# The menu item that runs the commit and push command.
review-label-commit-and-push = Committen und pushen

# The menu item that runs the create or update pr command.
review-label-create-or-update-pr = Pull- oder Merge-Request erstellen oder aktualisieren…

# The menu item that runs the create draft pr command.
review-label-create-draft-pr = Entwurf für Pull- oder Merge-Request erstellen…

# The menu item that runs the create pr manually command.
review-label-create-pr-manually = Pull- oder Merge-Request auf der Forge erstellen

# The menu item that runs the mark pr ready command.
review-label-mark-pr-ready = Für Review freigeben

# The menu item that runs the merge pr command.
review-label-merge-pr = Mergen…

# The menu item that runs the resolve conflicts command.
review-label-resolve-conflicts = Konflikte lösen

# The menu item that runs the fix errors command.
review-label-fix-errors = Fehlgeschlagene Checks beheben

# The menu item that runs the review changes command.
review-label-review-changes = Änderungen prüfen

# The menu item that runs the refresh checks command.
review-label-refresh-checks = Checks aktualisieren

# The menu item that runs the discard all uncommitted command.
review-label-discard-all-uncommitted = Alle nicht committeten Änderungen verwerfen…

# The menu item that runs the add all comments to chat command.
review-label-add-all-comments-to-chat = Alle Kommentare zum Chat hinzufügen

# The menu item that runs the show agents command.
review-label-show-agents = Agenten

# The menu item that runs the show all files command.
review-label-show-all-files = Alle Dateien

# The menu item that runs the show changes command.
review-label-show-changes = Änderungen

# The menu item that runs the show checks command.
# Same as English.
review-label-show-checks = Checks

# The menu item that runs the show uncommitted command.
review-label-show-uncommitted = Nicht committete Änderungen

# The menu item that runs the toggle split command.
review-label-toggle-split = Geteilter Diff

# The menu item that runs the toggle wrap command.
review-label-toggle-wrap = Zeilen umbrechen

# The menu item that runs the toggle hidden chars command.
review-label-toggle-hidden-chars = Verborgene Zeichen zeigen

# The menu item that runs the toggle file mode command.
review-label-toggle-file-mode = Ganze Datei zeigen

# The menu item that runs the toggle markdown source command.
review-label-toggle-markdown-source = Markdown-Quelltext zeigen

# The menu item that runs the toggle viewed command.
review-label-toggle-viewed = Als gesehen markieren

# The menu item that runs the next change command.
review-label-next-change = Nächste Änderung

# The menu item that runs the previous change command.
review-label-previous-change = Vorherige Änderung
review-label-next-file = Nächste geänderte Datei
review-label-previous-file = Vorherige geänderte Datei

# The menu item that runs the add comment command.
review-label-add-comment = Kommentar hinzufügen

# The menu item that runs the submit comment command.
review-label-submit-comment = Kommentar senden

# The menu item that runs the open diff command.
review-label-open-diff = Diff öffnen

# The menu item that runs the open file command.
review-label-open-file = Datei öffnen

# The menu item that runs the attach to chat command.
review-label-attach-to-chat = An Chat anhängen

# The menu item that runs the attach diff to chat command.
review-label-attach-diff-to-chat = Diff an Chat anhängen

# The menu item that runs the discard file command.
review-label-discard-file = Änderungen verwerfen…

# The menu item that runs the copy path command.
review-label-copy-path = Pfad kopieren

# The menu item that runs the add comment to chat command.
review-label-add-comment-to-chat = Zum Chat hinzufügen

# The menu item that runs the resolve comment command.
review-label-resolve-comment = Lösen

# The menu item that runs the reply to comment command.
review-label-reply-to-comment = Antworten

# The menu item that runs the delete comment command.
review-label-delete-comment = Kommentar löschen
# The menu item that runs the open on forge command. It is in the app's menus,
# where no Project is chosen, so it names no forge.
review-label-open-on-forge = Auf der Forge öffnen

# Why a review command is disabled: the branch has no pull request.
review-reason-no-pull-request = Dieser Branch hat noch keinen Pull- oder Merge-Request.

# Why a review command is disabled: the branch already has an open pull request.
review-reason-pull-request-open = Der Branch hat schon einen offenen Pull- oder Merge-Request.

# Why a review command is disabled: the pull request isn't a draft.
review-reason-not-draft = Der Pull- oder Merge-Request ist kein Entwurf.

# Why a review command is disabled: the pull request is a draft.
review-reason-draft = Der Pull- oder Merge-Request ist ein Entwurf. Markieren Sie ihn zuerst als bereit.

# Why a review command is disabled: the pull request is merged or closed.
review-reason-not-open = Der Pull- oder Merge-Request ist gemergt oder geschlossen.

# Why a review command is disabled: no check is failing.
review-reason-no-failing-checks = Kein Check schlägt fehl.

# Why a review command is disabled: the Workspace has no changes.
review-reason-no-changes = Dieser Workspace hat keine Änderungen.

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
review-ago-just-now = gerade eben

# How long ago something happened, in minutes. Keep it short.
review-ago-minutes = vor { $count } Min.

# How long ago something happened, in hours. Keep it short.
review-ago-hours = vor { $count } Std.

# How long ago something happened: between one and two days.
review-ago-yesterday = gestern

# How long ago something happened, in days.
review-ago-days = { $count ->
    [one] vor { $count } Tag
   *[other] vor { $count } Tagen
}

# A toast: a path was refused. $why is the reason, one of the review-path-* messages.
review-failure-invalid-path = Ungültiger Pfad: { $why }.

# A toast: the path is not a file. $path is the path.
review-failure-not-a-file = { $path } ist keine Datei.

# A toast: the path is not a folder. $path is the path.
review-failure-not-a-directory = { $path } ist kein Ordner.

# A toast: a file couldn't be read. $path is the path.
review-failure-file-unreadable = Ensemblr konnte { $path } nicht lesen.

# A toast: the file changed under the open view.
review-failure-text-gone = Diese Datei hat sich geändert. Öffnen Sie sie erneut.

# A toast: the commit isn't on this branch.
review-failure-unknown-commit = Dieser Commit liegt nicht auf diesem Branch.

# A toast: the comment no longer exists.
review-failure-unknown-comment = Dieser Kommentar ist weg.

# A toast: the todo no longer exists.
review-failure-unknown-todo = Diese Aufgabe ist weg.

# A toast: a comment with no text was submitted.
review-failure-empty-body = Schreiben Sie zuerst etwas.

# A toast: a comment is too long. $max is the limit in characters.
review-failure-body-too-long = Höchstens { $max } Zeichen.

# A toast: too many comments at once. $max is the limit.
review-failure-too-many-comments = Fügen Sie höchstens { $max } Kommentare auf einmal hinzu.

# A toast: a comment's line is no longer in the file.
review-failure-line-out-of-range = Diese Zeile gibt es in der Datei nicht mehr.

# A toast: the files changed between the preview and the discard.
review-failure-discard-stale = Die Dateien haben sich seit der Vorschau geändert. Prüfen Sie erneut, was verworfen wird.

# A toast: the remote isn't GitHub.
review-failure-not-github = Ensemblr kann dieses Remote nicht zuordnen. Verwende einen bekannten Host oder setze dieses Repository als gh-Standard.

# A notice: GitHub's CLI isn't signed in. A command to run sits beside it.
review-failure-gh-not-authenticated = { $forge ->
    [gitlab] Die GitLab CLI ist bei { $host } nicht angemeldet. Führen Sie dies in einem Terminal aus und versuchen Sie es erneut.
   *[other] Die GitHub CLI ist nicht angemeldet. Führen Sie dies in einem Terminal aus und versuchen Sie es erneut.
}

# A toast: GitHub is limiting requests.
review-failure-gh-rate-limited = { $forge ->
    [gitlab] GitLab begrenzt die Anfragen. Ensemblr versucht es in Kürze erneut.
   *[other] GitHub begrenzt die Anfragen. Ensemblr versucht es in Kürze erneut.
}

# A toast: the branch has no pull request.
review-failure-no-pull-request = { $forge ->
    [gitlab] Dieser Branch hat noch keinen Merge-Request.
   *[other] Dieser Branch hat noch keinen Pull Request.
}

# A toast: the pull request is a draft.
review-failure-pull-request-is-draft = { $forge ->
    [gitlab] Der Merge-Request ist ein Entwurf. Markieren Sie ihn zuerst als bereit.
   *[other] Der Pull Request ist ein Entwurf. Markieren Sie ihn zuerst als bereit.
}

# A toast: the pull request isn't open.
review-failure-pull-request-not-open = { $forge ->
    [gitlab] Der Merge-Request ist nicht offen.
   *[other] Der Pull Request ist nicht offen.
}

# A toast: new commits arrived after the merge summary was made.
review-failure-head-moved = Seit der Zusammenfassung kamen neue Commits, daher wurde nichts gemergt. Sehen Sie noch einmal nach.

# A toast: checks are failing or still running.
review-failure-checks-block-merge = { $forge ->
    [gitlab] Checks schlagen fehl oder laufen noch.
   *[other] Checks schlagen fehl oder laufen noch. Mergen Sie nur trotzdem, wenn Sie es wirklich wollen.
}

# A toast: the pull request conflicts with its base.
review-failure-merge-conflicts = { $forge ->
    [gitlab] Der Merge-Request hat Konflikte mit seinem Ziel. Lösen Sie die Konflikte zuerst.
   *[other] Der Pull Request hat Konflikte mit seiner Basis. Lösen Sie die Konflikte zuerst.
}

# A toast: the branch has no upstream.
review-failure-no-upstream = Der Branch hat keinen Upstream. Aktivieren Sie das Setzen beim Pushen oder legen Sie einen fest.

# A toast: there is nothing to push.
review-failure-nothing-to-push = Es gibt nichts Neues zu pushen.

# A toast: a git command failed.
review-failure-git = Git ist fehlgeschlagen. Das Log von Ensemblr nennt den Grund.

# A toast: GitHub's CLI failed.
review-failure-gh = Die GitHub CLI ist fehlgeschlagen. Das Log von Ensemblr nennt den Grund.
# A toast: GitLab's CLI isn't installed or won't start.
review-failure-glab-unavailable = Die GitLab-CLI glab ist nicht installiert oder startet nicht.
# A toast: GitLab's CLI failed.
review-failure-glab = Die GitLab-CLI ist fehlgeschlagen. Das Log von Ensemblr nennt den Grund.

# Why a path was refused, after "That path won't do:": it is empty.
review-path-empty = er ist leer

# Why a path was refused: it starts at the root.
review-path-absolute = er beginnt an der Wurzel

# Why a path was refused: it contains . or .. segments.
review-path-relative = er enthält . oder ..

# Why a path was refused: it reaches into the .git folder.
review-path-git-dir = er reicht in .git hinein

# Why a path was refused: a part of it starts with a dash.
review-path-dash = ein Teil beginnt mit -

# Why a path was refused: it has a backslash or a NUL character.
review-path-character = er enthält einen Backslash oder ein NUL

# Why a path was refused: it is too long.
review-path-too-long = er ist zu lang

# Why GitHub refused a merge: the branch rules.
review-merge-refused-policy = { $forge ->
    [gitlab] Die Merge-Regeln von GitLab haben den Merge abgelehnt.
   *[other] Die Branch-Regeln von GitHub haben den Merge abgelehnt.
}

# Why GitHub refused a merge: the account's permissions.
review-merge-refused-permissions = { $forge ->
    [gitlab] Ihr GitLab-Konto darf diesen Merge-Request nicht mergen.
   *[other] Ihr GitHub-Konto darf diesen Pull Request nicht mergen.
}

# Why GitHub refused a merge: the merge queue.
review-merge-refused-queue = { $forge ->
    [gitlab] Der Merge-Train hat den Merge-Request abgelehnt.
   *[other] Die Merge-Warteschlange hat den Pull Request abgelehnt.
}

# Why GitHub refused a merge: no known reason.
review-merge-refused-other = { $forge ->
    [gitlab] GitLab hat den Merge abgelehnt. Das Log von Ensemblr nennt den Grund.
   *[other] GitHub hat den Merge abgelehnt. Das Log von Ensemblr nennt den Grund.
}

# Why the remote refused a push: it has commits this branch hasn't.
review-push-rejected-non-fast-forward = Das Remote hat Commits, die dieser Branch nicht hat. Pullen oder rebasen Sie zuerst.

# Why the remote refused a push: a hook.
review-push-rejected-hook = Ein Hook auf dem Remote hat den Push abgelehnt.

# Why the remote refused a push: credentials.
review-push-rejected-auth = Das Remote hat Ihre Zugangsdaten nicht akzeptiert.

# Why the remote refused a push: the branch is protected.
review-push-rejected-protected = Der Branch ist auf dem Remote geschützt.

# Why the remote refused a push: no known reason.
review-push-rejected-other = Das Remote hat den Push abgelehnt. Das Log von Ensemblr nennt den Grund.
