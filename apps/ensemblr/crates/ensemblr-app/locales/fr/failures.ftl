## What each daemon failure code says to the user, in a toast or beside the
## control that failed. One message per code.

# What a code a group doesn't expect says; it never shows while the codes are sorted right.
failures-any = Le daemon d'Ensemblr a refusé cette opération.

# Toast: the connection to Ensemblr's own daemon dropped.
failures-lost-daemon = Ensemblr a perdu son daemon. Il se reconnecte ; réessayez dans un instant.
# Toast: a request to another computer could not be routed. "Its entry in the sidebar" is that computer's row.
failures-unroutable = Ensemblr n'a pas pu joindre cet ordinateur. Son entrée dans la barre latérale en donne la raison.
# Toast: the running daemon's version differs from the app's.
failures-incompatible = Le daemon en cours d'exécution est d'une autre version. Quittez Ensemblr et arrêtez le daemon pour que le bon démarre.
# Toast: an agent's process started Ensemblr, which turns it away from the daemon's socket.
failures-agent-process = Un agent a lancé Ensemblr. Les agents accèdent à Ensemblr par ses outils de contrôle, pas par son socket.
# Toast: the daemon could not be started.
failures-daemon-start = Ensemblr n'a pas pu démarrer son daemon. Son journal en donne la raison.

# Toast: the Harness refused a request.
failures-refused = Le harnais a refusé la requête.
failures-command-unavailable = Le harnais n’a pas chargé la commande { $command } d’Ensemblr dans cette session, le message n’a donc pas été envoyé.
# Toast: a background run's output was cleaned up.
failures-background-run-gone = La sortie de cette exécution n'est plus disponible.
# Toast: clearing a Goal needs the turn to stop first, and it did not in time.
failures-goal-clear-timed-out = Le tour interrompu ne s'est pas terminé à temps pour effacer l'objectif.

# Toast: why a read of a file on another computer was refused.
failures-blob-not-found = Ce fichier n'existe plus.
failures-blob-outside-reach = Ensemblr ne peut pas ouvrir ce fichier.
failures-blob-changed = Ce fichier a changé pendant sa lecture. Réessayez.
failures-blob-too-large = Ce fichier est trop volumineux pour être ouvert ici.

# Toast: why an upload to another computer was refused. $max is the limit in megabytes.
failures-upload-too-large = Ce fichier dépasse les { $max } Mo qu'une pièce jointe peut contenir.
failures-upload-unknown = Cet envoi n'existe plus. Joignez à nouveau le fichier.
failures-upload-garbled = Le fichier n'est pas arrivé intact. Essayez de le joindre à nouveau.
failures-upload-disk = L'autre ordinateur n'a pas pu enregistrer le fichier.

# Toast: why a folder on another computer couldn't be listed.
failures-folder-not-found = Ce dossier n'existe pas.
failures-folder-not-a-folder = Ce n'est pas un dossier.
failures-folder-denied = Ensemblr ne peut pas lire ce dossier.

# Why the one-time move from Ensemblr 0.2 was refused.
failures-cutover-wrong-channel = Seule une copie installée d’Ensemblr peut effectuer cette opération.
failures-cutover-legacy-running = Quittez Ensemblr 0.2, puis relancez la vérification.
failures-cutover-stale-plan = Les fichiers d’Ensemblr 0.2 ont changé depuis la vérification. Vérifiez-les à nouveau avant d’appliquer le plan.
failures-cutover-unsafe-source = Le chemin du dossier d’Ensemblr 0.2 présente un risque. Choisissez un autre dossier.
failures-cutover-scan = Ensemblr n'a pas pu vérifier l'installation 0.2. Le journal de son daemon en donne la raison.
failures-cutover-apply = Ensemblr n’a pas pu terminer l’ajout. Les fichiers de la version 0.2 restent en place. Le journal du démon contient plus de détails.

# Toast: a request the daemon couldn't take.
failures-request-invalid = Le daemon d'Ensemblr n'a pas accepté cette requête. Mettez à jour l'app et le daemon ensemble.
failures-internal = Un problème est survenu dans le daemon. Son journal dit lequel.
failures-unknown-project = Ce projet n'existe plus.
failures-unknown-workspace = Cet espace de travail n'existe plus.
failures-workspace-busy = Cet espace de travail est occupé par autre chose. Réessayez une fois terminé.
failures-no-live-workspace = Cet espace de travail n'a pas de worktree.
failures-already-archived = Cet espace de travail est déjà archivé.
failures-not-archived = Cet espace de travail n'est pas archivé.
failures-not-merged = La pull request ou demande de fusion de cet espace de travail n'a pas été fusionnée, il n'y a donc rien à poursuivre.
# Toast: $files names up to three files, then how many more.
failures-uncommitted-overwrite = Poursuivre écraserait des modifications non commitées dans { $files }. Commitez-les ou abandonnez-les, puis poursuivez à nouveau.
failures-capture-failed = Le travail de l'espace de travail n'a pas pu être conservé, rien n'a donc été supprimé.
failures-project-has-locked-workspaces = Le projet contient encore des espaces de travail archivés et verrouillés ({ $count }).
failures-workspace-locked = Cet espace de travail archivé est verrouillé.
failures-project-has-workspaces = { $count ->
    [one] Le projet a encore { $count } espace de travail actif.
   *[other] Le projet a encore { $count } espaces de travail actifs.
}

# Part of a sentence naming changed files, when none are known.
failures-files-none = certains fichiers
# Two or three files: $first is the comma-joined leading files, $last the final one.
failures-files-and = { $first } et { $last }
# More files than are named: $shown is the comma-joined files, $rest how many more.
failures-files-more = { $shown } et { $rest } de plus

# Toast: a place on disk that doesn't suit. $path is a path.
failures-not-a-repository = { $path } n'est pas un dépôt git.
failures-not-repository-root = Ouvrez plutôt la racine du checkout : { $root }.
failures-path-exists = { $path } existe déjà.
failures-settings-unparseable = { $path } n'est pas analysable.
failures-forbidden-place = { $path } appartient à Ensemblr 0.2 ou à Concierge.
# Toast: git, GitHub, branches and names.
# $forge is the forge whose CLI failed: github, gitlab or other.
failures-forge-cli-unavailable = { $forge ->
    [gitlab] La CLI GitLab, glab, n'est pas installée ou n'est pas connectée.
   *[other] La CLI GitHub, gh, n'est pas installée ou n'est pas connectée.
}
# $forge is the forge whose CLI failed: github, gitlab or other.
failures-forge-cli-failed = { $forge ->
    [gitlab] La CLI GitLab a échoué. Exécutez glab auth status pour voir pourquoi.
   *[other] La CLI GitHub a échoué. Exécutez gh auth status pour voir pourquoi.
}

# Toast: git, GitHub, branches and names.
failures-git-failed = git a échoué. Le journal du daemon contient sa sortie.
failures-branch-not-found = La branche { $branch } n'existe pas.
failures-branch-checked-out-workspace = { $branch } est extraite dans un autre espace de travail.
failures-branch-checked-out-root = { $branch } est extraite dans le dossier du projet lui-même. Basculez ce dossier sur une autre branche, ou créez-en une nouvelle à partir de celle-ci.
failures-branch-checked-out-elsewhere = { $branch } est extraite dans { $path }. Basculez ce dossier sur une autre branche ou supprimez le worktree, ou créez-en une nouvelle à partir de celle-ci.
failures-branch-exists = Une branche { $branch } existe déjà.
failures-branch-pinned = { $branch } n'a pas été créée par cet espace de travail, elle garde donc son nom.
failures-invalid-branch-name = { $branch } n'est pas un nom de branche valide.
failures-base-branch-missing = Le projet n'a pas de branche de base de départ.
failures-pull-request-not-found = La pull request ou demande de fusion n° { $number } n'existe pas.
failures-fork-asks = Cette demande vient d’un dépôt qui n’est pas le vôtre. Ensemblr demande avant d’exécuter son code.
failures-issue-not-found = Le ticket n° { $number } n'existe pas.
failures-issue-not-open = Le ticket n° { $number } n'est plus ouvert et non attribué dans ce dépôt.
failures-not-nameable = Vous avez nommé cet espace de travail, les agents laissent donc son nom tranquille.

# Toast: why a name was refused.
failures-name-empty = Un nom ne peut pas être vide.
failures-name-too-long = Ce nom est trop long : 64 caractères au maximum.
failures-name-leading-dot = Un nom ne peut pas commencer par un point.
failures-name-disallowed = Utilisez des lettres, des chiffres, des espaces, des points, des tirets et des tirets bas dans un nom.

# Toast: agents and their chats.
failures-chat-closed = Cette discussion est fermée.
# $model is a model name.
failures-unknown-model = Aucun agent n'exécute le modèle { $model }.
# $harness is a Harness's name.
failures-harness-unavailable = { $harness } n'est pas disponible.
failures-chat-not-running = Cette discussion n'est pas en cours d'exécution.
failures-model-on-other-harness = { $model } s'exécute sur { $harness }.
failures-branch-unsupported = { $harness } ne peut pas créer de branche d'une discussion.
failures-branch-point-missing = Il n'y a aucun prompt à cet endroit pour créer une branche.
failures-harness-timed-out = { $harness } n'a pas répondu à temps. Réessayez.
failures-no-reset-waiting = L'heure de réinitialisation de cette limite de débit est inconnue.
failures-update-in-progress = Ensemblr installe une mise à jour. Réessayez d’envoyer le message dans un instant.
failures-turn-running = Attendez que l'agent termine son tour.
failures-unknown-prompt = Il a déjà été répondu à cette question.
failures-invalid-reply = Ces réponses ne correspondent pas aux questions.

# The composer's strip when a Harness refused a change to a Session setting, with the value asked for.
failures-change-refused-value = { $harness } n'a pas pris en compte le { $setting ->
    [model] modèle
   *[thinking] niveau de réflexion
} { $value }.
# The same, when the value isn't known.
failures-change-refused = { $harness } n'a pas pris en compte ce changement de { $setting ->
    [model] modèle
   *[thinking] niveau de réflexion
}.

failures-move-moving = Ce Workspace est en cours de déplacement.
failures-move-refused = Impossible de déplacer le Workspace.
failures-fleet-not-joined = Cet ordinateur ne fait partie d’aucune Fleet.
failures-fleet-keyring = Le trousseau de cet ordinateur ne peut pas conserver sa clé de Fleet.
failures-fleet-unknown-member = La Fleet ne compte aucun membre de ce type.
