## The Control layer's timeline lines: what each Ensemblr tool call says while it runs, when it is done and as the end of "Couldn't …".

# The timeline line while ensemblr_spawn_chat_tab runs.
control-calls-spawn-chat-tab-pending = Ouverture d'un onglet de discussion
# The line once ensemblr_spawn_chat_tab is done.
control-calls-spawn-chat-tab-done = Onglet de discussion ouvert
# ensemblr_spawn_chat_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-spawn-chat-tab-attempt = ouvrir un onglet de discussion

# The timeline line while ensemblr_start_conversation runs.
control-calls-start-conversation-pending = Démarrage d'un sous-agent
# The line once ensemblr_start_conversation is done.
control-calls-start-conversation-done = Sous-agent démarré
# ensemblr_start_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-conversation-attempt = démarrer un sous-agent

# The timeline line while ensemblr_send_follow_up runs.
control-calls-send-follow-up-pending = Envoi d'un message de suivi
# The line once ensemblr_send_follow_up is done.
control-calls-send-follow-up-done = Message de suivi envoyé
# ensemblr_send_follow_up as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-send-follow-up-attempt = envoyer un message de suivi

# The timeline line while ensemblr_wait_for_agents runs.
control-calls-wait-for-agents-pending = Attente des sous-agents
# The line once ensemblr_wait_for_agents is done.
control-calls-wait-for-agents-done = Fin de l'attente des sous-agents
# ensemblr_wait_for_agents as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-agents-attempt = attendre les sous-agents

# The timeline line while ensemblr_notify_orchestrator runs.
control-calls-notify-orchestrator-pending = Notification de l'orchestrateur
# The line once ensemblr_notify_orchestrator is done.
control-calls-notify-orchestrator-done = Orchestrateur notifié
# ensemblr_notify_orchestrator as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-notify-orchestrator-attempt = notifier l'orchestrateur

# The timeline line while ensemblr_message_concierge runs.
control-calls-message-concierge-pending = Envoi d'un message à Concierge
# The line once ensemblr_message_concierge is done.
control-calls-message-concierge-done = Message envoyé à Concierge
# ensemblr_message_concierge as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-message-concierge-attempt = écrire à Concierge

# The timeline line while ensemblr_list_models runs.
control-calls-list-models-pending = Récupération des modèles
# The line once ensemblr_list_models is done.
control-calls-list-models-done = Modèles récupérés
# ensemblr_list_models as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-models-attempt = récupérer les modèles

# The timeline line while ensemblr_close_tab runs.
control-calls-close-tab-pending = Fermeture de l'onglet
# The line once ensemblr_close_tab is done.
control-calls-close-tab-done = Onglet fermé
# ensemblr_close_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-close-tab-attempt = fermer l'onglet

# The timeline line while ensemblr_start_terminal runs.
control-calls-start-terminal-pending = Démarrage du terminal
# The line once ensemblr_start_terminal is done.
control-calls-start-terminal-done = Terminal démarré
# ensemblr_start_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-terminal-attempt = démarrer le terminal

# The timeline line while ensemblr_list_run_scripts runs.
control-calls-list-run-scripts-pending = Récupération des scripts d'exécution
# The line once ensemblr_list_run_scripts is done.
control-calls-list-run-scripts-done = Scripts d'exécution récupérés
# ensemblr_list_run_scripts as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-run-scripts-attempt = récupérer les scripts d'exécution

# The timeline line while ensemblr_stop_terminal runs.
control-calls-stop-terminal-pending = Arrêt du terminal
# The line once ensemblr_stop_terminal is done.
control-calls-stop-terminal-done = Terminal arrêté
# ensemblr_stop_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-stop-terminal-attempt = arrêter le terminal

# The timeline line while ensemblr_write_terminal runs.
control-calls-write-terminal-pending = Écriture dans le terminal
# The line once ensemblr_write_terminal is done.
control-calls-write-terminal-done = Texte écrit dans le terminal
# ensemblr_write_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-write-terminal-attempt = écrire dans le terminal

# The timeline line while ensemblr_read_terminal_output runs.
control-calls-read-terminal-output-pending = Lecture de la sortie du terminal
# The line once ensemblr_read_terminal_output is done.
control-calls-read-terminal-output-done = Sortie du terminal lue
# ensemblr_read_terminal_output as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-terminal-output-attempt = lire la sortie du terminal

# The timeline line while ensemblr_run_queued runs.
control-calls-run-queued-pending = Envoi du job
# The line once ensemblr_run_queued is done.
control-calls-run-queued-done = Job envoyé
# ensemblr_run_queued as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-run-queued-attempt = envoyer le job

# The timeline line while ensemblr_wait_for_job runs.
control-calls-wait-for-job-pending = Attente du job
# The line once ensemblr_wait_for_job is done.
control-calls-wait-for-job-done = Fin de l'attente du job
# ensemblr_wait_for_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-job-attempt = attendre le job

# The timeline line while ensemblr_cancel_job runs.
control-calls-cancel-job-pending = Annulation du job
# The line once ensemblr_cancel_job is done.
control-calls-cancel-job-done = Job annulé
# ensemblr_cancel_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-cancel-job-attempt = annuler le job

# The timeline line while ensemblr_open_tab runs.
control-calls-open-tab-pending = Ouverture de l'aperçu
# The line once ensemblr_open_tab is done.
control-calls-open-tab-done = Aperçu ouvert
# ensemblr_open_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-open-tab-attempt = ouvrir l'aperçu

# The timeline line while ensemblr_focus_tab runs.
control-calls-focus-tab-pending = Activation de l'onglet de discussion
# The line once ensemblr_focus_tab is done.
control-calls-focus-tab-done = Onglet de discussion activé
# ensemblr_focus_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-tab-attempt = activer l'onglet de discussion

# The timeline line while ensemblr_focus_dock_tab runs.
control-calls-focus-dock-tab-pending = Activation de l'onglet du dock
# The line once ensemblr_focus_dock_tab is done.
control-calls-focus-dock-tab-done = Onglet du dock activé
# ensemblr_focus_dock_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-dock-tab-attempt = activer l'onglet du dock

# The timeline line while ensemblr_focus_panel runs.
control-calls-focus-panel-pending = Affichage du panneau
# The line once ensemblr_focus_panel is done.
control-calls-focus-panel-done = Panneau affiché
# ensemblr_focus_panel as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-panel-attempt = afficher le panneau

# The timeline line while ensemblr_focus_workspace runs.
control-calls-focus-workspace-pending = Activation de l'espace de travail
# The line once ensemblr_focus_workspace is done.
control-calls-focus-workspace-done = Espace de travail activé
# ensemblr_focus_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-workspace-attempt = activer l'espace de travail

# The timeline line while ensemblr_create_workspace runs.
control-calls-create-workspace-pending = Création de l'espace de travail
# The line once ensemblr_create_workspace is done.
control-calls-create-workspace-done = Espace de travail créé
# ensemblr_create_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-create-workspace-attempt = créer l'espace de travail

# The timeline line while ensemblr_set_workspace_status runs.
control-calls-set-workspace-status-pending = Déplacement de l'espace de travail sur le tableau
# The line once ensemblr_set_workspace_status is done.
control-calls-set-workspace-status-done = Espace de travail déplacé sur le tableau
# ensemblr_set_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-workspace-status-attempt = déplacer l'espace de travail sur le tableau

# The timeline line while ensemblr_merge_pull_request runs.
control-calls-merge-pull-request-pending = Fusion de la pull request ou de la demande de fusion
# The line once ensemblr_merge_pull_request is done.
control-calls-merge-pull-request-done = Pull request ou demande de fusion fusionnée
# ensemblr_merge_pull_request as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-pull-request-attempt = fusionner la pull request ou la demande de fusion

# The timeline line while ensemblr_get_workspace_status runs.
control-calls-get-workspace-status-pending = Lecture du statut de l'espace de travail
# The line once ensemblr_get_workspace_status is done.
control-calls-get-workspace-status-done = Statut de l'espace de travail lu
# ensemblr_get_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-status-attempt = lire le statut de l'espace de travail
control-calls-get-linked-issue-pending = Lecture du ticket lié
control-calls-get-linked-issue-done = Ticket lié lu
control-calls-get-linked-issue-attempt = lire le ticket lié

# The timeline line while ensemblr_list_projects runs.
control-calls-list-projects-pending = Récupération des projets
# The line once ensemblr_list_projects is done.
control-calls-list-projects-done = Projets récupérés
# ensemblr_list_projects as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-projects-attempt = récupérer les projets

# The timeline line while ensemblr_list_workspaces runs.
control-calls-list-workspaces-pending = Récupération des espaces de travail
# The line once ensemblr_list_workspaces is done.
control-calls-list-workspaces-done = Espaces de travail récupérés
# ensemblr_list_workspaces as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-workspaces-attempt = récupérer les espaces de travail

# The timeline line while ensemblr_list_worktrees runs.
control-calls-list-worktrees-pending = Récupération des worktree enfants
# The line once ensemblr_list_worktrees is done.
control-calls-list-worktrees-done = Worktree enfants récupérés
# ensemblr_list_worktrees as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-worktrees-attempt = récupérer les worktree enfants

# The timeline line while ensemblr_merge_worktree runs.
control-calls-merge-worktree-pending = Fusion du worktree
# The line once ensemblr_merge_worktree is done.
control-calls-merge-worktree-done = Worktree fusionné
# ensemblr_merge_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-worktree-attempt = fusionner le worktree

# The timeline line while ensemblr_discard_worktree runs.
control-calls-discard-worktree-pending = Abandon du worktree
# The line once ensemblr_discard_worktree is done.
control-calls-discard-worktree-done = Worktree abandonné
# ensemblr_discard_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-discard-worktree-attempt = abandonner le worktree

# The timeline line while ensemblr_list_tabs runs.
control-calls-list-tabs-pending = Récupération des onglets de discussion
# The line once ensemblr_list_tabs is done.
control-calls-list-tabs-done = Onglets de discussion récupérés
# ensemblr_list_tabs as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-tabs-attempt = récupérer les onglets de discussion

# The timeline line while ensemblr_list_terminals runs.
control-calls-list-terminals-pending = Récupération des terminaux
# The line once ensemblr_list_terminals is done.
control-calls-list-terminals-done = Terminaux récupérés
# ensemblr_list_terminals as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-terminals-attempt = récupérer les terminaux

# The timeline line while ensemblr_set_name runs.
control-calls-set-name-pending = Renommage de l'onglet
# The line once ensemblr_set_name is done.
control-calls-set-name-done = Onglet renommé
# ensemblr_set_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-name-attempt = renommer l'onglet

# The timeline line while ensemblr_set_branch_name runs.
control-calls-set-branch-name-pending = Renommage de la branche
# The line once ensemblr_set_branch_name is done.
control-calls-set-branch-name-done = Branche renommée
# ensemblr_set_branch_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-branch-name-attempt = renommer la branche

# The timeline line while ensemblr_set_summary runs.
control-calls-set-summary-pending = Enregistrement du résumé de la session
# The line once ensemblr_set_summary is done.
control-calls-set-summary-done = Résumé de la session enregistré
# ensemblr_set_summary as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-summary-attempt = enregistrer le résumé de la session

# The timeline line while ensemblr_get_conversation_status runs.
control-calls-get-conversation-status-pending = Vérification du statut de la session
# The line once ensemblr_get_conversation_status is done.
control-calls-get-conversation-status-done = Statut de la session vérifié
# ensemblr_get_conversation_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-conversation-status-attempt = vérifier le statut de la session

# The timeline line while ensemblr_get_last_message runs.
control-calls-get-last-message-pending = Lecture du rapport
# The line once ensemblr_get_last_message is done.
control-calls-get-last-message-done = Rapport lu
# ensemblr_get_last_message as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-last-message-attempt = lire le rapport

# The timeline line while ensemblr_read_conversation runs.
control-calls-read-conversation-pending = Lecture de l'historique de la session
# The line once ensemblr_read_conversation is done.
control-calls-read-conversation-done = Historique de la session lu
# ensemblr_read_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-conversation-attempt = lire l'historique de la session

# The timeline line while ensemblr_get_workspace_diff runs.
control-calls-get-workspace-diff-pending = Lecture du diff de l'espace de travail
# The line once ensemblr_get_workspace_diff is done.
control-calls-get-workspace-diff-done = Diff de l'espace de travail lu
# ensemblr_get_workspace_diff as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-diff-attempt = lire le diff de l'espace de travail

# The timeline line while ensemblr_get_diff_comments runs.
control-calls-get-diff-comments-pending = Lecture des commentaires de revue
# The line once ensemblr_get_diff_comments is done.
control-calls-get-diff-comments-done = Commentaires de revue lus
# ensemblr_get_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-diff-comments-attempt = lire les commentaires de revue

# The timeline line while ensemblr_add_diff_comments runs.
control-calls-add-diff-comments-pending = Ajout de commentaires de revue
# The line once ensemblr_add_diff_comments is done.
control-calls-add-diff-comments-done = Commentaires de revue ajoutés
# ensemblr_add_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-add-diff-comments-attempt = ajouter des commentaires de revue

# The timeline line while ensemblr_resolve_diff_comments runs.
control-calls-resolve-diff-comments-pending = Résolution des commentaires de revue
# The line once ensemblr_resolve_diff_comments is done.
control-calls-resolve-diff-comments-done = Commentaires de revue résolus
# ensemblr_resolve_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-resolve-diff-comments-attempt = résoudre les commentaires de revue

# The timeline line while ensemblr_start_review runs.
control-calls-start-review-pending = Démarrage de la revue
# The line once ensemblr_start_review is done.
control-calls-start-review-done = Revue démarrée
# ensemblr_start_review as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-review-attempt = démarrer la revue

# The timeline line while ensemblr_linear_list_issues runs.
control-calls-linear-list-issues-pending = Récupération des tickets Linear
# The line once ensemblr_linear_list_issues is done.
control-calls-linear-list-issues-done = Tickets Linear récupérés
# ensemblr_linear_list_issues as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-list-issues-attempt = récupérer les tickets Linear

# The timeline line while ensemblr_linear_get_issue runs.
control-calls-linear-get-issue-pending = Lecture du ticket Linear
# The line once ensemblr_linear_get_issue is done.
control-calls-linear-get-issue-done = Ticket Linear lu
# ensemblr_linear_get_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-issue-attempt = lire le ticket Linear

# The timeline line while ensemblr_linear_get_metadata runs.
control-calls-linear-get-metadata-pending = Lecture des réglages Linear
# The line once ensemblr_linear_get_metadata is done.
control-calls-linear-get-metadata-done = Réglages Linear lus
# ensemblr_linear_get_metadata as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-metadata-attempt = lire les réglages Linear

# The timeline line while ensemblr_linear_create_comment runs.
control-calls-linear-create-comment-pending = Commentaire sur le ticket Linear
# The line once ensemblr_linear_create_comment is done.
control-calls-linear-create-comment-done = Ticket Linear commenté
# ensemblr_linear_create_comment as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-comment-attempt = commenter le ticket Linear

# The timeline line while ensemblr_linear_create_issue runs.
control-calls-linear-create-issue-pending = Création du ticket Linear
# The line once ensemblr_linear_create_issue is done.
control-calls-linear-create-issue-done = Ticket Linear créé
# ensemblr_linear_create_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-issue-attempt = créer le ticket Linear

# The timeline line while ensemblr_linear_update_issue runs.
control-calls-linear-update-issue-pending = Mise à jour du ticket Linear
# The line once ensemblr_linear_update_issue is done.
control-calls-linear-update-issue-done = Ticket Linear mis à jour
# ensemblr_linear_update_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-update-issue-attempt = mettre à jour le ticket Linear

# The timeline line while ensemblr_recall_memory runs.
control-calls-recall-memory-pending = Recherche dans la mémoire
# The line once ensemblr_recall_memory is done.
control-calls-recall-memory-done = Mémoire consultée
# ensemblr_recall_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-recall-memory-attempt = chercher dans la mémoire

# The timeline line while ensemblr_get_app_settings runs.
control-calls-get-app-settings-pending = Lecture des réglages de l'app
# The line once ensemblr_get_app_settings is done.
control-calls-get-app-settings-done = Réglages de l'app lus
# ensemblr_get_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-app-settings-attempt = lire les réglages de l'app

# The timeline line while ensemblr_update_app_settings runs.
control-calls-update-app-settings-pending = Mise à jour des réglages de l'app
# The line once ensemblr_update_app_settings is done.
control-calls-update-app-settings-done = Réglages de l'app mis à jour
# ensemblr_update_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-update-app-settings-attempt = mettre à jour les réglages de l'app

# The timeline line while ensemblr_ask_user_question runs.
control-calls-ask-user-question-pending = Envoi d'une question
# The line once ensemblr_ask_user_question is done.
control-calls-ask-user-question-done = Question posée
# ensemblr_ask_user_question as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-ask-user-question-attempt = vous poser une question

# The timeline line while ensemblr_exit_plan_mode runs.
control-calls-exit-plan-mode-pending = Soumission du plan
# The line once ensemblr_exit_plan_mode is done.
control-calls-exit-plan-mode-done = Plan soumis
# ensemblr_exit_plan_mode as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-exit-plan-mode-attempt = soumettre le plan

# The line of a failed call. $attempt is the action as the end of the sentence ("open Chat tab").
control-calls-failed = Échec : { $attempt }

# The line of a call the user stopped. $attempt is the action as the end of the sentence.
control-calls-stopped = Abandon : { $attempt }

# The line of a call the user refused. $attempt is the action as the end of the sentence.
control-calls-refused = Refusé : { $attempt }

# The timeline line while a peer Orchestrator starts.
control-calls-peer-pending = Démarrage d'un orchestrateur pair
# The line once a peer Orchestrator started.
control-calls-peer-done = Orchestrateur pair démarré
# Starting a peer Orchestrator as the end of "Couldn't …"; lowercase, no full stop.
control-calls-peer-attempt = démarrer un orchestrateur pair

# A Child worktree cut as the end of "Couldn't …"; lowercase.
control-calls-cut-attempt = créer

# A Child worktree merge as the end of "Couldn't …"; lowercase.
control-calls-merge-attempt = fusionner

# A Child worktree discard as the end of "Couldn't …"; lowercase.
control-calls-discard-attempt = abandonner

# The launch of a Session in a Child worktree which failed before it could be cut.
control-calls-cut-failed = Impossible de créer le worktree { $name }

# A discard that could not finish.
control-calls-discard-failed = Impossible d'abandonner le worktree { $name }

# The title was kept because the call could not change it.
control-calls-title-kept = Titre de l'onglet conservé

# The branch name was kept because the call could not change it.
control-calls-branch-kept = Nom de la branche conservé

# A focus call whose target could not be shown.
control-calls-focus-unavailable = Impossible d'afficher la cible

# A follow-up that waits for the chat to be ready.
control-calls-follow-up-deferred = Message de suivi en attente

# A terminal start that restarted the terminal.
control-calls-terminal-restarted = Terminal redémarré

# A terminal stop in progress.
control-calls-terminal-closing = Fermeture du terminal

# A terminal stop that finished.
control-calls-terminal-closed = Terminal fermé

# A review start that reused a review Session.
control-calls-review-reused = Session de revue réutilisée

# A question call whose questions got no answer.
control-calls-questions-unanswered = Questions sans réponse

# A job cancel for a job that already ended.
control-calls-job-already-finished = Déjà terminé

# A job cancel whose outcome isn't known.
control-calls-cancellation-status-unknown = Statut de l'annulation inconnu

# A job cancel that was requested.
control-calls-cancellation-requested = Annulation du job demandée

# A pull request merge that was queued.
control-calls-merge-queued = Fusion de la pull request ou de la demande de fusion mise en file

# A job that failed.
control-calls-job-failed = Job échoué

# A job that finished.
control-calls-job-finished = Job terminé

# A job that was queued.
control-calls-job-queued = Job mis en file

# A job that started.
control-calls-job-running = Job démarré

# A completed wait with some sub-agents settled and others still working. $settled and $pending are counts.
control-calls-settled-and-working = Terminés : { $settled } · en cours : { $pending }

# A completed wait: $count sub-agents settled.
control-calls-settled = Terminés : { $count }

# A completed wait: $count sub-agents still working.
control-calls-still-working = En cours : { $count }

# A wait that finished. $count is how many sub-agents it waited for.
control-calls-wait-done = { $count ->
    [one] Attente de { $count } sous-agent terminée
   *[other] Attente de { $count } sous-agents terminée
}

# A wait that failed. $count is how many sub-agents.
control-calls-wait-failed = { $count ->
    [one] Impossible d'attendre { $count } sous-agent
   *[other] Impossible d'attendre { $count } sous-agents
}

# A wait the user refused. $count is how many sub-agents.
control-calls-wait-refused = { $count ->
    [one] Refusé : attendre { $count } sous-agent
   *[other] Refusé : attendre { $count } sous-agents
}

# A wait the user stopped. $count is how many sub-agents.
control-calls-wait-stopped = { $count ->
    [one] Abandon : attendre { $count } sous-agent
   *[other] Abandon : attendre { $count } sous-agents
}

# A wait in progress. $count is how many sub-agents.
control-calls-wait-running = { $count ->
    [one] Attente de { $count } sous-agent
   *[other] Attente de { $count } sous-agents
}

# A failed job with its process exit code. $code is the number.
control-calls-exit-code = Code de sortie { $code }

# A count of models in a call's detail line. $count is the number.
control-calls-count-models = { $count ->
    [one] { $count } modèle
   *[other] { $count } modèles
}

# A count of scripts in a call's detail line. $count is the number.
# Same as English.
control-calls-count-scripts = { $count ->
    [one] { $count } script
   *[other] { $count } scripts
}

# A count of terminals in a call's detail line. $count is the number.
control-calls-count-terminals = { $count ->
    [one] { $count } terminal
   *[other] { $count } terminaux
}

# A count of Projects in a call's detail line. $count is the number.
control-calls-count-projects = { $count ->
    [one] { $count } projet
   *[other] { $count } projets
}

# A count of Workspaces in a call's detail line. $count is the number.
control-calls-count-workspaces = { $count ->
    [one] { $count } espace de travail
   *[other] { $count } espaces de travail
}

# A count of Child worktrees in a call's detail line. $count is the number.
control-calls-count-worktrees = { $count ->
    [one] { $count } worktree enfant
   *[other] { $count } worktree enfants
}

# A count of tabs in a call's detail line. $count is the number.
control-calls-count-tabs = { $count ->
    [one] { $count } onglet
   *[other] { $count } onglets
}

# A count of files in a call's detail line. $count is the number.
control-calls-count-files = { $count ->
    [one] { $count } fichier
   *[other] { $count } fichiers
}

# A count of comments in a call's detail line. $count is the number.
control-calls-count-comments = { $count ->
    [one] { $count } commentaire
   *[other] { $count } commentaires
}

# A count of questions in a call's detail line. $count is the number.
# Same as English.
control-calls-count-questions = { $count ->
    [one] { $count } question
   *[other] { $count } questions
}

# A count of issues in a call's detail line. $count is the number.
control-calls-count-issues = { $count ->
    [one] { $count } ticket
   *[other] { $count } tickets
}

# A count of teams in a call's detail line. $count is the number.
control-calls-count-teams = { $count ->
    [one] { $count } équipe
   *[other] { $count } équipes
}

# A count of entries in a call's detail line. $count is the number.
control-calls-count-entries = { $count ->
    [one] { $count } entrée
   *[other] { $count } entrées
}

# A count of jobs in a call's detail line. $count is the number.
# Same as English.
control-calls-count-jobs = { $count ->
    [one] { $count } job
   *[other] { $count } jobs
}

# The Setup script, as a terminal's kind.
control-calls-setup-script = Script d'installation

# A Run script, as a terminal's kind.
control-calls-run-script = Script d'exécution

# A shell, as a terminal's kind.
# Same as English.
control-calls-shell = Shell

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-general = Général

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-models = Modèles

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-providers = Fournisseurs

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-git = Git

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-appearance = Apparence

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-concierge = Concierge

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-experimental = Expérimental

control-calls-kaneo-list-issues-pending = Récupération des tickets Kaneo
control-calls-kaneo-list-issues-done = Tickets Kaneo récupérés
control-calls-kaneo-list-issues-attempt = récupérer les tickets Kaneo
control-calls-kaneo-get-issue-pending = Lecture du ticket Kaneo
control-calls-kaneo-get-issue-done = Ticket Kaneo lu
control-calls-kaneo-get-issue-attempt = lire le ticket Kaneo
control-calls-kaneo-get-metadata-pending = Lecture des réglages Kaneo
control-calls-kaneo-get-metadata-done = Réglages Kaneo lus
control-calls-kaneo-get-metadata-attempt = lire les réglages Kaneo
control-calls-kaneo-create-comment-pending = Commentaire sur le ticket Kaneo
control-calls-kaneo-create-comment-done = Ticket Kaneo commenté
control-calls-kaneo-create-comment-attempt = commenter le ticket Kaneo
control-calls-kaneo-create-issue-pending = Création du ticket Kaneo
control-calls-kaneo-create-issue-done = Ticket Kaneo créé
control-calls-kaneo-create-issue-attempt = créer le ticket Kaneo
control-calls-kaneo-update-issue-pending = Mise à jour du ticket Kaneo
control-calls-kaneo-update-issue-done = Ticket Kaneo mis à jour
control-calls-kaneo-update-issue-attempt = mettre à jour le ticket Kaneo

# The timeline line while ensemblr_save_memory runs.
control-calls-save-memory-pending = Enregistrement d’un souvenir

# The line once ensemblr_save_memory is done.
control-calls-save-memory-done = Souvenir enregistré

# ensemblr_save_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-save-memory-attempt = enregistrer un souvenir

# The timeline line while ensemblr_delete_memory runs.
control-calls-delete-memory-pending = Suppression d’un souvenir

# The line once ensemblr_delete_memory is done.
control-calls-delete-memory-done = Souvenir supprimé

# ensemblr_delete_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-delete-memory-attempt = supprimer un souvenir

# The line once a save replaced an older memory.
control-calls-memory-updated = Souvenir mis à jour

# A count of memories in a call’s detail line. $count is the number.
control-calls-count-memories = { $count ->
    [one] { $count } souvenir
   *[other] { $count } souvenirs
}
