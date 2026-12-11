## Copying settings and sign-ins between Environments, and Open in over SSH.

# Title of the "Copy settings to…" dialog.
copy-settings-title = Copier les réglages
# What copying settings does. $from is the computer the settings come from.
copy-settings-body = Vos réglages sur { $from } sont écrits sur l'ordinateur que vous choisissez. Les réglages de cet ordinateur que vous n'avez pas définis ici restent tels quels.
# The destination picker's label.
copy-copy-to = Copier vers
# Shown while the plan of what to copy loads.
copy-planning = Comptage des réglages…
# What would be written. $count is the number of settings, $to the destination computer.
copy-will-write = { $count ->
    [0] Rien à copier : aucun de vos réglages ne peut être copié vers { $to }.
    [one] { $count } réglage sera écrit sur { $to }.
   *[other] { $count } réglages seront écrits sur { $to }.
}
# What stays behind. $shown is a comma-separated list of up to five setting keys, $more how many further keys are not listed.
copy-left-out = Exclus car ils appartiennent à un seul ordinateur : { $shown }{ $more ->
    [0] {""}
   *[other] {" "}et { $more } autres
}.
# The dialog's confirm button once the count is known.
copy-settings-ok = { $count ->
    [one] Copier { $count } réglage
   *[other] Copier { $count } réglages
}
# The dialog's confirm button before the count is known.
copy-settings-ok-plain = Copier les réglages
# The confirm button while the copy runs.
copy-copying = Copie…
# The toast after settings were copied. $count is the number of settings, $to the destination computer.
copy-settings-copied = { $count ->
    [one] { $count } réglage copié vers { $to }.
   *[other] { $count } réglages copiés vers { $to }.
}
# The cancel button.
copy-cancel = Annuler
# Shown when the plan of settings to copy couldn't be read.
copy-plan-failed = Impossible de lire les réglages à copier.

# Title of the "Copy sign-in to…" dialog.
copy-sign-in-title = Copier la connexion
# What copying a sign-in does. $from is the computer the sign-in comes from.
copy-sign-in-body = Choisissez une connexion sur { $from } et l'ordinateur de destination.
# The sign-in picker's label.
copy-what = Connexion
# Note under the GitHub row.
copy-github-note = Copie le jeton que gh affiche pour github.com, qui peut être un GH_TOKEN défini pour Ensemblr là-bas. Il n'est jamais enregistré sur cet ordinateur.
# Note under the GitLab row.
copy-gitlab-note = Copie le jeton que glab utilise pour l'hôte ci-dessous, qui peut être un GITLAB_TOKEN défini pour Ensemblr là-bas. Il n'est jamais enregistré sur cet ordinateur.
# Second note under the GitLab row: browser sign-ins give the other computer no refresh token.
copy-gitlab-oauth-note = Si glab s'est connecté par le navigateur, ce jeton expire en quelques heures sur l'autre ordinateur, qui ne reçoit pas de jeton d'actualisation. Connectez-vous-y avec glab auth login pour le conserver.
# Third note under the GitLab row: a variable on the other computer wins over the copied token.
copy-gitlab-environment-note = Un GITLAB_TOKEN dans l'environnement de l'autre ordinateur l'emporte sur le jeton copié.
# The GitLab host field's label. The field starts as gitlab.com.
copy-gitlab-host = Hôte GitLab
# Shown under the GitLab host field when it holds no host.
copy-gitlab-host-missing = Saisissez un hôte GitLab, par exemple gitlab.com.
# The GitLab sign-in's name in the toast. $host is the host.
# Same as English.
copy-gitlab-named = GitLab ({ $host })
# Note under the Linear row.
copy-linear-note = Linear connecte chaque ordinateur séparément : votre navigateur s'ouvre ici et l'autre ordinateur obtient son propre accès. Les jetons ne sont jamais copiés.
# An Infisical row. $label names the Infisical sign-in.
copy-infisical = Infisical : { $label }
# Note under an Infisical row.
copy-infisical-note = Copie l'identifiant client et le secret de la Machine Identity. Le secret passe une seule fois par cette app et n'y est jamais enregistré.
# Warning shown when the destination keeps secrets in a file. $to is the destination computer.
copy-file-store = { $to } garde les secrets dans un fichier, et non dans un trousseau, faute d'en avoir un. Quiconque peut lire les fichiers de cet utilisateur peut lire cette connexion.
# The sign-in dialog's confirm button.
copy-sign-in-ok = Copier la connexion
# The toast after a sign-in was copied. $what names the sign-in, $to the destination computer.
copy-sign-in-copied = Connexion { $what } copiée vers { $to }.
# The toast after Linear's own sign-in finished on the other computer. $to is that computer.
copy-linear-connected = Linear est connecté sur { $to }.
# Shown while the user finishes signing in in their browser.
copy-waiting-browser = En attente que vous terminiez dans votre navigateur…
# Shown when there is no sign-in to copy.
copy-no-sign-ins = Rien à copier.

# The Open in menu's note for a Workspace on another computer.
copy-remote-note = S'ouvre via SSH avec votre propre configuration SSH.
