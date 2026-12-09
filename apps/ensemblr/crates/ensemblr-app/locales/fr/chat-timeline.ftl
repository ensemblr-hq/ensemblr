## The timeline's rows, cards, notices and every failure's sentence and next step.

# A thinking block still being written.
chat-timeline-thinking = Réflexion

# The working row, while the turn writes its answer.
chat-timeline-writing = Rédaction

# The working row, while a call's input is being written.
chat-timeline-preparing = Préparation d'un appel d'outil

# The working row, while a call of its kind runs.
chat-timeline-running-command = Exécution d'une commande

# See [`RUNNING_COMMAND`].
chat-timeline-reading = Lecture

# See [`RUNNING_COMMAND`].
chat-timeline-editing = Modification

# See [`RUNNING_COMMAND`].
chat-timeline-searching = Recherche

# See [`RUNNING_COMMAND`].
chat-timeline-on-the-web = Recherche sur le web

# See [`RUNNING_COMMAND`].
chat-timeline-subagent-at-work = Un sous-agent travaille

# The working row, when nothing says more.
chat-timeline-working = Travail en cours

# A prompt's menu item and button.
chat-timeline-branch = Créer une branche à partir d'ici

# The right click menu's items.
chat-timeline-copy = Copier

chat-timeline-select-all = Tout sélectionner

# Under a prompt sent into a running turn.
chat-timeline-steered = Envoyé pendant que l'agent travaillait

# An open Subagent card with nothing to show yet.
chat-timeline-nothing-yet = Aucun résultat pour l'instant.

# An open Subagent card that was stopped before it reported.
chat-timeline-stopped-early = Arrêté avant d'avoir rien rapporté.

# Questions that wait.
chat-timeline-waiting-answer = En attente de votre réponse

# A permission request the Harness withdrew.
chat-timeline-withdrawn = Retirée

# A Question left unanswered.
chat-timeline-no-answer = Sans réponse

# An interrupted turn, as a notice.
chat-timeline-you-stopped = Vous avez arrêté le tour

# The timeline, to a screen reader.
chat-timeline-timeline = Chronologie

# How the user answered a permission request. Case: ApprovalAnswer::Allow
chat-timeline-answered-allowed = Autorisé

# How the user answered a permission request. Case: ApprovalAnswer::AllowForSession
chat-timeline-answered-allowed-for-this-session = Autorisé pour cette session

# How the user answered a permission request. Case: ApprovalAnswer::Deny
chat-timeline-answered-denied = Refusé

# What a notice says. Case: SessionNotice::Compacted
chat-timeline-notice-context-compacted = Contexte compacté

# What a notice says. Case: SessionNotice::SteerQueued
chat-timeline-notice-your-message-waits-in = Votre message attend dans la file : le tour n'a pas pu le prendre

# What a notice says. Case: SessionNotice::PlanSubmitted
chat-timeline-notice-plan-submitted-for-your = Plan soumis à votre relecture

# What a notice says. Case: SessionNotice::CheckpointFailed
chat-timeline-notice-this-turn-has-no = Ce tour n'a pas de point de contrôle : il n'a pas pu être enregistré

# What a notice says. Case: SessionNotice::CheckpointRestored
chat-timeline-notice-files-restored-to-an = Fichiers restaurés à un point de contrôle antérieur

# What a notice says. Case: SessionNotice::LinkedDirectoriesApplied
chat-timeline-notice-linked-directories-updated = Répertoires liés mis à jour

# What a command's output is headed when the Harness names no command.
chat-timeline-command-output = Résultat de la commande

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, _, _, true)
chat-timeline-mode-change-switched-to-plan-mode = Passage en mode Plan · AFK désactivé

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, ..)
chat-timeline-mode-change-switched-to-plan-mode-2 = Passage en mode Plan

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, true, _)
chat-timeline-mode-change-switched-to-afk-plan = Passage en AFK · mode Plan désactivé

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, ..)
chat-timeline-mode-change-switched-to-afk = Passage en AFK

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, true, _)
chat-timeline-mode-change-plan-mode-off = Mode Plan désactivé

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, true)
chat-timeline-mode-change-afk-off = AFK désactivé

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, false)
chat-timeline-mode-change-plan-mode-and-afk = Mode Plan et AFK désactivés

# The Session's Harness by name, once its summary came. Case: agent.map_or
chat-timeline-agent-name-the-agent = L'agent

# The Continue at reset switch's tooltip.
chat-timeline-continue-at-reset-tip = Envoie automatiquement « Continuer » 30 secondes après la réinitialisation de la limite. Si vous envoyez un message avant, cet envoi automatique est annulé.

# A recovery's button. Case: Recovery::Retry
chat-timeline-recovery-retry = Réessayer

# A recovery's button. Case: Recovery::EditPrompt
chat-timeline-recovery-edit-prompt = Modifier le prompt

# A recovery's button. Case: Recovery::ChangePermissionMode
chat-timeline-recovery-change-permission-mode = Changer le mode d'autorisation

# A recovery's button. Case: Recovery::SignIn
chat-timeline-recovery-sign-in = Se connecter

# A recovery's button. Case: Recovery::SwitchModel
chat-timeline-recovery-switch-model = Changer de modèle

# A recovery's button. Case: Recovery::NewSession
chat-timeline-recovery-new-session = Nouvelle session

# A recovery's button. Case: Recovery::StatusPage
chat-timeline-recovery-open-status-page = Ouvrir la page d'état

# A recovery's button. Case: Recovery::OpenDiagnostics
chat-timeline-recovery-open-diagnostics = Ouvrir les diagnostics

# A recovery's button. Case: Recovery::OpenSetup
chat-timeline-recovery-open-setup = Ouvrir la configuration

# A recovery's button. Case: Recovery::OpenConnectors
chat-timeline-recovery-open-connectors = Ouvrir les connecteurs

# A recovery's button. Case: Recovery::Restart
chat-timeline-recovery-restart = Redémarrer

# A recovery's button. Case: Recovery::TurnOffPlanMode
chat-timeline-recovery-turn-plan-mode-off = Désactiver le mode Plan

# A recovery's button. Case: Recovery::TurnOffAfk
chat-timeline-recovery-turn-afk-off = Désactiver AFK

# The Continue button's label while a Continue at reset is armed.
chat-timeline-continue-now = Continuer maintenant

# The empty tab's second line, before the branch it works on.
chat-timeline-works-on = Travaille sur la branche

# The empty tab when no Harness can take a message.
chat-timeline-no-agent = Aucun agent n'est prêt : installez-en un et connectez-vous.

# Why the user is asked. Case: AskReason::ApprovalRequired
chat-timeline-why-this-workspace-asks-before = Cet espace de travail demande avant qu'un outil n'écrive.

# Why the user is asked. Case: AskReason::OutsideWorkspace
chat-timeline-why-it-would-write-outside = Il écrirait en dehors de l'espace de travail.

# Why the user is asked. Case: AskReason::ConnectorAskFirst
chat-timeline-why-you-set-this-connector = Vous avez réglé ce connecteur sur Demander d'abord.

# The approval card's buttons.
chat-timeline-allow = Autoriser

chat-timeline-allow-for-session = Autoriser pour cette session

chat-timeline-deny = Refuser

# Under a Question that takes several options.
chat-timeline-pick-several = Choisissez-en autant que vous voulez

# The field under the options.
chat-timeline-something-else = Autre chose…

# Opens the note.
chat-timeline-add-note = Ajouter une note

# The question card's buttons.
chat-timeline-decline = Décliner

chat-timeline-back = Retour

# The last step's tab.
chat-timeline-review = Revue

# After a first Esc.
chat-timeline-esc-again = Appuyez de nouveau sur Échap pour décliner

# The answers didn't reach the agent.
chat-timeline-not-sent = Impossible d'envoyer vos réponses. Réessayez.

# An approval's answer didn't reach the agent.
chat-timeline-approval-not-sent = Impossible d'envoyer votre réponse. Choisissez de nouveau.

# What the button that goes on says. Case: Next::Question
chat-timeline-next-next = Suivant

# What the button that goes on says. Case: Next::Review
chat-timeline-next-review = Revue

# What the button that goes on says. Case: Next::SendOne
chat-timeline-next-send-answer = Envoyer la réponse

# What the button that goes on says. Case: Next::SendAll
chat-timeline-next-send-answers = Envoyer les réponses

# What Enter does, in a key hint. Case: Next::Question
chat-timeline-enter-hint-next = suivant

# What Enter does, in a key hint. Case: Next::Review
chat-timeline-enter-hint-review = revue

# What Enter does, in a key hint. Case: Next::SendOne | Next::SendAll
chat-timeline-enter-hint-send = envoyer

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-it-didn-t-say = Il n'a pas indiqué quand la limite se réinitialise. Vérifiez l'offre et la facturation.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-check-the-plan-and = Vérifiez l'offre et la facturation, puis continuez.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-change-the-prompt-and = Modifiez le prompt et envoyez-le de nouveau.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-sends-the-prompt = Réessayer renvoie le prompt.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-the-provider-says-why = Le fournisseur en donne la raison dans Détails. Réessayez une fois le problème réglé.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-in-a-moment = Réessayez dans un instant.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-switch-to-another-model = Passez à un autre modèle, puis réessayez.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-shorten-the-prompt-or = Raccourcissez le prompt ou démarrez une nouvelle session.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-picks-up-where = Continuer reprend là où il s'est arrêté, ou modifiez le prompt.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-carries-on-or = Continuer poursuit, ou Réessayer renvoie le prompt.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-run-pi-in-a = Lancez pi dans un terminal, saisissez /login, puis réessayez.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-sign-in-then-retry = Connectez-vous, puis réessayez.

# The working row, while an MCP server's tool runs. $server is the server's name.
chat-timeline-using = Utilisation de { $server }
# Why a test run failed. $count is how many tests.
chat-timeline-tests-failed = { $count ->
    [one] { $count } test a échoué
   *[other] { $count } tests ont échoué
}

# The head of a panel of Questions the user left unanswered. $total is how many.
chat-timeline-questions-left = { $total ->
    [one] Vous avez laissé { $total } question sans réponse
   *[other] Vous avez laissé { $total } questions sans réponse
}
# The head of a panel of Questions the user answered.
chat-timeline-questions-answered = { $total ->
    [one] Vous avez répondu à { $total } question
   *[other] Vous avez répondu à { $total } questions
}
# The head of a panel of Questions with some answered. $answered of $total.
chat-timeline-questions-answered-of = { $total ->
    [one] Vous avez répondu à { $answered } question sur { $total }
   *[other] Vous avez répondu à { $answered } questions sur { $total }
}
# The head of a panel of Questions the user dismissed.
chat-timeline-questions-dismissed = { $total ->
    [one] Vous avez ignoré { $total } question
   *[other] Vous avez ignoré { $total } questions
}
# The head of a panel of Questions the agent withdrew.
chat-timeline-questions-withdrawn = { $total ->
    [one] { $total } question retirée
   *[other] { $total } questions retirées
}

# A notice: compacting the conversation failed.
chat-timeline-compaction-failed = Échec du compactage de la discussion
# A notice: a Connector failed to start. $name is the Connector.
chat-timeline-connector-failed = Le connecteur { $name } n'a pas pu démarrer
# A notice: a Connector needs a sign-in. $name is the Connector.
chat-timeline-connector-needs-sign-in = Le connecteur { $name } demande que vous vous connectiez
# A Harness warning's headline by where it came from.
chat-timeline-warning-hook = Un hook a signalé un problème
chat-timeline-warning-extension = Une extension a signalé un problème
chat-timeline-warning-config = Avertissement de configuration
chat-timeline-warning-harness = L'agent a émis un avertissement
# A Harness warning with a name. $what is the headline, $name what it names.
chat-timeline-warning-named = { $what } : { $name }

# The one notice for two or more Connectors that failed to start. $count is how many.
chat-timeline-connectors-failed = { $count } connecteurs n'ont pas pu démarrer
# The one notice for two or more Connectors that need a sign-in. $count is how many.
chat-timeline-connectors-sign-in = { $count } connecteurs demandent que vous vous connectiez
# The one notice for Connectors down for both reasons. $total are down, $sign_in need a sign-in, $failed failed to start.
chat-timeline-connectors-both = { $total } connecteurs sont indisponibles : { $sign_in } { $sign_in ->
    [one] attend
   *[other] attendent
} votre connexion, { $failed } en échec au démarrage
# One Connector's line in the notice's Details. $name is the Connector.
chat-timeline-connector-line-sign-in = { $name } (connexion requise)
chat-timeline-connector-line-failed = { $name } (échec au démarrage)

# A goal notice. $objective is the goal.
chat-timeline-goal-set = Objectif défini : { $objective }
chat-timeline-goal-cleared = Objectif effacé
chat-timeline-goal-reached = Objectif atteint
chat-timeline-goal-paused = Objectif en pause
chat-timeline-goal-resumed = Objectif repris

# What a kind of background work is called, lowercase, inside a sentence.
chat-timeline-kind-subagent = sous-agent
chat-timeline-kind-shell = commande shell
chat-timeline-kind-monitor = moniteur
chat-timeline-kind-workflow = flux de travail
chat-timeline-kind-mcp-task = tâche MCP
# A kind of background work the app doesn't know. $name is what the Harness called it.
chat-timeline-kind-other = tâche ({ $name })
# The line of background work that started, by kind.
chat-timeline-started-subagent = Sous-agent démarré
chat-timeline-started-shell = Commande shell démarrée
chat-timeline-started-monitor = Moniteur démarré
chat-timeline-started-workflow = Flux de travail démarré
chat-timeline-started-mcp-task = Tâche MCP démarrée
# The line of background work of an unknown kind that started. $name is what the Harness called it.
chat-timeline-started-other = Tâche démarrée ({ $name })
# How a background task ended, lowercase, after its kind.
chat-timeline-outcome-completed = terminé
chat-timeline-outcome-stopped = arrêté
chat-timeline-outcome-failed = en échec
chat-timeline-outcome-replaced = remplacé
# The line of background work that ended. $kind is its kind and $outcome how it ended, as words.
chat-timeline-background-ended = Travail en arrière-plan ({ $kind }) : { $outcome }

# A failed turn's sentence. $agent is the Session's Harness, or "The agent" when unknown.
chat-timeline-failure-rate-limit = { $agent } a atteint la limite de débit de son offre.
chat-timeline-failure-billing = Le compte du fournisseur ne peut pas payer ce tour.
chat-timeline-failure-refusal = Le modèle a refusé de répondre.
# $status is the exit status of its process.
chat-timeline-failure-crash-status = { $agent } s'est arrêté : son processus s'est terminé avec le statut { $status }.
chat-timeline-failure-crash-killed = { $agent } s'est arrêté : son processus a été tué.
chat-timeline-failure-disconnected = { $agent } a perdu sa connexion au fournisseur.
chat-timeline-failure-not-signed-in = { $agent } n'est pas connecté.
chat-timeline-failure-other = Le tour a échoué.
chat-timeline-failure-account-blocked = { $agent } : le fournisseur a bloqué ce compte.
chat-timeline-failure-provider-unavailable = Le fournisseur de { $agent } est indisponible.
chat-timeline-failure-invalid-request = Le fournisseur a rejeté la requête.
chat-timeline-failure-model-unavailable = Le modèle n'est pas disponible pour ce compte.
chat-timeline-failure-context-full = La discussion ne tient plus dans la fenêtre de contexte du modèle.
# The sentence for a turn that hit a limit.
chat-timeline-limit-output = Le modèle a atteint sa limite de sortie pour ce tour.
chat-timeline-limit-turns = { $agent } a atteint sa limite de tours.
chat-timeline-limit-spend = { $agent } a atteint sa limite de dépense pour ce tour.
chat-timeline-limit-attempts = { $agent } a épuisé ses tentatives.
# The sentence for a turn that was cancelled.
chat-timeline-cancelled-harness = { $agent } a annulé le tour.
chat-timeline-cancelled-hook = Un hook a arrêté le tour.
# The second line of a rate-limit row whose reset has passed. $time is a clock time.
chat-timeline-reset-passed = Réinitialisée à { $time }.

# A tool call the daemon refused without asking, and why. $tool is the tool.
chat-timeline-refused-read-only = Refus de { $tool } : cet espace de travail est en lecture seule.
chat-timeline-refused-plan-mode = Refus de { $tool } : le mode Plan était activé, et il ne fait que lire.
chat-timeline-refused-unvouched = Refus de { $tool } : Ensemblr ne peut pas se porter garant de cet outil.
chat-timeline-refused-afk = Refus de { $tool } : AFK était activé, donc rien ne pouvait attendre votre réponse.
chat-timeline-refused-afk-history = Refus de { $tool } : AFK était activé, et cela fusionne ou réécrit l'historique.
chat-timeline-refused-compute-queue = Refus de { $tool } : les commandes lourdes passent par la file de calcul.
chat-timeline-refused-harness-launch = Refus de { $tool } : les agents lancent d'autres agents sous forme de sessions Ensemblr.
chat-timeline-refused-linked-directory = Refus de { $tool } : les répertoires liés sont en lecture seule.
chat-timeline-refused-other-worktree = Refus de { $tool } : l'agent d'un worktree enfant n'écrit que dans son propre worktree.
chat-timeline-refused-not-planning = Refus de { $tool } : le mode Plan est désactivé.
chat-timeline-refused-plan-enter = Refus de { $tool } : vous seul activez le mode Plan.
chat-timeline-refused-descendant = Refus de { $tool } : seul l'agent principal soumet des plans ou vous pose des questions.
chat-timeline-refused-unreachable = Refus de { $tool } : Ensemblr n'a pas pu le vérifier.
chat-timeline-refused-connector-off = Refus de { $tool } : vous avez désactivé son connecteur pour cette session.
chat-timeline-refused-unanswered = Refus de { $tool } : personne n'a répondu à temps.

# The rule that refused a tool, as the Details of its row name it.
chat-timeline-rule-read-only = Mode d'autorisation : lecture seule
chat-timeline-rule-plan-mode = Le mode Plan était activé pour cette session
chat-timeline-rule-unvouched = Outil non garanti par Ensemblr
chat-timeline-rule-afk = AFK était activé pour cette session
chat-timeline-rule-afk-history = AFK refuse les fusions et les réécritures d'historique
chat-timeline-rule-compute-queue = Les commandes lourdes passent par la file de calcul
chat-timeline-rule-harness-launch = Les agents lancent d'autres agents sous forme de sessions Ensemblr
chat-timeline-rule-linked-directory = Les répertoires liés sont en lecture seule
chat-timeline-rule-other-worktree = L'agent d'un worktree enfant n'écrit que dans son propre worktree
chat-timeline-rule-not-planning = Le mode Plan est désactivé : les plans ne peuvent pas être soumis
chat-timeline-rule-plan-enter = Seul l'utilisateur active le mode Plan
chat-timeline-rule-descendant = Seul l'agent principal soumet des plans ou pose des questions à l'utilisateur
chat-timeline-rule-unreachable = Le daemon n'a pas pu vérifier l'appel
chat-timeline-rule-connector-off = Le connecteur de l'outil est désactivé pour cette session
chat-timeline-rule-unanswered = L'approbation a expiré
# The Details line naming that rule. $rule is one of the lines above.
chat-timeline-rule = Règle : { $rule }

# The empty tab's first line. $agent is the Harness.
chat-timeline-new-chat = Nouvelle discussion avec { $agent }
# The approval card's title. $agent is the Harness, or "The agent". $tool is the tool.
chat-timeline-wants-to-use = { $agent } veut utiliser { $tool }
# Which of the waiting requests or Questions shows, such as "1 of 3"; keep it short.
chat-timeline-position = { $index } sur { $of }
# The question card's title with one Question. $agent is the Harness, or "The agent".
chat-timeline-has-a-question = { $agent } a une question
# The note field's placeholder. $agent is the Harness.
chat-timeline-note-for = Une note pour { $agent }…
# The note field's placeholder when no Harness is known.
chat-timeline-note-for-agent = Une note pour l'agent…
# A Question's step whose header is too long for a tab; keep it short. $number counts from 1.
# Same as English.
chat-timeline-step-title = Question { $number }
# The review's progress when every question is answered.
chat-timeline-all-answered = Tout est répondu
# The review's progress, such as "2 of 3 answered".
chat-timeline-answered-count = { $answered } sur { $of } répondues
# The key hint under a Question: the keys that choose, such as "↑↓ 1-4". $max is the highest number key.
# Same as English.
chat-timeline-choose-keys = ↑↓ 1-{ $max }
# The key hint under a Question that takes several options: what the keys do.
chat-timeline-choose-toggle = basculer
# The key hint under a Question that takes one option: what the keys do.
chat-timeline-choose-choose = choisir

# A search call's target. $pattern is what it searched for, $path where.
chat-timeline-grep-in = { $pattern } dans { $path }
# The last line of a long tool input cut short. $count is how many lines are left out.
chat-timeline-input-more-lines = { $count ->
    [one] … { $count } ligne de plus
   *[other] … { $count } lignes de plus
}
# A call row's sentence when it failed without saying why. $verb is the call's verb, such as Read.
chat-timeline-verb-failed = { $verb } : échec
# A background task row's tooltip. $id is the task's id.
chat-timeline-task-tip = Tâche { $id }
# Why a worktree merge was refused, as a clause inside the sentence about the merge.
chat-timeline-worktree-why-conflicts = il est en conflit avec la racine
chat-timeline-worktree-why-child-dirty = il a des modifications non commitées
chat-timeline-worktree-why-root-dirty = la racine a des modifications non commitées
chat-timeline-worktree-why-child-busy = une session y travaille encore
chat-timeline-worktree-why-nothing-to-merge = il n'y a rien à fusionner
chat-timeline-worktree-why-git-too-old = ce git est trop ancien
chat-timeline-worktree-why-not-live = il n'est plus actif
chat-timeline-worktree-why-failed = il a échoué
chat-timeline-tool-read = Lecture : { $target }
chat-timeline-tool-write = Écriture : { $target }
chat-timeline-tool-edit = Modification : { $target }
chat-timeline-tool-patch = Correctif : { $target }
chat-timeline-tool-bash = Bash : { $target }
chat-timeline-tool-grep = Recherche de texte : { $target }
chat-timeline-tool-glob = Recherche de fichiers : { $target }
chat-timeline-tool-list = Liste du dossier : { $target }
chat-timeline-tool-fetch = Récupération : { $target }
chat-timeline-tool-search = Recherche web : { $target }
chat-timeline-tool-subagent = Sous-agent : { $target }
chat-timeline-tool-tasks = Liste de tâches

# A file's right click menu: a tool line's, or an opened picture's.
chat-timeline-open-in-tab = Ouvrir dans un onglet
chat-timeline-open-diff-in-tab = Ouvrir le diff dans un onglet
chat-timeline-open-in-image-viewer = Ouvrir dans la visionneuse d'images
chat-timeline-show-in-folder = Afficher dans le dossier
