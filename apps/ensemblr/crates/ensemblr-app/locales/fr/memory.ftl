## Settings, Memory: what agents remember (ADR 0318).

# Label of the Shared memory switch.
memory-switch = Mémoire partagée

# Under that label: what the switch does.
memory-switch-line = Claude Code, Codex et Pi partagent une seule mémoire dans toute votre flotte. Si vous la désactivez, chacun reprend la sienne.

# Under the switch while it is off.
memory-restart = Les conversations déjà en cours continuent de l’utiliser jusqu’à leur redémarrage.

# On a repository’s page while the switch is off.
memory-off = La mémoire partagée est désactivée.

# In place of an empty list under All repositories while the switch is off.
memory-nothing = Rien pour l’instant.

# Button that adds a memory.
memory-add = Ajouter

# Title of the dialog that adds a memory.
memory-add-title = Ajouter un souvenir

# Title of the dialog that edits a memory.
memory-edit-title = Modifier le souvenir

# Button that saves the dialog.
memory-save = Enregistrer

# Label of the field with one line that says what to remember.
memory-summary = Résumé

# What the empty Summary field shows.
memory-summary-hint = Que doivent retenir les agents ?

# Label of the field with the memory’s full text.
memory-details = Détails (facultatif)

# What the empty Details field shows.
memory-details-hint = Que doivent savoir d’autre les agents ?

# Label of the picker of where a memory applies.
memory-place = S’applique à

# A group title and a choice: memories that every repository gets.
memory-all = Tous les dépôts

# The choice and the timeline word for the repository at hand.
memory-this-repository = Ce dépôt

# On a repository’s page while no repository is picked.
memory-no-repository = Aucun dépôt n’est sélectionné.

# Shown before the list arrives.
memory-loading = Chargement…

# Menu item that opens the edit dialog.
memory-edit = Modifier

# Menu item and button that moves memories elsewhere.
memory-move = Déplacer vers…

# Menu item and button that deletes a memory.
memory-delete = Supprimer

# Title of the question before a memory is deleted.
memory-delete-title = Supprimer ce souvenir ?

# What a screen reader calls a row’s menu button. $name is the memory’s summary.
memory-actions-for = Actions pour { $name }

# Why a change failed.
memory-failure-gone = Ce souvenir a été supprimé ou déplacé.

# Why a save failed.
memory-failure-description = Le résumé tient sur une ligne de 1 000 caractères au plus.

# Why a save failed.
memory-failure-text = Les détails ne peuvent pas dépasser 16 Ko.

# Why a save failed.
memory-failure-secret = Cela semble contenir un secret ou un jeton. Retirez-le, puis enregistrez à nouveau.

# Shown in place of the list when nothing is remembered there.
memory-empty = Rien pour l’instant. Les agents enregistrent ici quand vous les corrigez ou énoncez une règle durable.

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = Non triés

# Under the Unsorted title: where these came from, and that sorting them is optional.
memory-unsorted-line = Issus d’anciens dossiers de Claude Code qui ne correspondent à aucun dépôt. Les agents les trouvent en cherchant : vous pouvez les laisser ici.

# The same line while the Shared memory switch is off.
memory-unsorted-line-off = Issus d’anciens dossiers de Claude Code qui ne correspondent à aucun dépôt.

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = { $count ->
    [one] { $count } souvenir
   *[other] { $count } souvenirs
}

# Who saved a row and when: $who is a product name such as Claude Code, or memory-you; $when such as "2 days ago".
memory-by = { $who }, { $when }

# The user, as the one who saved a memory.
memory-you = Vous

# Who saved a row that was brought in from a Harness’s own memory files.
memory-imported = Importé

# Shown when the daemon that keeps the memories doesn’t answer.
memory-unanswered = Le démon d’Ensemblr ne répond pas : impossible de lire ou de modifier les souvenirs.

# What a screen reader calls a group’s Move to… button. $folder is its name.
memory-move-folder = Déplacer tout { $folder }
