## Builder A's words (phase 11): the Plan and AFK toggles and their tooltips, the review bar, the Plan card, and the compute queue's panel.

# The Plan Mode toggle.
agent-modes-plan = Mode Plan
# The AFK toggle.
# Same as English.
agent-modes-afk = AFK
# What Plan Mode does, in the toggle's tooltip (Ensemblr 0.2 ADR 0060: name the behaviour).
agent-modes-plan-does = Lit et planifie. Rien n'est écrit tant que vous n'approuvez pas.
# What AFK does.
agent-modes-afk-does = Travaille sans vous demander. Ouvre une pull request ou une demande de fusion, ne fusionne jamais.
# The review bar while a plan waits.
agent-modes-plan-ready-titled = Plan prêt à relire · { $title }
# Why the draft can't be sent while a plan waits, and what happens to it.
agent-modes-locked = L'envoi attend votre décision. Ce que vous écrivez part avec l'approbation.
# The review bar while the user refines the plan.
agent-modes-refining = Affinage du plan : envoyez vos modifications
# Opens the plan.
agent-modes-open-plan = Ouvrir le plan
# Open plan's tooltip.
agent-modes-open-plan-does = Afficher le plan en entier
# Approves the plan.
agent-modes-approve = Approuver
# Approve's tooltip.
agent-modes-approve-does = Le mode Plan se désactive et l'agent met le plan en œuvre
# Asks for changes.
agent-modes-refine = Affiner
# Refine's tooltip.
agent-modes-refine-does = Écrivez ce qu'il faut changer ; l'agent révise tout le plan
# Hands the plan to a new chat.
agent-modes-hand-off = Transmettre
# Hand off's tooltip.
agent-modes-hand-off-does = Une nouvelle discussion de cet espace de travail met le plan en œuvre
# Hand off on this chat's model.
agent-modes-same-model = Même modèle
# The Plan card's revision.
agent-modes-revision = Révision { $revision }
# Under a cut plan.
agent-modes-show-more = Afficher plus
# Under an opened plan.
agent-modes-show-less = Afficher moins
# The timeline's line for a decision on the plan. Case: approved.
agent-modes-decided-approved = Vous avez approuvé le plan
# The timeline's line for a decision on the plan. Case: refining.
agent-modes-decided-refining = Vous avez demandé des modifications du plan
# The timeline's line for a decision on the plan. Case: handed-off.
agent-modes-decided-handed-off = Vous avez transmis le plan à une nouvelle discussion
# The timeline's line for a decision on the plan. Case: dismissed.
agent-modes-decided-dismissed = Le mode Plan s'est désactivé ; le plan a été mis de côté
# The compute queue's panel.
agent-modes-queue = File de calcul
# The panel's count badge, as the screen reader says it.
agent-modes-jobs = { $count ->
        [one] { $count } tâche
       *[other] { $count } tâches
    }
# A job that waits for a slot.
agent-modes-queued = En attente n° { $position }
# Runs a queued job now, past the slots.
agent-modes-start-now = Démarrer maintenant
# Cancels a job.
agent-modes-cancel = Annuler
# Opens a job's log.
agent-modes-open-log = Ouvrir le journal
# A job's Workspace, `place`, on the Machine `machine` whose queue it is in, while the app has several Environments.
# Same as English.
agent-modes-on-machine = { $place } · { $machine }
# Show Compute Queue with nothing in it.
agent-modes-queue-empty = La file de calcul est vide.
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-workspace = C'est { $path } dans son espace de travail.
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-place = C'est { $path } dans { $place }.

# A mode toggle's tooltip while the mode is on: its name, then what it does.
agent-modes-toggle-tip-on = { $name } : activé. { $does }
# A mode toggle's tooltip while the mode is off: its name, then what it does.
agent-modes-toggle-tip-off = { $name } : désactivé. { $does }

# The review bar while a plan waits and has no title.
agent-modes-plan-ready-untitled = Plan prêt à relire

# The job card the compute queue's rows open on hover.
# The job card's label for who queued the job.
agent-modes-card-queued-by = Mis en file par
# Who queued a job the user put in the queue themselves.
agent-modes-card-you = Vous
# The job card's label for when the job was queued.
agent-modes-card-queued = Mis en file à
# The job card's label for the job's Workspace.
agent-modes-card-workspace = Espace de travail
# Who queued a job an automation started, in the job card's Queued by row.
agent-modes-card-automation = Automatisation
# The job card's label for what an automation's job belongs to, which is no Workspace.
agent-modes-card-belongs-to = Appartient à
# The job card's label for where the job runs: a Child worktree and a folder in it.
agent-modes-card-runs-in = S'exécute dans
# The job card's label for the job's log file.
agent-modes-card-log = Journal
# The job card's label for the latest earlier run of the command.
agent-modes-card-last-run = Dernière exécution
# The job card's label for what the job's processes use.
agent-modes-card-usage = Utilisation
# When a job that runs was queued, `time`, and how long it waited for a slot, `waited`.
agent-modes-card-queued-waited = { $time } · attente de { $waited }
# The folder `folder` a job runs in, inside the Child worktree `worktree`.
agent-modes-card-runs-in-both = { $worktree } › { $folder }
# The latest earlier run exited with 0 after `duration`, `ago` ago.
agent-modes-card-last-passed = Réussie en { $duration } · { $ago }
# The latest earlier run exited with the code `code` after `duration`, `ago` ago.
agent-modes-card-last-failed = Échec après { $duration } (code { $code }) · { $ago }
# The latest earlier run was ended by a signal after `duration`, `ago` ago.
agent-modes-card-last-signal = Arrêtée par un signal après { $duration } · { $ago }
# The latest earlier run was cancelled after `duration`, `ago` ago.
agent-modes-card-last-cancelled = Annulée après { $duration } · { $ago }
# What a job's processes use: CPU, `cpu`, resident memory, `memory`, and how many processes there are.
agent-modes-card-usage-cpu = { $cpu } de CPU · { $memory } · { $processes ->
        [one] 1 processus
       *[other] { $processes } processus
    }
# What a job's processes use before a CPU reading exists: resident memory, `memory`, and how many processes there are.
agent-modes-card-usage-idle = { $memory } · { $processes ->
        [one] 1 processus
       *[other] { $processes } processus
    }
# A CPU share in whole percent of one core.
agent-modes-card-percent = { $percent } %
# The job card's status line for a running job: how long it has run, `elapsed`, of the typical duration, `typical`.
agent-modes-card-status-progress = { $elapsed } sur { $typical }
# The job card's status line for a running job past the typical duration: how long it has run, `elapsed`, and by how much it is over, `over`.
agent-modes-card-status-over = { $elapsed } sur { $typical } · { $over } de plus
# The job card's status line for a queued job: its place in line, `position`, from 1, and how long it has waited, `waited`.
agent-modes-card-status-queued = n° { $position } dans la file · attend depuis { $waited }
# The job card's status line for a running job with no earlier run to measure against: how long it has run, `elapsed`.
agent-modes-card-status-running = En cours depuis { $elapsed }
# The job card's status line for a queued job whose command ran before: place in line `position`, wait `waited`, and the typical duration `typical`.
agent-modes-card-status-queued-usually = n° { $position } dans la file · attend depuis { $waited } · habituellement { $typical }
# The job card's history line when the command never ran before.
agent-modes-card-no-history = Aucune exécution précédente
