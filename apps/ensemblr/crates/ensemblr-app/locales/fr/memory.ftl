## Settings, Memory: what agents remember (ADR 0318).

# Over the list in Settings, Memory, while the Shared memory switch is off.
memory-off = La mémoire partagée est désactivée. Les agents gardent la leur et ne lisent ni ne modifient ce qui est listé ici.

# Button that adds a memory.
memory-add = Ajouter

# Title of the dialog that adds a memory.
memory-add-title = Ajouter un souvenir

# Title of the dialog that edits a memory.
memory-edit-title = Modifier le souvenir

# Button that saves the dialog.
memory-save = Enregistrer

# Label of the field with a short name of the memory.
memory-name = Nom

# Label of the picker of the kind of memory.
# Same as English.
memory-type = Type

# Label of the field with one line about the memory.
# Same as English.
memory-description = Description

# Label of the field with the memory’s full text.
memory-text = Texte

# Label of the picker of where a memory applies.
memory-place = S’applique à

# A group title and a choice: memories that every repository gets.
memory-all = Tous les dépôts

# Shown before the list arrives.
memory-loading = Chargement…

# Group title when the repository’s Project was removed.
memory-removed-project = Projet retiré

# Menu item that opens the edit dialog.
memory-edit = Modifier

# Menu item and button that moves memories elsewhere.
memory-move = Déplacer vers…

# Menu item and button that deletes a memory.
memory-delete = Supprimer

# Title of the question before a memory is deleted.
memory-delete-title = Supprimer ce souvenir ?

# Button that moves the memories.
memory-move-button = Déplacer

# What a picker shows before a place is chosen.
memory-choose = Choisir…

# A type of memory: about the user.
memory-kind-user = À propos de vous

# A type of memory: how to work, from a correction.
memory-kind-feedback = Retour

# A type of memory: about the work in a repository.
memory-kind-project = Projet

# A type of memory: where to look something up.
memory-kind-reference = Référence

# A row’s second line: $kind is the type, $by who saved it.
memory-row-line = { $kind } · { $by }

# What a screen reader calls a row’s menu button. $name is the memory’s name.
memory-actions-for = Actions pour { $name }

# Title of the Move dialog. $count is how many memories move.
memory-move-title = { $count ->
    [one] Déplacer le souvenir
   *[other] Déplacer { $count } souvenirs
}

# Why a change failed.
memory-failure-gone = Ce souvenir a été supprimé ou déplacé.

# Why a save failed.
memory-failure-name = Un nom tient sur une ligne de 255 caractères au plus.

# Why a save failed.
memory-failure-description = Une description tient sur une ligne de 1 000 caractères au plus.

# Why a save failed.
memory-failure-text = Le texte ne peut pas être vide ni dépasser 16 Ko.

# Why a save failed.
memory-failure-secret = Cela semble contenir un secret ou un jeton. Retirez-le, puis enregistrez à nouveau.

# Shown in place of the list when nothing is remembered for all repositories.
memory-empty-all = Rien n’est encore mémorisé pour tous les dépôts. Les agents enregistrent ici quand vous les corrigez ou énoncez une règle durable.

# Shown in place of the list when nothing is remembered about this repository.
memory-empty-repository = Rien n’est encore mémorisé sur ce dépôt.

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = Non triés

# Under the Unsorted title.
memory-unsorted-line = Les agents les trouvent en cherchant : les trier est facultatif.

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = { $count ->
    [one] { $count } souvenir
   *[other] { $count } souvenirs
}

# What follows deleting a memory.
memory-delete-line = Les agents ne le liront plus.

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
