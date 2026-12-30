## The Control layer's timeline lines: what each Ensemblr tool call says while it runs, when it is done and as the end of "Couldn't …".

# The timeline line while ensemblr_spawn_chat_tab runs.
control-calls-spawn-chat-tab-pending = Apertura scheda della chat
# The line once ensemblr_spawn_chat_tab is done.
control-calls-spawn-chat-tab-done = Scheda della chat aperta
# ensemblr_spawn_chat_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-spawn-chat-tab-attempt = aprire una scheda della chat

# The timeline line while ensemblr_start_conversation runs.
control-calls-start-conversation-pending = Avvio del sottoagente
# The line once ensemblr_start_conversation is done.
control-calls-start-conversation-done = Sottoagente avviato
# ensemblr_start_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-conversation-attempt = avviare un sottoagente

# The timeline line while ensemblr_send_follow_up runs.
control-calls-send-follow-up-pending = Invio del messaggio successivo
# The line once ensemblr_send_follow_up is done.
control-calls-send-follow-up-done = Messaggio successivo inviato
# ensemblr_send_follow_up as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-send-follow-up-attempt = inviare il messaggio successivo

# The timeline line while ensemblr_wait_for_agents runs.
control-calls-wait-for-agents-pending = Attesa dei sottoagenti
# The line once ensemblr_wait_for_agents is done.
control-calls-wait-for-agents-done = Attesa dei sottoagenti terminata
# ensemblr_wait_for_agents as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-agents-attempt = attendere i sottoagenti

# The timeline line while ensemblr_notify_orchestrator runs.
control-calls-notify-orchestrator-pending = Notifica all’orchestratore
# The line once ensemblr_notify_orchestrator is done.
control-calls-notify-orchestrator-done = Orchestratore avvisato
# ensemblr_notify_orchestrator as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-notify-orchestrator-attempt = avvisare l’orchestratore

# The timeline line while ensemblr_message_concierge runs.
control-calls-message-concierge-pending = Invio messaggio a Concierge
# The line once ensemblr_message_concierge is done.
control-calls-message-concierge-done = Messaggio inviato a Concierge
# ensemblr_message_concierge as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-message-concierge-attempt = scrivere a Concierge

# The timeline line while ensemblr_list_models runs.
control-calls-list-models-pending = Caricamento elenco modelli
# The line once ensemblr_list_models is done.
control-calls-list-models-done = Elenco modelli caricato
# ensemblr_list_models as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-models-attempt = elencare i modelli

# The timeline line while ensemblr_close_tab runs.
control-calls-close-tab-pending = Chiusura scheda
# The line once ensemblr_close_tab is done.
control-calls-close-tab-done = Scheda chiusa
# ensemblr_close_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-close-tab-attempt = chiudere la scheda

# The timeline line while ensemblr_start_terminal runs.
control-calls-start-terminal-pending = Avvio terminale
# The line once ensemblr_start_terminal is done.
control-calls-start-terminal-done = Terminale avviato
# ensemblr_start_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-terminal-attempt = avviare un terminale

# The timeline line while ensemblr_list_run_scripts runs.
control-calls-list-run-scripts-pending = Caricamento elenco script di esecuzione
# The line once ensemblr_list_run_scripts is done.
control-calls-list-run-scripts-done = Elenco script di esecuzione caricato
# ensemblr_list_run_scripts as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-run-scripts-attempt = elencare gli script di esecuzione

# The timeline line while ensemblr_stop_terminal runs.
control-calls-stop-terminal-pending = Arresto terminale
# The line once ensemblr_stop_terminal is done.
control-calls-stop-terminal-done = Terminale fermato
# ensemblr_stop_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-stop-terminal-attempt = fermare il terminale

# The timeline line while ensemblr_write_terminal runs.
control-calls-write-terminal-pending = Scrittura nel terminale
# The line once ensemblr_write_terminal is done.
control-calls-write-terminal-done = Scrittura nel terminale completata
# ensemblr_write_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-write-terminal-attempt = scrivere nel terminale

# The timeline line while ensemblr_read_terminal_output runs.
control-calls-read-terminal-output-pending = Lettura output del terminale
# The line once ensemblr_read_terminal_output is done.
control-calls-read-terminal-output-done = Output del terminale letto
# ensemblr_read_terminal_output as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-terminal-output-attempt = leggere l’output del terminale

# The timeline line while ensemblr_run_queued runs.
control-calls-run-queued-pending = Invio del processo
# The line once ensemblr_run_queued is done.
control-calls-run-queued-done = Processo inviato
# ensemblr_run_queued as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-run-queued-attempt = inviare il processo

# The timeline line while ensemblr_wait_for_job runs.
control-calls-wait-for-job-pending = Attesa del processo
# The line once ensemblr_wait_for_job is done.
control-calls-wait-for-job-done = Attesa del processo terminata
# ensemblr_wait_for_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-job-attempt = attendere il processo

# The timeline line while ensemblr_cancel_job runs.
control-calls-cancel-job-pending = Annullamento del processo
# The line once ensemblr_cancel_job is done.
control-calls-cancel-job-done = Processo annullato
# ensemblr_cancel_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-cancel-job-attempt = annullare il processo

# The timeline line while ensemblr_open_tab runs.
control-calls-open-tab-pending = Apertura anteprima
# The line once ensemblr_open_tab is done.
control-calls-open-tab-done = Anteprima aperta
# ensemblr_open_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-open-tab-attempt = aprire l’anteprima

# The timeline line while ensemblr_focus_tab runs.
control-calls-focus-tab-pending = Passaggio alla scheda della chat
# The line once ensemblr_focus_tab is done.
control-calls-focus-tab-done = Scheda della chat in primo piano
# ensemblr_focus_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-tab-attempt = portare in primo piano la scheda della chat

# The timeline line while ensemblr_focus_dock_tab runs.
control-calls-focus-dock-tab-pending = Passaggio alla scheda del dock
# The line once ensemblr_focus_dock_tab is done.
control-calls-focus-dock-tab-done = Scheda del dock in primo piano
# ensemblr_focus_dock_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-dock-tab-attempt = portare in primo piano la scheda del dock

# The timeline line while ensemblr_focus_panel runs.
control-calls-focus-panel-pending = Passaggio al pannello
# The line once ensemblr_focus_panel is done.
control-calls-focus-panel-done = Pannello in primo piano
# ensemblr_focus_panel as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-panel-attempt = portare in primo piano il pannello

# The timeline line while ensemblr_focus_workspace runs.
control-calls-focus-workspace-pending = Passaggio allo spazio di lavoro
# The line once ensemblr_focus_workspace is done.
control-calls-focus-workspace-done = Spazio di lavoro in primo piano
# ensemblr_focus_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-workspace-attempt = passare allo spazio di lavoro

# The timeline line while ensemblr_create_workspace runs.
control-calls-create-workspace-pending = Creazione spazio di lavoro
# The line once ensemblr_create_workspace is done.
control-calls-create-workspace-done = Spazio di lavoro creato
# ensemblr_create_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-create-workspace-attempt = creare uno spazio di lavoro

# The timeline line while ensemblr_set_workspace_status runs.
control-calls-set-workspace-status-pending = Spostamento spazio di lavoro sulla bacheca
# The line once ensemblr_set_workspace_status is done.
control-calls-set-workspace-status-done = Spazio di lavoro spostato sulla bacheca
# ensemblr_set_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-workspace-status-attempt = spostare lo spazio di lavoro sulla bacheca

# The timeline line while ensemblr_merge_pull_request runs.
control-calls-merge-pull-request-pending = Merge della pull request o richiesta di merge in corso
# The line once ensemblr_merge_pull_request is done.
control-calls-merge-pull-request-done = Pull request o richiesta di merge unita
# ensemblr_merge_pull_request as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-pull-request-attempt = unire la pull request o richiesta di merge

# The timeline line while ensemblr_get_workspace_status runs.
control-calls-get-workspace-status-pending = Lettura stato dello spazio di lavoro
# The line once ensemblr_get_workspace_status is done.
control-calls-get-workspace-status-done = Stato dello spazio di lavoro letto
# ensemblr_get_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-status-attempt = leggere lo stato dello spazio di lavoro
control-calls-get-linked-issue-pending = Lettura issue collegata
control-calls-get-linked-issue-done = Issue collegata letta
control-calls-get-linked-issue-attempt = leggere l’issue collegata

# The timeline line while ensemblr_list_projects runs.
control-calls-list-projects-pending = Caricamento elenco progetti
# The line once ensemblr_list_projects is done.
control-calls-list-projects-done = Elenco progetti caricato
# ensemblr_list_projects as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-projects-attempt = elencare i progetti

# The timeline line while ensemblr_list_workspaces runs.
control-calls-list-workspaces-pending = Caricamento elenco spazi di lavoro
# The line once ensemblr_list_workspaces is done.
control-calls-list-workspaces-done = Elenco spazi di lavoro caricato
# ensemblr_list_workspaces as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-workspaces-attempt = elencare gli spazi di lavoro

# The timeline line while ensemblr_list_worktrees runs.
control-calls-list-worktrees-pending = Caricamento elenco worktree figli
# The line once ensemblr_list_worktrees is done.
control-calls-list-worktrees-done = Elenco worktree figli caricato
# ensemblr_list_worktrees as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-worktrees-attempt = elencare i worktree figli

# The timeline line while ensemblr_merge_worktree runs.
control-calls-merge-worktree-pending = Merge del worktree in corso
# The line once ensemblr_merge_worktree is done.
control-calls-merge-worktree-done = Worktree unito
# ensemblr_merge_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-worktree-attempt = unire il worktree

# The timeline line while ensemblr_discard_worktree runs.
control-calls-discard-worktree-pending = Rimozione del worktree
# The line once ensemblr_discard_worktree is done.
control-calls-discard-worktree-done = Worktree scartato
# ensemblr_discard_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-discard-worktree-attempt = scartare il worktree

# The timeline line while ensemblr_list_tabs runs.
control-calls-list-tabs-pending = Caricamento elenco schede della chat
# The line once ensemblr_list_tabs is done.
control-calls-list-tabs-done = Elenco schede della chat caricato
# ensemblr_list_tabs as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-tabs-attempt = elencare le schede della chat

# The timeline line while ensemblr_list_terminals runs.
control-calls-list-terminals-pending = Caricamento elenco terminali
# The line once ensemblr_list_terminals is done.
control-calls-list-terminals-done = Elenco terminali caricato
# ensemblr_list_terminals as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-terminals-attempt = elencare i terminali

# The timeline line while ensemblr_set_name runs.
control-calls-set-name-pending = Rinomina scheda
# The line once ensemblr_set_name is done.
control-calls-set-name-done = Scheda rinominata
# ensemblr_set_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-name-attempt = rinominare la scheda

# The timeline line while ensemblr_set_branch_name runs.
control-calls-set-branch-name-pending = Rinomina branch
# The line once ensemblr_set_branch_name is done.
control-calls-set-branch-name-done = Branch rinominato
# ensemblr_set_branch_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-branch-name-attempt = rinominare il branch

# The timeline line while ensemblr_set_summary runs.
control-calls-set-summary-pending = Salvataggio riepilogo della sessione
# The line once ensemblr_set_summary is done.
control-calls-set-summary-done = Riepilogo della sessione salvato
# ensemblr_set_summary as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-summary-attempt = salvare il riepilogo della sessione

# The timeline line while ensemblr_get_conversation_status runs.
control-calls-get-conversation-status-pending = Verifica stato della sessione
# The line once ensemblr_get_conversation_status is done.
control-calls-get-conversation-status-done = Stato della sessione verificato
# ensemblr_get_conversation_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-conversation-status-attempt = verificare lo stato della sessione

# The timeline line while ensemblr_get_last_message runs.
control-calls-get-last-message-pending = Lettura rapporto
# The line once ensemblr_get_last_message is done.
control-calls-get-last-message-done = Rapporto letto
# ensemblr_get_last_message as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-last-message-attempt = leggere il rapporto

# The timeline line while ensemblr_read_conversation runs.
control-calls-read-conversation-pending = Lettura cronologia della sessione
# The line once ensemblr_read_conversation is done.
control-calls-read-conversation-done = Cronologia della sessione letta
# ensemblr_read_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-conversation-attempt = leggere la cronologia della sessione

# The timeline line while ensemblr_get_workspace_diff runs.
control-calls-get-workspace-diff-pending = Lettura diff dello spazio di lavoro
# The line once ensemblr_get_workspace_diff is done.
control-calls-get-workspace-diff-done = Diff dello spazio di lavoro letto
# ensemblr_get_workspace_diff as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-diff-attempt = leggere il diff dello spazio di lavoro

# The timeline line while ensemblr_get_diff_comments runs.
control-calls-get-diff-comments-pending = Lettura commenti di revisione
# The line once ensemblr_get_diff_comments is done.
control-calls-get-diff-comments-done = Commenti di revisione letti
# ensemblr_get_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-diff-comments-attempt = leggere i commenti di revisione

# The timeline line while ensemblr_add_diff_comments runs.
control-calls-add-diff-comments-pending = Aggiunta commenti di revisione
# The line once ensemblr_add_diff_comments is done.
control-calls-add-diff-comments-done = Commenti di revisione aggiunti
# ensemblr_add_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-add-diff-comments-attempt = aggiungere commenti di revisione

# The timeline line while ensemblr_resolve_diff_comments runs.
control-calls-resolve-diff-comments-pending = Risoluzione commenti di revisione
# The line once ensemblr_resolve_diff_comments is done.
control-calls-resolve-diff-comments-done = Commenti di revisione risolti
# ensemblr_resolve_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-resolve-diff-comments-attempt = risolvere i commenti di revisione

# The timeline line while ensemblr_start_review runs.
control-calls-start-review-pending = Avvio revisione
# The line once ensemblr_start_review is done.
control-calls-start-review-done = Revisione avviata
# ensemblr_start_review as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-review-attempt = avviare una revisione

# The timeline line while ensemblr_linear_list_issues runs.
control-calls-linear-list-issues-pending = Caricamento elenco issue Linear
# The line once ensemblr_linear_list_issues is done.
control-calls-linear-list-issues-done = Elenco issue Linear caricato
# ensemblr_linear_list_issues as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-list-issues-attempt = elencare le issue Linear

# The timeline line while ensemblr_linear_get_issue runs.
control-calls-linear-get-issue-pending = Lettura issue Linear
# The line once ensemblr_linear_get_issue is done.
control-calls-linear-get-issue-done = Issue Linear letta
# ensemblr_linear_get_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-issue-attempt = leggere l’issue Linear

# The timeline line while ensemblr_linear_get_metadata runs.
control-calls-linear-get-metadata-pending = Lettura impostazioni Linear
# The line once ensemblr_linear_get_metadata is done.
control-calls-linear-get-metadata-done = Impostazioni Linear lette
# ensemblr_linear_get_metadata as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-metadata-attempt = leggere le impostazioni di Linear

# The timeline line while ensemblr_linear_create_comment runs.
control-calls-linear-create-comment-pending = Invio commento su issue Linear
# The line once ensemblr_linear_create_comment is done.
control-calls-linear-create-comment-done = Commento su issue Linear inviato
# ensemblr_linear_create_comment as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-comment-attempt = commentare un’issue Linear

# The timeline line while ensemblr_linear_create_issue runs.
control-calls-linear-create-issue-pending = Creazione issue Linear
# The line once ensemblr_linear_create_issue is done.
control-calls-linear-create-issue-done = Issue Linear creata
# ensemblr_linear_create_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-issue-attempt = creare un’issue Linear

# The timeline line while ensemblr_linear_update_issue runs.
control-calls-linear-update-issue-pending = Aggiornamento issue Linear
# The line once ensemblr_linear_update_issue is done.
control-calls-linear-update-issue-done = Issue Linear aggiornata
# ensemblr_linear_update_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-update-issue-attempt = aggiornare un’issue Linear

# The timeline line while ensemblr_recall_memory runs.
control-calls-recall-memory-pending = Ricerca nella memoria
# The line once ensemblr_recall_memory is done.
control-calls-recall-memory-done = Ricerca nella memoria completata
# ensemblr_recall_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-recall-memory-attempt = cercare nella memoria

# The timeline line while ensemblr_get_app_settings runs.
control-calls-get-app-settings-pending = Lettura impostazioni dell’app
# The line once ensemblr_get_app_settings is done.
control-calls-get-app-settings-done = Impostazioni dell’app lette
# ensemblr_get_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-app-settings-attempt = leggere le impostazioni dell’app

# The timeline line while ensemblr_update_app_settings runs.
control-calls-update-app-settings-pending = Aggiornamento impostazioni dell’app
# The line once ensemblr_update_app_settings is done.
control-calls-update-app-settings-done = Impostazioni dell’app aggiornate
# ensemblr_update_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-update-app-settings-attempt = aggiornare le impostazioni dell’app

# The timeline line while ensemblr_ask_user_question runs.
control-calls-ask-user-question-pending = Domanda per te
# The line once ensemblr_ask_user_question is done.
control-calls-ask-user-question-done = Domanda inviata
# ensemblr_ask_user_question as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-ask-user-question-attempt = farti una domanda

# The timeline line while ensemblr_exit_plan_mode runs.
control-calls-exit-plan-mode-pending = Invio piano
# The line once ensemblr_exit_plan_mode is done.
control-calls-exit-plan-mode-done = Piano inviato
# ensemblr_exit_plan_mode as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-exit-plan-mode-attempt = inviare il piano

# The line of a failed call. $attempt is the action as the end of the sentence ("open Chat tab").
control-calls-failed = Impossibile { $attempt }

# The line of a call the user stopped. $attempt is the action as the end of the sentence.
control-calls-stopped = Interrotto il tentativo di { $attempt }

# The line of a call the user refused. $attempt is the action as the end of the sentence.
control-calls-refused = Operazione non eseguita: { $attempt }

# The timeline line while a peer Orchestrator starts.
control-calls-peer-pending = Avvio orchestratore alla pari
# The line once a peer Orchestrator started.
control-calls-peer-done = Orchestratore alla pari avviato
# Starting a peer Orchestrator as the end of "Couldn't …"; lowercase, no full stop.
control-calls-peer-attempt = avviare un orchestratore alla pari

# A Child worktree cut as the end of "Couldn't …"; lowercase.
control-calls-cut-attempt = creare

# A Child worktree merge as the end of "Couldn't …"; lowercase.
control-calls-merge-attempt = unire

# A Child worktree discard as the end of "Couldn't …"; lowercase.
control-calls-discard-attempt = scartare

# The launch of a Session in a Child worktree which failed before it could be cut. $name is the worktree's name.
control-calls-cut-failed = Impossibile creare il worktree { $name }

# A discard that could not finish. $name is the worktree's name.
control-calls-discard-failed = Impossibile scartare il worktree { $name }

# The title was kept because the call could not change it.
control-calls-title-kept = Titolo della scheda mantenuto

# The branch name was kept because the call could not change it.
control-calls-branch-kept = Nome del branch mantenuto

# A focus call whose target could not be shown.
control-calls-focus-unavailable = Impossibile mostrare l’elemento richiesto

# A follow-up that waits for the chat to be ready.
control-calls-follow-up-deferred = Messaggio successivo in attesa

# A terminal start that restarted the terminal.
control-calls-terminal-restarted = Terminale riavviato

# A terminal stop in progress.
control-calls-terminal-closing = Chiusura terminale

# A terminal stop that finished.
control-calls-terminal-closed = Terminale chiuso

# A review start that reused a review Session.
control-calls-review-reused = Sessione di revisione riutilizzata

# A question call whose questions got no answer.
control-calls-questions-unanswered = Domande senza risposta

# A job cancel for a job that already ended.
control-calls-job-already-finished = Già terminato

# A job cancel whose outcome isn't known.
control-calls-cancellation-status-unknown = Esito dell’annullamento sconosciuto

# A job cancel that was requested.
control-calls-cancellation-requested = Annullamento del processo richiesto

# A pull request merge that was queued.
control-calls-merge-queued = Merge della pull request o richiesta di merge in coda

# A job that failed.
control-calls-job-failed = Processo non riuscito

# A job that finished.
control-calls-job-finished = Processo terminato

# A job that was queued.
control-calls-job-queued = Processo in coda

# A job that started.
control-calls-job-running = Processo avviato

# A completed wait with some sub-agents settled and others still working. $settled and $pending are counts.
control-calls-settled-and-working = { $settled } terminati · { $pending } ancora al lavoro

# A completed wait: $count sub-agents settled.
control-calls-settled = { $count } terminati

# A completed wait: $count sub-agents still working.
control-calls-still-working = { $count } ancora al lavoro

# A wait that finished. $count is how many sub-agents it waited for.
control-calls-wait-done = { $count ->
    [one] Atteso { $count } sottoagente
   *[other] Attesi { $count } sottoagenti
}

# A wait that failed. $count is how many sub-agents.
control-calls-wait-failed = { $count ->
    [one] Impossibile attendere { $count } sottoagente
   *[other] Impossibile attendere { $count } sottoagenti
}

# A wait the user refused. $count is how many sub-agents.
control-calls-wait-refused = { $count ->
    [one] Non è stato atteso { $count } sottoagente
   *[other] Non sono stati attesi { $count } sottoagenti
}

# A wait the user stopped. $count is how many sub-agents.
control-calls-wait-stopped = { $count ->
    [one] Attesa interrotta per { $count } sottoagente
   *[other] Attesa interrotta per { $count } sottoagenti
}

# A wait in progress. $count is how many sub-agents.
control-calls-wait-running = { $count ->
    [one] In attesa di { $count } sottoagente
   *[other] In attesa di { $count } sottoagenti
}

# A failed job with its process exit code. $code is the number.
control-calls-exit-code = Codice di uscita { $code }

# A count of models in a call's detail line. $count is the number.
control-calls-count-models = { $count ->
    [one] { $count } modello
   *[other] { $count } modelli
}

# A count of scripts in a call's detail line. $count is the number.
control-calls-count-scripts = { $count ->
    [one] { $count } script
   *[other] { $count } script
}

# A count of terminals in a call's detail line. $count is the number.
control-calls-count-terminals = { $count ->
    [one] { $count } terminale
   *[other] { $count } terminali
}

# A count of Projects in a call's detail line. $count is the number.
control-calls-count-projects = { $count ->
    [one] { $count } progetto
   *[other] { $count } progetti
}

# A count of Workspaces in a call's detail line. $count is the number.
control-calls-count-workspaces = { $count ->
    [one] { $count } spazio di lavoro
   *[other] { $count } spazi di lavoro
}

# A count of Child worktrees in a call's detail line. $count is the number.
control-calls-count-worktrees = { $count ->
    [one] { $count } worktree figlio
   *[other] { $count } worktree figli
}

# A count of tabs in a call's detail line. $count is the number.
control-calls-count-tabs = { $count ->
    [one] { $count } scheda
   *[other] { $count } schede
}

# A count of files in a call's detail line. $count is the number.
control-calls-count-files = { $count ->
    [one] { $count } file
   *[other] { $count } file
}

# A count of comments in a call's detail line. $count is the number.
control-calls-count-comments = { $count ->
    [one] { $count } commento
   *[other] { $count } commenti
}

# A count of questions in a call's detail line. $count is the number.
control-calls-count-questions = { $count ->
    [one] { $count } domanda
   *[other] { $count } domande
}

# A count of issues in a call's detail line. $count is the number.
control-calls-count-issues = { $count ->
    [one] { $count } issue
   *[other] { $count } issue
}

# A count of teams in a call's detail line. $count is the number.
control-calls-count-teams = { $count ->
    [one] { $count } team
   *[other] { $count } team
}

# A count of entries in a call's detail line. $count is the number.
control-calls-count-entries = { $count ->
    [one] { $count } voce
   *[other] { $count } voci
}

# A count of jobs in a call's detail line. $count is the number.
control-calls-count-jobs = { $count ->
    [one] { $count } processo
   *[other] { $count } processi
}

# The Setup script, as a terminal's kind.
control-calls-setup-script = Script di configurazione

# A Run script, as a terminal's kind.
control-calls-run-script = Script di esecuzione

# A shell, as a terminal's kind.
# Same as English.
control-calls-shell = Shell

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-general = Generali

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-models = Modelli

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-providers = Provider

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-git = Git

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-appearance = Aspetto

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-concierge = Concierge

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-experimental = Sperimentali

control-calls-kaneo-list-issues-pending = Caricamento elenco issue Kaneo
control-calls-kaneo-list-issues-done = Elenco issue Kaneo caricato
control-calls-kaneo-list-issues-attempt = elencare le issue Kaneo
control-calls-kaneo-get-issue-pending = Lettura issue Kaneo
control-calls-kaneo-get-issue-done = Issue Kaneo letta
control-calls-kaneo-get-issue-attempt = leggere l’issue Kaneo
control-calls-kaneo-get-metadata-pending = Lettura impostazioni Kaneo
control-calls-kaneo-get-metadata-done = Impostazioni Kaneo lette
control-calls-kaneo-get-metadata-attempt = leggere le impostazioni di Kaneo
control-calls-kaneo-create-comment-pending = Invio commento su issue Kaneo
control-calls-kaneo-create-comment-done = Commento su issue Kaneo inviato
control-calls-kaneo-create-comment-attempt = commentare un’issue Kaneo
control-calls-kaneo-create-issue-pending = Creazione issue Kaneo
control-calls-kaneo-create-issue-done = Issue Kaneo creata
control-calls-kaneo-create-issue-attempt = creare un’issue Kaneo
control-calls-kaneo-update-issue-pending = Aggiornamento issue Kaneo
control-calls-kaneo-update-issue-done = Issue Kaneo aggiornata
control-calls-kaneo-update-issue-attempt = aggiornare un’issue Kaneo

# The timeline line while ensemblr_save_memory runs.
control-calls-save-memory-pending = Salvataggio di un ricordo

# The line once ensemblr_save_memory is done.
control-calls-save-memory-done = Ricordo salvato

# ensemblr_save_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-save-memory-attempt = salvare un ricordo

# The timeline line while ensemblr_delete_memory runs.
control-calls-delete-memory-pending = Eliminazione di un ricordo

# The line once ensemblr_delete_memory is done.
control-calls-delete-memory-done = Ricordo eliminato

# ensemblr_delete_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-delete-memory-attempt = eliminare un ricordo

# The line once a save replaced an older memory.
control-calls-memory-updated = Ricordo aggiornato

# A count of memories in a call’s detail line. $count is the number.
control-calls-count-memories = { $count ->
    [one] { $count } ricordo
   *[other] { $count } ricordi
}
