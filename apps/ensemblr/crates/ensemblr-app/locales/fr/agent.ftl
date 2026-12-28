## Phase 11's words (ADR 0115): the commands' labels and what each `agent` failure code says, the lead's; Builder A's words for the toggles, the review bar, the Plan card and the queue's panel are in `modes`, Builder C's for chips, the linked row, the checkpoint picker and the restore dialog in `files`.

# What a phase 11 command is called in every menu. Case: toggle-plan-mode.
agent-label-toggle-plan-mode = Mode Plan
# What a phase 11 command is called in every menu. Case: toggle-afk-mode.
# Same as English.
agent-label-toggle-afk-mode = AFK
# What a phase 11 command is called in every menu. Case: approve-plan.
agent-label-approve-plan = Approuver le plan
# What a phase 11 command is called in every menu. Case: refine-plan.
agent-label-refine-plan = Affiner le plan
# What a phase 11 command is called in every menu. Case: hand-off-plan.
agent-label-hand-off-plan = Transmettre le plan…
# What a phase 11 command is called in every menu. Case: open-plan.
agent-label-open-plan = Ouvrir le plan
# What a phase 11 command is called in every menu. Case: restore-checkpoint.
agent-label-restore-checkpoint = Restaurer le point de contrôle…
# What a phase 11 command is called in every menu. Case: attach-folder.
agent-label-attach-folder = Joindre un dossier…
# What a phase 11 command is called in every menu. Case: link-directory.
agent-label-link-directory = Lier un répertoire…
# What a phase 11 command is called in every menu. Case: show-compute-queue.
agent-label-show-compute-queue = Afficher la file de calcul
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-review-pending.
agent-failure-plan-tool-disconnected = Le mode Plan est indisponible car le harnais n’est pas connecté à l’outil de planification d’Ensemblr. Reconnectez-le et réessayez.
agent-failure-plan-review-pending = Un plan attend votre relecture. Approuvez-le, affinez-le ou transmettez-le d'abord.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: not-planning.
agent-failure-not-planning = Cette discussion n'est pas en mode Plan.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: no-pending-plan.
agent-failure-no-pending-plan = Aucun plan n'attend de relecture.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-plan-too-long = Le plan est trop long : { $limit } caractères au maximum.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-write-failed.
agent-failure-plan-write-failed = Impossible d'enregistrer le plan. La dernière version est conservée.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-not-found.
agent-failure-checkpoint-not-found = Ce point de contrôle n'existe plus : il a été supprimé ou n'a jamais été créé.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-turns-running = { $running ->
        [one] { $running } agent travaille dans cet espace de travail. Attendez qu'il termine, ou arrêtez-le.
       *[other] { $running } agents travaillent dans cet espace de travail. Attendez qu'ils terminent, ou arrêtez-les.
    }
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-failed.
agent-failure-checkpoint-failed = Impossible de lire ou de restaurer le point de contrôle.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-linked-directory-not-absolute = Impossible de lier { $path } : ce n'est pas un chemin complet.
# A directory the user tried to link: nothing exists at the path.
agent-failure-linked-directory-missing = Impossible de lier { $path } : il n'y a rien à cet emplacement.
# A directory the user tried to link: the path is a file.
agent-failure-linked-directory-not-directory = Impossible de lier { $path } : ce n'est pas un dossier.
# A directory the user tried to link: the path is the filesystem root.
agent-failure-linked-directory-root = Impossible de lier { $path } : c'est le disque entier.
# A directory the user tried to link: it is inside the Workspace the agent already reads.
agent-failure-linked-directory-inside-workspace = Impossible de lier { $path } : il se trouve dans cet espace de travail, que l'agent lit déjà.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-too-many-linked-directories = Une discussion peut lier { $limit } répertoires au maximum.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: unknown-job.
agent-failure-unknown-job = Cette tâche a déjà quitté la file.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-connector-locked = Impossible de modifier { $server } dans cette session.
