## Words for moving a Workspace to another Environment (phase 19, part C4): the dialog, the progress on a row or card, History's moved-away row, the banner of a Move that waits, and what each refusal says.

# The menu's and palette's label.
moving-move-to = Déplacer vers…
# The dialog's title.
moving-title = Déplacer { $workspace }
# What a Move does, under the title.
moving-body = Les fichiers, les commits non poussés et les sessions suivent. Cette copie est archivée ici une fois qu'ils sont arrivés.
# Above the list of Environments.
moving-move-target = Déplacer vers
# A greyed row's second line.
moving-unreachable = Injoignable pour le moment
# While the check runs.
moving-checking = Vérification auprès de { $machine } et de cet ordinateur de ce qui peut être déplacé…
# The check itself failed.
moving-check-failed = Impossible de vérifier cet espace de travail.
# What stays behind.
moving-stays = Les terminaux ouverts se ferment. Les fichiers ignorés par git ne suivent pas et sont supprimés sur cet ordinateur, sauf .context, qui suit, et ceux que couvre « Fichiers à copier », que l'archive conserve ici.
# The confirm button.
moving-confirm = Déplacer vers { $machine }
# The confirm button before a target is checked.
moving-confirm-plain = Déplacer
# Over a list of what is running.
moving-busy-title = Attendez d'abord la fin de ces tâches :
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-turn = Un tour est en cours dans { $session }.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-queued = { $count ->
        [one] { $count } message attend dans { $session }.
       *[other] { $count } messages attendent dans { $session }.
    }
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-run-script = Le script { $name } est en cours d'exécution.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it. Case: setup.
moving-busy-setup = Le script d'installation est en cours d'exécution.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-job = { $label } attend dans la file de calcul.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-signed-in = { $name } n'est pas connecté sur { $machine } : ses sessions ne peuvent pas encore y continuer.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-installed = { $name } n'est pas installé sur { $machine } : ses sessions ne peuvent pas encore y continuer.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-no-models = { $name } n'a aucun modèle utilisable sur { $machine } : ses sessions ne peuvent pas encore y continuer.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-unsupported = { $name } ne fonctionne pas sur { $machine } : ses sessions ne peuvent pas encore y continuer.
# How much moves.
moving-size = Environ { $size } seront déplacés.
# The Move is over what one carries, and what is largest.
# Same as English.
moving-too-large-part = { $name } ({ $size })
# The Move is over what one carries, and what is largest.
moving-too-large = Cet espace de travail fait { $size }, ce qui dépasse la limite de { $limit } par déplacement.
# The Move is over what one carries, and what is largest.
moving-too-large-parts = Cet espace de travail fait { $size }, ce qui dépasse la limite de { $limit } par déplacement. Éléments les plus volumineux : { $parts }. Nettoyez-les et réessayez.
# The Project has no remote.
moving-no-remote = Ce projet n'a pas de dépôt distant : il ne peut pas être cloné sur { $machine }.
# A Move's step, on a row or card, after "Moving to {machine}".
moving-checking-step = Vérification
# Cloning the Project there.
moving-cloning-step = Clonage du projet
# Writing the package.
moving-packing-step = Empaquetage
# Unpacking on the target.
moving-unpacking-step = Décompression
# The commit point.
moving-finishing-step = Archivage ici
# The last step.
moving-committing-step = Mise en service
# Sending, with a percentage.
moving-sending-step = Envoi { $percent } %
# A row's and card's progress line.
moving-moving-to = Déplacement vers { $machine } · { $step }
# A sidebar row's shorter line: the step is in its tooltip.
moving-moving-short = Déplacement vers { $machine }…
# The Cancel icon's tooltip.
moving-cancel-tip = Annuler le déplacement
# History's line on the copy a Move left.
moving-moved-to = Déplacé vers { $machine }
# What Restore asks of a moved-away copy.
moving-restore-ask = { $workspace } se trouve maintenant sur { $machine }. Restaurer aussi cette copie ?
# The question's confirm button.
moving-restore-anyway = Restaurer cette copie
# A Move that archived here and waits for the target.
moving-waiting = En attente de { $machine } pour terminer le déplacement
# The banner's button.
moving-retry = Réessayer
# History's short line for a Move that waits on its target; the machine is in its tip.
moving-waiting-short = Déplacement en attente
# A finished arrival's toast.
moving-finished = Le déplacement de { $workspace } vers { $machine } est terminé
# A Move that came through.
moving-moved = { $workspace } a été déplacé vers { $machine }
# A Move the user cancelled.
moving-cancelled = Déplacement de { $workspace } arrêté. Il est toujours ici, tel quel.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-moving = { $workspace } est déjà en cours de déplacement.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-not-live = { $workspace } n'est pas actif : il ne peut pas être déplacé.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-same-environment = { $workspace } est déjà sur { $machine }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-disk-full = { $machine } a besoin de { $needed } libres pour ce déplacement et n'en a que { $free }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-already-here = { $workspace } est déjà actif sur { $machine }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-diverged = { $branch } sur { $machine } contient des commits que cet espace de travail n'a pas. Rien n'a été déplacé.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-checked-out = { $branch } est extraite dans { $display } sur { $machine }. Rien n'a été déplacé.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-base-missing = { $machine } n'a pas pu récupérer un commit sur lequel repose cet espace de travail. Rien n'a été déplacé. Vérifiez que { $machine } peut joindre le dépôt distant du projet et que le commit y est toujours, puis réessayez.
# What a refusal says, for the dialog's alert and the failure toast. Case: expired.
moving-refused-expired = Le déplacement a pris trop de temps et a été abandonné. Rien n'a été déplacé.
# What a refusal says, for the dialog's alert and the failure toast. Case: hash-mismatch.
moving-refused-hash-mismatch = Les fichiers ont changé pendant le transfert. Rien n'a été déplacé ; réessayez.
# What a refusal says, for the dialog's alert and the failure toast. Case: out-of-order-unknown-committed.
moving-refused-out-of-order-unknown-committed = Les deux ordinateurs ne sont pas d'accord sur le déplacement. Rien n'a été déplacé ; réessayez.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-names-collide = { $machine } ne peut pas distinguer { $first } de { $second }. Rien n'a été déplacé. Renommez l'un des deux fichiers, puis réessayez.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-has-child-worktrees = { $workspace } a des worktree enfants. Fusionnez-les en retour ou abandonnez-les, puis déplacez-le.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-failed = Le déplacement a échoué : { $reason }. Rien n'a été déplacé.

# What a busy Workspace names when the Session has no name: used in the lines that say where a turn runs or messages wait.
moving-busy-a-session = une session

# What a Move's check says for a destination whose name isn't known yet, inside a sentence.
moving-the-target = la destination
