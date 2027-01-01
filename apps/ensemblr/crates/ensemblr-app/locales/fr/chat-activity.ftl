## The activity strip above the composer: the goal, the background work and the two popovers they open.

# The background trigger when the Harness lost contact and its tasks are unknown.
chat-activity-status-unknown = État inconnu

# Why the trigger says [`STATUS_UNKNOWN`].
chat-activity-stale-tip = Ensemblr a perdu le contact avec le harnais. Les informations affichées proviennent du dernier rapport reçu. Elles seront actualisées au prochain rapport.

# The lost-contact banner over the popover's list.
chat-activity-stale-banner = Dernier rapport. Ensemblr a perdu le contact avec le harnais ; le prochain rapport remplacera ces lignes.

# The lost-contact banner at one line; [`STALE_BANNER`] is its tooltip.
chat-activity-stale-banner-short = Dernier rapport. Contact perdu avec le harnais.

# The goal trigger's tooltip.
chat-activity-goal-tip = Afficher l'objectif

# The goal trigger's tooltip while the status is the last one reported.
chat-activity-goal-stale-tip = Afficher l'objectif. Le harnais n'a pas confirmé cet état depuis la perte de contact.

# The goal popover's title.
chat-activity-goal = Objectif
# The trigger's line while a goal is set. $objective is the goal, on one line.
chat-activity-goal-line = Objectif : { $objective }

# The background popover's title.
chat-activity-background = Travail en arrière-plan
# The trigger's line while background work runs. $count is how many.
chat-activity-background-count = Travail en arrière-plan · { $count }

# The background trigger's label when nothing runs but its popover is still open for the last output.
chat-activity-none-running = Aucun en cours

# The goal trigger's label where no goal shows: the Harness may or may not have one, so it names no state.
chat-activity-goal-trigger = Objectif

# The popover when no task runs and none is on show.
chat-activity-no-tasks = Rien ne s'exécute en arrière-plan.

# The detail of a sub-agent: where its work is. A Claude Code Subagent has no chat of its own; its messages sit in this conversation under the call that launched it.
chat-activity-subagent-output = Son travail apparaît dans cette discussion, sous son appel.

# The detail of a sub-agent beside its Show in conversation button, which already says where.
chat-activity-subagent-output-shown = Son travail apparaît sous son appel.

# Scrolls the conversation to the call that launched a sub-agent.
chat-activity-show-in-conversation = Afficher dans la discussion

# [`SHOW_IN_CONVERSATION`]'s tooltip.
chat-activity-show-in-conversation-tip = Fermer et faire défiler la discussion jusqu'à l'appel qui a lancé le sous-agent

# The expanded output's collapser.
chat-activity-show-fewer-lines = Afficher moins de lignes

# What a goal status means, for its tooltip. Case: GoalStatus::Active
chat-activity-goal-status-tip-the-harness-works-toward = Le harnais travaille à atteindre l'objectif.

# What a goal status means, for its tooltip. Case: GoalStatus::Paused
chat-activity-goal-status-tip-the-goal-is-paused = L'objectif est en pause. Reprenez-le pour continuer.

# What a goal status means, for its tooltip. Case: GoalStatus::Blocked
chat-activity-goal-status-tip-the-harness-can-t = Le harnais n'arrive pas à progresser vers l'objectif.

# What a goal status means, for its tooltip. Case: GoalStatus::UsageLimited
chat-activity-goal-status-tip-the-goal-stopped-on = Le harnais a atteint sa limite d'utilisation et a suspendu l'objectif.

# What a goal status means, for its tooltip. Case: GoalStatus::BudgetLimited
chat-activity-goal-status-tip-the-goal-stopped-on-2 = L'objectif s'est arrêté faute de tokens disponibles.

# What a goal status means, for its tooltip. Case: GoalStatus::Complete
chat-activity-goal-status-tip-the-harness-reports-the = Le harnais signale l'objectif atteint.

# What a goal status means, for its tooltip. Case: GoalStatus::Other(_)
chat-activity-goal-status-tip-the-status-the-harness = L'état signalé par le harnais.

# The goal's labels in its popover.
chat-activity-objective = Énoncé

# The status row's label.
chat-activity-status = État

# The usage row's label.
chat-activity-usage = Utilisation

# The last reason's label.
chat-activity-last-reason = Dernière raison

# The goal's actions.
chat-activity-edit = Modifier

# Clear the goal.
chat-activity-clear = Effacer

# Pause the goal.
chat-activity-pause = Mettre en pause

# Resume the goal.
chat-activity-resume = Reprendre

# Open the editor with no goal set.
chat-activity-set-goal = Définir l'objectif

# The Edit button's tooltip.
chat-activity-edit-tip = Modifier l'énoncé

# The Clear button's tooltip.
chat-activity-clear-tip = Supprimer l'objectif. Le harnais cesse de travailler à l'atteindre.

# The Pause button's tooltip.
chat-activity-pause-tip = Mettre l'objectif en pause jusqu'à ce que vous le repreniez

# The Resume button's tooltip.
chat-activity-resume-tip = Reprendre le travail vers l'objectif

# Why a goal action is off: the Harness has no goal of its own.
chat-activity-no-goal-support = Ce harnais n'a pas d'objectif modifiable d'ici.

# Why a goal action is off: a change is on its way.
chat-activity-goal-pending = Un changement d'objectif est en cours.

# The goal popover with no goal.
chat-activity-no-goal = Aucun objectif

# The goal popover on a Harness that never reports a goal.
chat-activity-no-goal-unknown = Ensemblr ne peut pas savoir si un objectif est défini. Effacer l'objectif supprime tout objectif défini pour cette discussion.

# The label of Clear where the goal can't be seen: it names what it clears.
chat-activity-clear-goal = Effacer l'objectif

# Clear's tooltip where the goal can't be seen: it still sends the clear.
chat-activity-clear-unknown-tip = Ensemblr ne peut pas savoir si un objectif est défini. Cela envoie quand même l'effacement.

# The Set goal button's tooltip.
chat-activity-set-goal-tip = Donner un objectif à l'agent

# The editor's title over a goal that exists.
chat-activity-edit-title = Modifier l'objectif

# The Save button's tooltip.
chat-activity-save-tip = Définir ceci comme objectif

# The goal editor.
chat-activity-editor-objective-placeholder = Vers quoi l'agent doit-il travailler ?

# The budget field's label.
chat-activity-budget = Budget de tokens

# The budget field's placeholder.
chat-activity-budget-placeholder = Aucune limite

# The budget field's unit, after its digits.
# Same as English.
chat-activity-tokens-unit = tokens

# Save the goal.
chat-activity-save = Enregistrer l'objectif

# Back out of the editor.
chat-activity-cancel = Annuler

# The empty-objective message.
chat-activity-objective-required = Saisissez l'énoncé de l'objectif.

# The not-a-number message.
chat-activity-budget-invalid = Saisissez un nombre entier de tokens, ou laissez le champ vide.

# A task's state, as a word. Case: BackgroundStatus::Running
chat-activity-state-running = En cours

# A task's state, as a word. Case: BackgroundStatus::Paused
chat-activity-state-paused = En pause

# A task's state, as a word. Case: BackgroundStatus::Stopping
chat-activity-state-stopping = Arrêt en cours…

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Running
chat-activity-state-stale-last-seen-running = Vu en cours pour la dernière fois

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Paused
chat-activity-state-stale-last-seen-paused = Vu en pause pour la dernière fois

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Stopping
chat-activity-state-stale-last-seen-stopping = Vu en cours d'arrêt pour la dernière fois

# No output has arrived.
chat-activity-no-output = Aucun résultat pour l'instant.

# The task has no output to read.
chat-activity-no-output-kind = Ce type de tâche n'a pas de résultat à afficher.

# The tail is loading for the first time.
chat-activity-loading-output = Lecture du résultat…

# The Harness can't read output.
chat-activity-no-read = Ce harnais ne peut pas afficher le résultat d'une tâche.

# Nothing is selected.
chat-activity-select-a-task = Sélectionnez une tâche pour voir son résultat.

# Opens a task's output tail.
chat-activity-show-output = Afficher le résultat

# The Copy button.
chat-activity-copy = Copier

# The Copy button's tooltip.
chat-activity-copy-tip = Copier le résultat affiché

# The Copy button while earlier output was discarded: it copies the retained tail only.
chat-activity-copy-tail = Copier la fin

# Why Copy is off.
chat-activity-copy-off = Il n'y a pas encore de résultat à copier.

# Why a stop or a goal change is off: Ensemblr lost contact with the Harness.
chat-activity-stale-off = Le contact avec le harnais est perdu : rien ne peut être envoyé tant qu'il n'est pas rétabli.

# The footer's short reason while contact is lost: Stop is off.
chat-activity-stale-stop-note = Arrêter nécessite le contact avec le harnais

# Why Stop is off: the task already ended.
chat-activity-task-ended = Cette tâche est terminée.

# The Stop button.
chat-activity-stop = Arrêter

# The Stop button, while the stop is on its way.
chat-activity-stopping = Arrêt en cours…

# Why Stop is off: the Harness stops no single task.
chat-activity-no-stop-support = Ce harnais ne peut pas arrêter une tâche isolée.

# Why Stop is off: the task has no stop of its own.
chat-activity-no-stop-task = Cette tâche n'a pas d'arrêt propre. Elle se termine avec son travail ou avec la session.

# Why Stop is off: a sub-agent ends with its turn.
chat-activity-no-stop-subagent = Un sous-agent n'a pas d'arrêt propre. Il se termine avec son tour.

# Why Stop is off: it already runs.
chat-activity-stop-pending = L'arrêt est en cours.

# The Harness declined the stop.
chat-activity-stop-refused = Le harnais a refusé d'arrêter cette tâche.

# The stop's reply never came.
chat-activity-stop-unknown = L'arrêt a été envoyé, mais son résultat est inconnu. La prochaine mise à jour le dira.

# A running task's name in a counted list; the trigger joins these with a dot. $count is how many.
chat-activity-count-running = { $count } en cours
chat-activity-count-stopping = { $count } en cours d'arrêt
chat-activity-count-paused = { $count } en pause
# The background trigger's label after contact was lost. $what is what the strip last counted.
chat-activity-last-seen = Dernier état : { $what }
# The compact goal trigger's tooltip. $status is the goal's status, $objective its objective.
chat-activity-goal-compact-tip = Afficher l'objectif. { $status } : { $objective }
# The compact background trigger's label. $count is how many tasks.
chat-activity-tasks = { $count ->
    [one] { $count } tâche
   *[other] { $count } tâches
}
# The background trigger's tooltip when nothing runs.
chat-activity-background-tip-none = Afficher le dernier travail en arrière-plan
# The background trigger's tooltip. $count is how many tasks.
chat-activity-background-tip = { $count ->
    [one] Afficher la tâche en arrière-plan ({ $count })
   *[other] Afficher les { $count } tâches en arrière-plan
}
# The accessible name of the Stop button of a task. $name is the task.
chat-activity-stop-name = Arrêter { $name }
# A long command output's expander. $count is how many lines it adds.
chat-activity-show-more-lines = { $count ->
    [one] Afficher { $count } ligne de plus
   *[other] Afficher { $count } lignes de plus
}
# A goal's status as the Harness reports it.
chat-activity-goal-active = Actif
chat-activity-goal-paused = En pause
chat-activity-goal-blocked = Bloqué
chat-activity-goal-usage-limited = Limite d'utilisation
chat-activity-goal-budget-limited = Budget atteint
chat-activity-goal-complete = Terminé
# Usage of a goal: Claude's iterations.
chat-activity-iterations = { $count ->
    [one] { $count } itération
   *[other] { $count } itérations
}
# Usage of a goal: Codex's tokens. $used is a compact count such as 1.2k.
# Same as English.
chat-activity-tokens = { $used } tokens
# Usage of a goal: tokens against the budget. $used and $budget are compact counts.
chat-activity-tokens-of = { $used } sur { $budget } tokens
# A count in thousands. $number is such as 1.2 or 10; keep the suffix short.
chat-activity-compact-thousands = { $number } k
# A count in millions. $number is such as 3.4; keep the suffix short.
chat-activity-compact-millions = { $number } M
# A duration of whole seconds; keep it short.
chat-activity-elapsed-seconds = { $seconds } s
# A duration of whole minutes; keep it short.
chat-activity-elapsed-minutes = { $minutes } min
# A duration of whole hours; keep it short.
chat-activity-elapsed-hours = { $hours } h
# A duration of hours and minutes; keep it short.
chat-activity-elapsed-hours-minutes = { $hours } h { $minutes } min
# A kind of background work, as a word.
chat-activity-kind-subagent = Sous-agent
# Same as English.
chat-activity-kind-shell = Shell
chat-activity-kind-monitor = Moniteur
chat-activity-kind-workflow = Flux de travail
chat-activity-kind-mcp-task = Tâche MCP
# The tool a task ran last. $tool is the tool's name.
chat-activity-last-tool = Dernier outil : { $tool }
# The note that a task's output tail was cut. $shown and $total are sizes such as 8 KB.
chat-activity-cut = Affichage des { $shown } derniers sur { $total }.
# The same note when the harness didn't say how much output there was.
chat-activity-cut-unknown = Seule la fin du résultat est affichée.
# A size in bytes.
chat-activity-bytes = { $count } o
# A size in kilobytes. $number is such as 8 or 2.4.
chat-activity-kilobytes = { $number } Ko
# A size in megabytes. $number is such as 2.4.
chat-activity-megabytes = { $number } Mo
# The Copy button's tooltip while earlier output was discarded. $kept is the note on the cut, such as "Showing the last 8 KB of 3 MB".
chat-activity-copy-tail-tip = Copier le résultat affiché. { $kept } ; le résultat antérieur est perdu.
# A stale row's age: how long ago the task started. $elapsed is such as 4m.
chat-activity-started-ago = Démarrée il y a { $elapsed }
# The Stop button's tooltip for a task. $name is the task.
chat-activity-stop-tip = Arrêter « { $name } ». Le tour et les autres tâches continuent.
# A failure of a request from the strip: the Harness can't do it.
chat-activity-failure-unsupported = Ce harnais ne prend pas cela en charge.
# A failure of a request from the strip: no Session is running.
chat-activity-failure-not-running = La session n'est pas en cours, il n'y a donc rien à demander.
# The popover's key hints, joined with dots; keep each short.
chat-activity-key-select = ↑↓ sélectionner
chat-activity-key-show-output = ↵ afficher le résultat
chat-activity-key-stop = ⌫ arrêter
chat-activity-key-close = Échap fermer
