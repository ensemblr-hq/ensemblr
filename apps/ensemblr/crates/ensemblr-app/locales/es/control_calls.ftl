## The Control layer's timeline lines: what each Ensemblr tool call says while it runs, when it is done and as the end of "Couldn't …".

# The timeline line while ensemblr_spawn_chat_tab runs.
control-calls-spawn-chat-tab-pending = Abriendo pestaña de chat
# The line once ensemblr_spawn_chat_tab is done.
control-calls-spawn-chat-tab-done = Se abrió la pestaña de chat
# ensemblr_spawn_chat_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-spawn-chat-tab-attempt = abrir la pestaña de chat

# The timeline line while ensemblr_start_conversation runs.
control-calls-start-conversation-pending = Iniciando subagente
# The line once ensemblr_start_conversation is done.
control-calls-start-conversation-done = Se inició el subagente
# ensemblr_start_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-conversation-attempt = iniciar el subagente

# The timeline line while ensemblr_send_follow_up runs.
control-calls-send-follow-up-pending = Enviando otro mensaje
# The line once ensemblr_send_follow_up is done.
control-calls-send-follow-up-done = Se envió otro mensaje
# ensemblr_send_follow_up as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-send-follow-up-attempt = enviar otro mensaje

# The timeline line while ensemblr_wait_for_agents runs.
control-calls-wait-for-agents-pending = Esperando a los subagentes
# The line once ensemblr_wait_for_agents is done.
control-calls-wait-for-agents-done = Terminó la espera de los subagentes
# ensemblr_wait_for_agents as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-agents-attempt = esperar a los subagentes

# The timeline line while ensemblr_notify_orchestrator runs.
control-calls-notify-orchestrator-pending = Avisando al orquestador
# The line once ensemblr_notify_orchestrator is done.
control-calls-notify-orchestrator-done = Se avisó al orquestador
# ensemblr_notify_orchestrator as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-notify-orchestrator-attempt = avisar al orquestador

# The timeline line while ensemblr_message_concierge runs.
control-calls-message-concierge-pending = Enviando mensaje a Concierge
# The line once ensemblr_message_concierge is done.
control-calls-message-concierge-done = Se envió el mensaje a Concierge
# ensemblr_message_concierge as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-message-concierge-attempt = enviar el mensaje a Concierge

# The timeline line while ensemblr_list_models runs.
control-calls-list-models-pending = Consultando modelos
# The line once ensemblr_list_models is done.
control-calls-list-models-done = Se consultaron los modelos
# ensemblr_list_models as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-models-attempt = consultar los modelos

# The timeline line while ensemblr_close_tab runs.
control-calls-close-tab-pending = Cerrando pestaña
# The line once ensemblr_close_tab is done.
control-calls-close-tab-done = Se cerró la pestaña
# ensemblr_close_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-close-tab-attempt = cerrar la pestaña

# The timeline line while ensemblr_start_terminal runs.
control-calls-start-terminal-pending = Iniciando terminal
# The line once ensemblr_start_terminal is done.
control-calls-start-terminal-done = Se inició la terminal
# ensemblr_start_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-terminal-attempt = iniciar la terminal

# The timeline line while ensemblr_list_run_scripts runs.
control-calls-list-run-scripts-pending = Consultando scripts de ejecución
# The line once ensemblr_list_run_scripts is done.
control-calls-list-run-scripts-done = Se consultaron los scripts de ejecución
# ensemblr_list_run_scripts as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-run-scripts-attempt = consultar los scripts de ejecución

# The timeline line while ensemblr_stop_terminal runs.
control-calls-stop-terminal-pending = Deteniendo terminal
# The line once ensemblr_stop_terminal is done.
control-calls-stop-terminal-done = Se detuvo la terminal
# ensemblr_stop_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-stop-terminal-attempt = detener la terminal

# The timeline line while ensemblr_write_terminal runs.
control-calls-write-terminal-pending = Escribiendo en la terminal
# The line once ensemblr_write_terminal is done.
control-calls-write-terminal-done = Se escribió en la terminal
# ensemblr_write_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-write-terminal-attempt = escribir en la terminal

# The timeline line while ensemblr_read_terminal_output runs.
control-calls-read-terminal-output-pending = Leyendo la salida de la terminal
# The line once ensemblr_read_terminal_output is done.
control-calls-read-terminal-output-done = Se leyó la salida de la terminal
# ensemblr_read_terminal_output as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-terminal-output-attempt = leer la salida de la terminal

# The timeline line while ensemblr_run_queued runs.
control-calls-run-queued-pending = Poniendo el trabajo en cola
# The line once ensemblr_run_queued is done.
control-calls-run-queued-done = Se puso el trabajo en cola
# ensemblr_run_queued as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-run-queued-attempt = poner el trabajo en cola

# The timeline line while ensemblr_wait_for_job runs.
control-calls-wait-for-job-pending = Esperando a que termine el trabajo
# The line once ensemblr_wait_for_job is done.
control-calls-wait-for-job-done = Terminó la espera del trabajo
# ensemblr_wait_for_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-job-attempt = esperar a que termine el trabajo

# The timeline line while ensemblr_cancel_job runs.
control-calls-cancel-job-pending = Cancelando trabajo
# The line once ensemblr_cancel_job is done.
control-calls-cancel-job-done = Se canceló el trabajo
# ensemblr_cancel_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-cancel-job-attempt = cancelar el trabajo

# The timeline line while ensemblr_open_tab runs.
control-calls-open-tab-pending = Abriendo vista previa
# The line once ensemblr_open_tab is done.
control-calls-open-tab-done = Se abrió la vista previa
# ensemblr_open_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-open-tab-attempt = abrir la vista previa

# The timeline line while ensemblr_focus_tab runs.
control-calls-focus-tab-pending = Enfocando pestaña de chat
# The line once ensemblr_focus_tab is done.
control-calls-focus-tab-done = Se enfocó la pestaña de chat
# ensemblr_focus_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-tab-attempt = enfocar la pestaña de chat

# The timeline line while ensemblr_focus_dock_tab runs.
control-calls-focus-dock-tab-pending = Enfocando pestaña del panel inferior
# The line once ensemblr_focus_dock_tab is done.
control-calls-focus-dock-tab-done = Se enfocó la pestaña del panel inferior
# ensemblr_focus_dock_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-dock-tab-attempt = enfocar la pestaña del panel inferior

# The timeline line while ensemblr_focus_panel runs.
control-calls-focus-panel-pending = Enfocando panel
# The line once ensemblr_focus_panel is done.
control-calls-focus-panel-done = Se enfocó el panel
# ensemblr_focus_panel as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-panel-attempt = enfocar el panel

# The timeline line while ensemblr_focus_workspace runs.
control-calls-focus-workspace-pending = Enfocando espacio de trabajo
# The line once ensemblr_focus_workspace is done.
control-calls-focus-workspace-done = Se enfocó el espacio de trabajo
# ensemblr_focus_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-workspace-attempt = enfocar el espacio de trabajo

# The timeline line while ensemblr_create_workspace runs.
control-calls-create-workspace-pending = Creando espacio de trabajo
# The line once ensemblr_create_workspace is done.
control-calls-create-workspace-done = Se creó el espacio de trabajo
# ensemblr_create_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-create-workspace-attempt = crear el espacio de trabajo

# The timeline line while ensemblr_set_workspace_status runs.
control-calls-set-workspace-status-pending = Moviendo espacio de trabajo en el tablero
# The line once ensemblr_set_workspace_status is done.
control-calls-set-workspace-status-done = Se movió el espacio de trabajo en el tablero
# ensemblr_set_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-workspace-status-attempt = mover el espacio de trabajo en el tablero

# The timeline line while ensemblr_merge_pull_request runs.
control-calls-merge-pull-request-pending = Fusionando pull request o solicitud de fusión
# The line once ensemblr_merge_pull_request is done.
control-calls-merge-pull-request-done = Se fusionó la pull request o solicitud de fusión
# ensemblr_merge_pull_request as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-pull-request-attempt = fusionar la pull request o solicitud de fusión

# The timeline line while ensemblr_get_workspace_status runs.
control-calls-get-workspace-status-pending = Consultando el estado del espacio de trabajo
# The line once ensemblr_get_workspace_status is done.
control-calls-get-workspace-status-done = Se consultó el estado del espacio de trabajo
# ensemblr_get_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-status-attempt = consultar el estado del espacio de trabajo
control-calls-get-linked-issue-pending = Leyendo la incidencia vinculada
control-calls-get-linked-issue-done = Se leyó la incidencia vinculada
control-calls-get-linked-issue-attempt = leer la incidencia vinculada

# The timeline line while ensemblr_list_projects runs.
control-calls-list-projects-pending = Consultando proyectos
# The line once ensemblr_list_projects is done.
control-calls-list-projects-done = Se consultaron los proyectos
# ensemblr_list_projects as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-projects-attempt = consultar los proyectos

# The timeline line while ensemblr_list_workspaces runs.
control-calls-list-workspaces-pending = Consultando espacios de trabajo
# The line once ensemblr_list_workspaces is done.
control-calls-list-workspaces-done = Se consultaron los espacios de trabajo
# ensemblr_list_workspaces as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-workspaces-attempt = consultar los espacios de trabajo

# The timeline line while ensemblr_list_worktrees runs.
control-calls-list-worktrees-pending = Consultando árboles de trabajo secundarios
# The line once ensemblr_list_worktrees is done.
control-calls-list-worktrees-done = Se consultaron los árboles de trabajo secundarios
# ensemblr_list_worktrees as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-worktrees-attempt = consultar los árboles de trabajo secundarios

# The timeline line while ensemblr_merge_worktree runs.
control-calls-merge-worktree-pending = Fusionando árbol de trabajo
# The line once ensemblr_merge_worktree is done.
control-calls-merge-worktree-done = Se fusionó el árbol de trabajo
# ensemblr_merge_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-worktree-attempt = fusionar el árbol de trabajo

# The timeline line while ensemblr_discard_worktree runs.
control-calls-discard-worktree-pending = Descartando árbol de trabajo
# The line once ensemblr_discard_worktree is done.
control-calls-discard-worktree-done = Se descartó el árbol de trabajo
# ensemblr_discard_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-discard-worktree-attempt = descartar el árbol de trabajo

# The timeline line while ensemblr_list_tabs runs.
control-calls-list-tabs-pending = Consultando pestañas de chat
# The line once ensemblr_list_tabs is done.
control-calls-list-tabs-done = Se consultaron las pestañas de chat
# ensemblr_list_tabs as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-tabs-attempt = consultar las pestañas de chat

# The timeline line while ensemblr_list_terminals runs.
control-calls-list-terminals-pending = Consultando terminales
# The line once ensemblr_list_terminals is done.
control-calls-list-terminals-done = Se consultaron las terminales
# ensemblr_list_terminals as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-terminals-attempt = consultar las terminales

# The timeline line while ensemblr_set_name runs.
control-calls-set-name-pending = Cambiando nombre de pestaña
# The line once ensemblr_set_name is done.
control-calls-set-name-done = Se cambió el nombre de la pestaña
# ensemblr_set_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-name-attempt = cambiar el nombre de la pestaña

# The timeline line while ensemblr_set_branch_name runs.
control-calls-set-branch-name-pending = Cambiando nombre de rama
# The line once ensemblr_set_branch_name is done.
control-calls-set-branch-name-done = Se cambió el nombre de la rama
# ensemblr_set_branch_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-branch-name-attempt = cambiar el nombre de la rama

# The timeline line while ensemblr_set_summary runs.
control-calls-set-summary-pending = Guardando resumen de la sesión
# The line once ensemblr_set_summary is done.
control-calls-set-summary-done = Se guardó el resumen de la sesión
# ensemblr_set_summary as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-summary-attempt = guardar el resumen de la sesión

# The timeline line while ensemblr_get_conversation_status runs.
control-calls-get-conversation-status-pending = Comprobando estado de la sesión
# The line once ensemblr_get_conversation_status is done.
control-calls-get-conversation-status-done = Se comprobó el estado de la sesión
# ensemblr_get_conversation_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-conversation-status-attempt = comprobar el estado de la sesión

# The timeline line while ensemblr_get_last_message runs.
control-calls-get-last-message-pending = Leyendo informe
# The line once ensemblr_get_last_message is done.
control-calls-get-last-message-done = Se leyó el informe
# ensemblr_get_last_message as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-last-message-attempt = leer el informe

# The timeline line while ensemblr_read_conversation runs.
control-calls-read-conversation-pending = Leyendo historial de la sesión
# The line once ensemblr_read_conversation is done.
control-calls-read-conversation-done = Se leyó el historial de la sesión
# ensemblr_read_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-conversation-attempt = leer el historial de la sesión

# The timeline line while ensemblr_get_workspace_diff runs.
control-calls-get-workspace-diff-pending = Leyendo cambios del espacio de trabajo
# The line once ensemblr_get_workspace_diff is done.
control-calls-get-workspace-diff-done = Se leyeron los cambios del espacio de trabajo
# ensemblr_get_workspace_diff as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-diff-attempt = leer los cambios del espacio de trabajo

# The timeline line while ensemblr_get_diff_comments runs.
control-calls-get-diff-comments-pending = Leyendo comentarios de revisión
# The line once ensemblr_get_diff_comments is done.
control-calls-get-diff-comments-done = Se leyeron los comentarios de revisión
# ensemblr_get_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-diff-comments-attempt = leer los comentarios de revisión

# The timeline line while ensemblr_add_diff_comments runs.
control-calls-add-diff-comments-pending = Agregando comentarios de revisión
# The line once ensemblr_add_diff_comments is done.
control-calls-add-diff-comments-done = Se agregaron comentarios de revisión
# ensemblr_add_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-add-diff-comments-attempt = agregar comentarios de revisión

# The timeline line while ensemblr_resolve_diff_comments runs.
control-calls-resolve-diff-comments-pending = Resolviendo comentarios de revisión
# The line once ensemblr_resolve_diff_comments is done.
control-calls-resolve-diff-comments-done = Se resolvieron comentarios de revisión
# ensemblr_resolve_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-resolve-diff-comments-attempt = resolver comentarios de revisión

# The timeline line while ensemblr_start_review runs.
control-calls-start-review-pending = Iniciando revisión
# The line once ensemblr_start_review is done.
control-calls-start-review-done = Se inició la revisión
# ensemblr_start_review as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-review-attempt = iniciar la revisión

# The timeline line while ensemblr_linear_list_issues runs.
control-calls-linear-list-issues-pending = Consultando incidencias de Linear
# The line once ensemblr_linear_list_issues is done.
control-calls-linear-list-issues-done = Se consultaron las incidencias de Linear
# ensemblr_linear_list_issues as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-list-issues-attempt = consultar las incidencias de Linear

# The timeline line while ensemblr_linear_get_issue runs.
control-calls-linear-get-issue-pending = Leyendo incidencia de Linear
# The line once ensemblr_linear_get_issue is done.
control-calls-linear-get-issue-done = Se leyó la incidencia de Linear
# ensemblr_linear_get_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-issue-attempt = leer la incidencia de Linear

# The timeline line while ensemblr_linear_get_metadata runs.
control-calls-linear-get-metadata-pending = Leyendo configuración de Linear
# The line once ensemblr_linear_get_metadata is done.
control-calls-linear-get-metadata-done = Se leyó la configuración de Linear
# ensemblr_linear_get_metadata as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-metadata-attempt = leer la configuración de Linear

# The timeline line while ensemblr_linear_create_comment runs.
control-calls-linear-create-comment-pending = Comentando en una incidencia de Linear
# The line once ensemblr_linear_create_comment is done.
control-calls-linear-create-comment-done = Se comentó en una incidencia de Linear
# ensemblr_linear_create_comment as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-comment-attempt = comentar en una incidencia de Linear

# The timeline line while ensemblr_linear_create_issue runs.
control-calls-linear-create-issue-pending = Creando incidencia de Linear
# The line once ensemblr_linear_create_issue is done.
control-calls-linear-create-issue-done = Se creó la incidencia de Linear
# ensemblr_linear_create_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-issue-attempt = crear la incidencia de Linear

# The timeline line while ensemblr_linear_update_issue runs.
control-calls-linear-update-issue-pending = Actualizando incidencia de Linear
# The line once ensemblr_linear_update_issue is done.
control-calls-linear-update-issue-done = Se actualizó la incidencia de Linear
# ensemblr_linear_update_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-update-issue-attempt = actualizar la incidencia de Linear

# The timeline line while ensemblr_recall_memory runs.
control-calls-recall-memory-pending = Buscando en la memoria
# The line once ensemblr_recall_memory is done.
control-calls-recall-memory-done = Se buscó en la memoria
# ensemblr_recall_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-recall-memory-attempt = buscar en la memoria

# The timeline line while ensemblr_get_app_settings runs.
control-calls-get-app-settings-pending = Leyendo configuración de la aplicación
# The line once ensemblr_get_app_settings is done.
control-calls-get-app-settings-done = Se leyó la configuración de la aplicación
# ensemblr_get_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-app-settings-attempt = leer la configuración de la aplicación

# The timeline line while ensemblr_update_app_settings runs.
control-calls-update-app-settings-pending = Actualizando configuración de la aplicación
# The line once ensemblr_update_app_settings is done.
control-calls-update-app-settings-done = Se actualizó la configuración de la aplicación
# ensemblr_update_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-update-app-settings-attempt = actualizar la configuración de la aplicación

# The timeline line while ensemblr_ask_user_question runs.
control-calls-ask-user-question-pending = Haciéndote una pregunta
# The line once ensemblr_ask_user_question is done.
control-calls-ask-user-question-done = Te hizo una pregunta
# ensemblr_ask_user_question as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-ask-user-question-attempt = hacerte una pregunta

# The timeline line while ensemblr_exit_plan_mode runs.
control-calls-exit-plan-mode-pending = Enviando plan
# The line once ensemblr_exit_plan_mode is done.
control-calls-exit-plan-mode-done = Se envió el plan
# ensemblr_exit_plan_mode as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-exit-plan-mode-attempt = enviar el plan

# The line of a failed call. $attempt is the action as the end of the sentence ("open Chat tab").
control-calls-failed = No se pudo { $attempt }

# The line of a call the user stopped. $attempt is the action as the end of the sentence.
control-calls-stopped = Dejó de intentar { $attempt }

# The line of a call the user refused. $attempt is the action as the end of the sentence.
control-calls-refused = No llegó a { $attempt }

# The timeline line while a peer Orchestrator starts.
control-calls-peer-pending = Iniciando orquestador paralelo
# The line once a peer Orchestrator started.
control-calls-peer-done = Se inició el orquestador paralelo
# Starting a peer Orchestrator as the end of "Couldn't …"; lowercase, no full stop.
control-calls-peer-attempt = iniciar el orquestador paralelo

# A Child worktree cut as the end of "Couldn't …"; lowercase.
control-calls-cut-attempt = crear

# A Child worktree merge as the end of "Couldn't …"; lowercase.
control-calls-merge-attempt = fusionar

# A Child worktree discard as the end of "Couldn't …"; lowercase.
control-calls-discard-attempt = descartar

# The launch of a Session in a Child worktree which failed before it could be cut. $name is the worktree's name.
control-calls-cut-failed = No se pudo crear el árbol de trabajo { $name }

# A discard that could not finish. $name is the worktree's name.
control-calls-discard-failed = No se pudo descartar el árbol de trabajo { $name }

# The title was kept because the call could not change it.
control-calls-title-kept = Se conservó el título de la pestaña

# The branch name was kept because the call could not change it.
control-calls-branch-kept = Se conservó el nombre de la rama

# A focus call whose target could not be shown.
control-calls-focus-unavailable = No se pudo mostrar el destino

# A follow-up that waits for the chat to be ready.
control-calls-follow-up-deferred = Mensaje en espera

# A terminal start that restarted the terminal.
control-calls-terminal-restarted = Se reinició la terminal

# A terminal stop in progress.
control-calls-terminal-closing = Cerrando terminal

# A terminal stop that finished.
control-calls-terminal-closed = Se cerró la terminal

# A review start that reused a review Session.
control-calls-review-reused = Se reutilizó la sesión de revisión

# A question call whose questions got no answer.
control-calls-questions-unanswered = Preguntas sin responder

# A job cancel for a job that already ended.
control-calls-job-already-finished = Ya terminó

# A job cancel whose outcome isn't known.
control-calls-cancellation-status-unknown = Estado de cancelación desconocido

# A job cancel that was requested.
control-calls-cancellation-requested = Se solicitó cancelar el trabajo

# A pull request merge that was queued.
control-calls-merge-queued = Fusión de la pull request o solicitud de fusión en cola

# A job that failed.
control-calls-job-failed = El trabajo falló

# A job that finished.
control-calls-job-finished = El trabajo terminó

# A job that was queued.
control-calls-job-queued = Trabajo en cola

# A job that started.
control-calls-job-running = Se inició el trabajo

# A completed wait with some sub-agents settled and others still working. $settled and $pending are counts.
control-calls-settled-and-working = { $settled } { $settled ->
    [one] terminó
   *[other] terminaron
} · { $pending } { $pending ->
    [one] sigue
   *[other] siguen
} trabajando

# A completed wait: $count sub-agents settled.
control-calls-settled = { $count } { $count ->
    [one] terminó
   *[other] terminaron
}

# A completed wait: $count sub-agents still working.
control-calls-still-working = { $count } { $count ->
    [one] sigue
   *[other] siguen
} trabajando

# A wait that finished. $count is how many sub-agents it waited for.
control-calls-wait-done = { $count ->
    [one] Terminó la espera de { $count } subagente
   *[other] Terminó la espera de { $count } subagentes
}

# A wait that failed. $count is how many sub-agents.
control-calls-wait-failed = { $count ->
    [one] No se pudo esperar a { $count } subagente
   *[other] No se pudo esperar a { $count } subagentes
}

# A wait the user refused. $count is how many sub-agents.
control-calls-wait-refused = { $count ->
    [one] No se esperó a { $count } subagente
   *[other] No se esperó a { $count } subagentes
}

# A wait the user stopped. $count is how many sub-agents.
control-calls-wait-stopped = { $count ->
    [one] Dejó de intentar esperar a { $count } subagente
   *[other] Dejó de intentar esperar a { $count } subagentes
}

# A wait in progress. $count is how many sub-agents.
control-calls-wait-running = { $count ->
    [one] Esperando a { $count } subagente
   *[other] Esperando a { $count } subagentes
}

# A failed job with its process exit code. $code is the number.
control-calls-exit-code = Código de salida { $code }

# A count of models in a call's detail line. $count is the number.
control-calls-count-models = { $count ->
    [one] { $count } modelo
   *[other] { $count } modelos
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
   *[other] { $count } terminales
}

# A count of Projects in a call's detail line. $count is the number.
control-calls-count-projects = { $count ->
    [one] { $count } proyecto
   *[other] { $count } proyectos
}

# A count of Workspaces in a call's detail line. $count is the number.
control-calls-count-workspaces = { $count ->
    [one] { $count } espacio de trabajo
   *[other] { $count } espacios de trabajo
}

# A count of Child worktrees in a call's detail line. $count is the number.
control-calls-count-worktrees = { $count ->
    [one] { $count } árbol de trabajo secundario
   *[other] { $count } árboles de trabajo secundarios
}

# A count of tabs in a call's detail line. $count is the number.
control-calls-count-tabs = { $count ->
    [one] { $count } pestaña
   *[other] { $count } pestañas
}

# A count of files in a call's detail line. $count is the number.
control-calls-count-files = { $count ->
    [one] { $count } archivo
   *[other] { $count } archivos
}

# A count of comments in a call's detail line. $count is the number.
control-calls-count-comments = { $count ->
    [one] { $count } comentario
   *[other] { $count } comentarios
}

# A count of questions in a call's detail line. $count is the number.
control-calls-count-questions = { $count ->
    [one] { $count } pregunta
   *[other] { $count } preguntas
}

# A count of issues in a call's detail line. $count is the number.
control-calls-count-issues = { $count ->
    [one] { $count } incidencia
   *[other] { $count } incidencias
}

# A count of teams in a call's detail line. $count is the number.
control-calls-count-teams = { $count ->
    [one] { $count } equipo
   *[other] { $count } equipos
}

# A count of entries in a call's detail line. $count is the number.
control-calls-count-entries = { $count ->
    [one] { $count } entrada
   *[other] { $count } entradas
}

# A count of jobs in a call's detail line. $count is the number.
control-calls-count-jobs = { $count ->
    [one] { $count } trabajo
   *[other] { $count } trabajos
}

# The Setup script, as a terminal's kind.
control-calls-setup-script = Script de configuración

# A Run script, as a terminal's kind.
control-calls-run-script = Script de ejecución

# A shell, as a terminal's kind.
control-calls-shell = Terminal

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-general = General

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-models = Modelos

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-providers = Proveedores

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-git = Git

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-appearance = Apariencia

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-concierge = Concierge

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-experimental = Experimental

control-calls-kaneo-list-issues-pending = Consultando incidencias de Kaneo
control-calls-kaneo-list-issues-done = Se consultaron las incidencias de Kaneo
control-calls-kaneo-list-issues-attempt = consultar las incidencias de Kaneo
control-calls-kaneo-get-issue-pending = Leyendo incidencia de Kaneo
control-calls-kaneo-get-issue-done = Se leyó la incidencia de Kaneo
control-calls-kaneo-get-issue-attempt = leer la incidencia de Kaneo
control-calls-kaneo-get-metadata-pending = Leyendo configuración de Kaneo
control-calls-kaneo-get-metadata-done = Se leyó la configuración de Kaneo
control-calls-kaneo-get-metadata-attempt = leer la configuración de Kaneo
control-calls-kaneo-create-comment-pending = Comentando en una incidencia de Kaneo
control-calls-kaneo-create-comment-done = Se comentó en una incidencia de Kaneo
control-calls-kaneo-create-comment-attempt = comentar en una incidencia de Kaneo
control-calls-kaneo-create-issue-pending = Creando incidencia de Kaneo
control-calls-kaneo-create-issue-done = Se creó la incidencia de Kaneo
control-calls-kaneo-create-issue-attempt = crear la incidencia de Kaneo
control-calls-kaneo-update-issue-pending = Actualizando incidencia de Kaneo
control-calls-kaneo-update-issue-done = Se actualizó la incidencia de Kaneo
control-calls-kaneo-update-issue-attempt = actualizar la incidencia de Kaneo

# The timeline line while ensemblr_save_memory runs.
control-calls-save-memory-pending = Guardando un recuerdo

# The line once ensemblr_save_memory is done.
control-calls-save-memory-done = Se guardó un recuerdo

# ensemblr_save_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-save-memory-attempt = guardar un recuerdo

# The timeline line while ensemblr_delete_memory runs.
control-calls-delete-memory-pending = Eliminando un recuerdo

# The line once ensemblr_delete_memory is done.
control-calls-delete-memory-done = Se eliminó un recuerdo

# ensemblr_delete_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-delete-memory-attempt = eliminar un recuerdo

# The line once a save replaced an older memory.
control-calls-memory-updated = Se actualizó un recuerdo

# A count of memories in a call’s detail line. $count is the number.
control-calls-count-memories = { $count ->
    [one] { $count } recuerdo
   *[other] { $count } recuerdos
}
