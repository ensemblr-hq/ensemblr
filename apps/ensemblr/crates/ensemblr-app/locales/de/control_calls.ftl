## The Control layer's timeline lines: what each Ensemblr tool call says while it runs, when it is done and as the end of "Couldn't …".

# The timeline line while ensemblr_spawn_chat_tab runs.
control-calls-spawn-chat-tab-pending = Öffnet Chat-Tab
# The line once ensemblr_spawn_chat_tab is done.
control-calls-spawn-chat-tab-done = Chat-Tab geöffnet
# ensemblr_spawn_chat_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-spawn-chat-tab-attempt = Chat-Tab öffnen

# The timeline line while ensemblr_start_conversation runs.
control-calls-start-conversation-pending = Startet Subagent
# The line once ensemblr_start_conversation is done.
control-calls-start-conversation-done = Subagent gestartet
# ensemblr_start_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-conversation-attempt = Subagent starten

# The timeline line while ensemblr_send_follow_up runs.
control-calls-send-follow-up-pending = Sendet Folgenachricht
# The line once ensemblr_send_follow_up is done.
control-calls-send-follow-up-done = Folgenachricht gesendet
# ensemblr_send_follow_up as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-send-follow-up-attempt = Folgenachricht senden

# The timeline line while ensemblr_wait_for_agents runs.
control-calls-wait-for-agents-pending = Wartet auf Subagenten
# The line once ensemblr_wait_for_agents is done.
control-calls-wait-for-agents-done = Auf Subagenten gewartet
# ensemblr_wait_for_agents as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-agents-attempt = Auf Subagenten warten

# The timeline line while ensemblr_notify_orchestrator runs.
control-calls-notify-orchestrator-pending = Benachrichtigt Orchestrator
# The line once ensemblr_notify_orchestrator is done.
control-calls-notify-orchestrator-done = Orchestrator benachrichtigt
# ensemblr_notify_orchestrator as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-notify-orchestrator-attempt = Orchestrator benachrichtigen

# The timeline line while ensemblr_message_concierge runs.
control-calls-message-concierge-pending = Schreibt an Concierge
# The line once ensemblr_message_concierge is done.
control-calls-message-concierge-done = An Concierge geschrieben
# ensemblr_message_concierge as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-message-concierge-attempt = An Concierge schreiben

# The timeline line while ensemblr_list_models runs.
control-calls-list-models-pending = Listet Modelle
# The line once ensemblr_list_models is done.
control-calls-list-models-done = Modelle gelistet
# ensemblr_list_models as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-models-attempt = Modelle listen

# The timeline line while ensemblr_close_tab runs.
control-calls-close-tab-pending = Schließt Tab
# The line once ensemblr_close_tab is done.
control-calls-close-tab-done = Tab geschlossen
# ensemblr_close_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-close-tab-attempt = Tab schließen

# The timeline line while ensemblr_start_terminal runs.
control-calls-start-terminal-pending = Startet Terminal
# The line once ensemblr_start_terminal is done.
control-calls-start-terminal-done = Terminal gestartet
# ensemblr_start_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-terminal-attempt = Terminal starten

# The timeline line while ensemblr_list_run_scripts runs.
control-calls-list-run-scripts-pending = Listet Run-Skripte
# The line once ensemblr_list_run_scripts is done.
control-calls-list-run-scripts-done = Run-Skripte gelistet
# ensemblr_list_run_scripts as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-run-scripts-attempt = Run-Skripte listen

# The timeline line while ensemblr_stop_terminal runs.
control-calls-stop-terminal-pending = Stoppt Terminal
# The line once ensemblr_stop_terminal is done.
control-calls-stop-terminal-done = Terminal gestoppt
# ensemblr_stop_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-stop-terminal-attempt = Terminal stoppen

# The timeline line while ensemblr_write_terminal runs.
control-calls-write-terminal-pending = Schreibt ins Terminal
# The line once ensemblr_write_terminal is done.
control-calls-write-terminal-done = Ins Terminal geschrieben
# ensemblr_write_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-write-terminal-attempt = Ins Terminal schreiben

# The timeline line while ensemblr_read_terminal_output runs.
control-calls-read-terminal-output-pending = Liest Terminal-Ausgabe
# The line once ensemblr_read_terminal_output is done.
control-calls-read-terminal-output-done = Terminal-Ausgabe gelesen
# ensemblr_read_terminal_output as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-terminal-output-attempt = Terminal-Ausgabe lesen

# The timeline line while ensemblr_run_queued runs.
control-calls-run-queued-pending = Reicht Job ein
# The line once ensemblr_run_queued is done.
control-calls-run-queued-done = Job eingereicht
# ensemblr_run_queued as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-run-queued-attempt = Job einreichen

# The timeline line while ensemblr_wait_for_job runs.
control-calls-wait-for-job-pending = Wartet auf Job
# The line once ensemblr_wait_for_job is done.
control-calls-wait-for-job-done = Auf Job gewartet
# ensemblr_wait_for_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-job-attempt = Auf Job warten

# The timeline line while ensemblr_cancel_job runs.
control-calls-cancel-job-pending = Bricht Job ab
# The line once ensemblr_cancel_job is done.
control-calls-cancel-job-done = Job abgebrochen
# ensemblr_cancel_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-cancel-job-attempt = Job abbrechen

# The timeline line while ensemblr_open_tab runs.
control-calls-open-tab-pending = Öffnet Vorschau
# The line once ensemblr_open_tab is done.
control-calls-open-tab-done = Vorschau geöffnet
# ensemblr_open_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-open-tab-attempt = Vorschau öffnen

# The timeline line while ensemblr_focus_tab runs.
control-calls-focus-tab-pending = Fokussiert Chat-Tab
# The line once ensemblr_focus_tab is done.
control-calls-focus-tab-done = Chat-Tab fokussiert
# ensemblr_focus_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-tab-attempt = Chat-Tab fokussieren

# The timeline line while ensemblr_focus_dock_tab runs.
control-calls-focus-dock-tab-pending = Fokussiert Dock-Tab
# The line once ensemblr_focus_dock_tab is done.
control-calls-focus-dock-tab-done = Dock-Tab fokussiert
# ensemblr_focus_dock_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-dock-tab-attempt = Dock-Tab fokussieren

# The timeline line while ensemblr_focus_panel runs.
control-calls-focus-panel-pending = Fokussiert Panel
# The line once ensemblr_focus_panel is done.
control-calls-focus-panel-done = Panel fokussiert
# ensemblr_focus_panel as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-panel-attempt = Panel fokussieren

# The timeline line while ensemblr_focus_workspace runs.
control-calls-focus-workspace-pending = Fokussiert Workspace
# The line once ensemblr_focus_workspace is done.
control-calls-focus-workspace-done = Workspace fokussiert
# ensemblr_focus_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-workspace-attempt = Workspace fokussieren

# The timeline line while ensemblr_create_workspace runs.
control-calls-create-workspace-pending = Erstellt Workspace
# The line once ensemblr_create_workspace is done.
control-calls-create-workspace-done = Workspace erstellt
# ensemblr_create_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-create-workspace-attempt = Workspace erstellen

# The timeline line while ensemblr_set_workspace_status runs.
control-calls-set-workspace-status-pending = Verschiebt Workspace im Board
# The line once ensemblr_set_workspace_status is done.
control-calls-set-workspace-status-done = Workspace im Board verschoben
# ensemblr_set_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-workspace-status-attempt = Workspace im Board verschieben

# The timeline line while ensemblr_merge_pull_request runs.
control-calls-merge-pull-request-pending = Mergt Pull- oder Merge-Request
# The line once ensemblr_merge_pull_request is done.
control-calls-merge-pull-request-done = Pull- oder Merge-Request gemergt
# ensemblr_merge_pull_request as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-pull-request-attempt = Pull- oder Merge-Request mergen

# The timeline line while ensemblr_get_workspace_status runs.
control-calls-get-workspace-status-pending = Liest Workspace-Status
# The line once ensemblr_get_workspace_status is done.
control-calls-get-workspace-status-done = Workspace-Status gelesen
# ensemblr_get_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-status-attempt = Workspace-Status lesen
control-calls-get-linked-issue-pending = Liest verknüpftes Issue
control-calls-get-linked-issue-done = Verknüpftes Issue gelesen
control-calls-get-linked-issue-attempt = Verknüpftes Issue lesen

# The timeline line while ensemblr_list_projects runs.
control-calls-list-projects-pending = Listet Projekte
# The line once ensemblr_list_projects is done.
control-calls-list-projects-done = Projekte gelistet
# ensemblr_list_projects as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-projects-attempt = Projekte listen

# The timeline line while ensemblr_list_workspaces runs.
control-calls-list-workspaces-pending = Listet Workspaces
# The line once ensemblr_list_workspaces is done.
control-calls-list-workspaces-done = Workspaces gelistet
# ensemblr_list_workspaces as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-workspaces-attempt = Workspaces listen

# The timeline line while ensemblr_list_worktrees runs.
control-calls-list-worktrees-pending = Listet Unter-Worktrees
# The line once ensemblr_list_worktrees is done.
control-calls-list-worktrees-done = Unter-Worktrees gelistet
# ensemblr_list_worktrees as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-worktrees-attempt = Unter-Worktrees listen

# The timeline line while ensemblr_merge_worktree runs.
control-calls-merge-worktree-pending = Mergt Worktree
# The line once ensemblr_merge_worktree is done.
control-calls-merge-worktree-done = Worktree gemergt
# ensemblr_merge_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-worktree-attempt = Worktree mergen

# The timeline line while ensemblr_discard_worktree runs.
control-calls-discard-worktree-pending = Verwirft Worktree
# The line once ensemblr_discard_worktree is done.
control-calls-discard-worktree-done = Worktree verworfen
# ensemblr_discard_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-discard-worktree-attempt = Worktree verwerfen

# The timeline line while ensemblr_list_tabs runs.
control-calls-list-tabs-pending = Listet Chat-Tabs
# The line once ensemblr_list_tabs is done.
control-calls-list-tabs-done = Chat-Tabs gelistet
# ensemblr_list_tabs as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-tabs-attempt = Chat-Tabs listen

# The timeline line while ensemblr_list_terminals runs.
control-calls-list-terminals-pending = Listet Terminals
# The line once ensemblr_list_terminals is done.
control-calls-list-terminals-done = Terminals gelistet
# ensemblr_list_terminals as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-terminals-attempt = Terminals listen

# The timeline line while ensemblr_set_name runs.
control-calls-set-name-pending = Benennt Tab um
# The line once ensemblr_set_name is done.
control-calls-set-name-done = Tab umbenannt
# ensemblr_set_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-name-attempt = Tab umbenennen

# The timeline line while ensemblr_set_branch_name runs.
control-calls-set-branch-name-pending = Benennt Branch um
# The line once ensemblr_set_branch_name is done.
control-calls-set-branch-name-done = Branch umbenannt
# ensemblr_set_branch_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-branch-name-attempt = Branch umbenennen

# The timeline line while ensemblr_set_summary runs.
control-calls-set-summary-pending = Speichert Sitzungszusammenfassung
# The line once ensemblr_set_summary is done.
control-calls-set-summary-done = Sitzungszusammenfassung gespeichert
# ensemblr_set_summary as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-summary-attempt = Sitzungszusammenfassung speichern

# The timeline line while ensemblr_get_conversation_status runs.
control-calls-get-conversation-status-pending = Prüft Sitzungsstatus
# The line once ensemblr_get_conversation_status is done.
control-calls-get-conversation-status-done = Sitzungsstatus geprüft
# ensemblr_get_conversation_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-conversation-status-attempt = Sitzungsstatus prüfen

# The timeline line while ensemblr_get_last_message runs.
control-calls-get-last-message-pending = Liest Bericht
# The line once ensemblr_get_last_message is done.
control-calls-get-last-message-done = Bericht gelesen
# ensemblr_get_last_message as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-last-message-attempt = Bericht lesen

# The timeline line while ensemblr_read_conversation runs.
control-calls-read-conversation-pending = Liest Sitzungsverlauf
# The line once ensemblr_read_conversation is done.
control-calls-read-conversation-done = Sitzungsverlauf gelesen
# ensemblr_read_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-conversation-attempt = Sitzungsverlauf lesen

# The timeline line while ensemblr_get_workspace_diff runs.
control-calls-get-workspace-diff-pending = Liest Workspace-Diff
# The line once ensemblr_get_workspace_diff is done.
control-calls-get-workspace-diff-done = Workspace-Diff gelesen
# ensemblr_get_workspace_diff as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-diff-attempt = Workspace-Diff lesen

# The timeline line while ensemblr_get_diff_comments runs.
control-calls-get-diff-comments-pending = Liest Review-Kommentare
# The line once ensemblr_get_diff_comments is done.
control-calls-get-diff-comments-done = Review-Kommentare gelesen
# ensemblr_get_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-diff-comments-attempt = Review-Kommentare lesen

# The timeline line while ensemblr_add_diff_comments runs.
control-calls-add-diff-comments-pending = Fügt Review-Kommentare hinzu
# The line once ensemblr_add_diff_comments is done.
control-calls-add-diff-comments-done = Review-Kommentare hinzugefügt
# ensemblr_add_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-add-diff-comments-attempt = Review-Kommentare hinzufügen

# The timeline line while ensemblr_resolve_diff_comments runs.
control-calls-resolve-diff-comments-pending = Löst Review-Kommentare auf
# The line once ensemblr_resolve_diff_comments is done.
control-calls-resolve-diff-comments-done = Review-Kommentare aufgelöst
# ensemblr_resolve_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-resolve-diff-comments-attempt = Review-Kommentare auflösen

# The timeline line while ensemblr_start_review runs.
control-calls-start-review-pending = Startet Review
# The line once ensemblr_start_review is done.
control-calls-start-review-done = Review gestartet
# ensemblr_start_review as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-review-attempt = Review starten

# The timeline line while ensemblr_linear_list_issues runs.
control-calls-linear-list-issues-pending = Listet Linear-Issues
# The line once ensemblr_linear_list_issues is done.
control-calls-linear-list-issues-done = Linear-Issues gelistet
# ensemblr_linear_list_issues as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-list-issues-attempt = Linear-Issues listen

# The timeline line while ensemblr_linear_get_issue runs.
control-calls-linear-get-issue-pending = Liest Linear-Issue
# The line once ensemblr_linear_get_issue is done.
control-calls-linear-get-issue-done = Linear-Issue gelesen
# ensemblr_linear_get_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-issue-attempt = Linear-Issue lesen

# The timeline line while ensemblr_linear_get_metadata runs.
control-calls-linear-get-metadata-pending = Liest Linear-Einstellungen
# The line once ensemblr_linear_get_metadata is done.
control-calls-linear-get-metadata-done = Linear-Einstellungen gelesen
# ensemblr_linear_get_metadata as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-metadata-attempt = Linear-Einstellungen lesen

# The timeline line while ensemblr_linear_create_comment runs.
control-calls-linear-create-comment-pending = Kommentiert Linear-Issue
# The line once ensemblr_linear_create_comment is done.
control-calls-linear-create-comment-done = Linear-Issue kommentiert
# ensemblr_linear_create_comment as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-comment-attempt = Linear-Issue kommentieren

# The timeline line while ensemblr_linear_create_issue runs.
control-calls-linear-create-issue-pending = Legt Linear-Issue an
# The line once ensemblr_linear_create_issue is done.
control-calls-linear-create-issue-done = Linear-Issue angelegt
# ensemblr_linear_create_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-issue-attempt = Linear-Issue anlegen

# The timeline line while ensemblr_linear_update_issue runs.
control-calls-linear-update-issue-pending = Aktualisiert Linear-Issue
# The line once ensemblr_linear_update_issue is done.
control-calls-linear-update-issue-done = Linear-Issue aktualisiert
# ensemblr_linear_update_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-update-issue-attempt = Linear-Issue aktualisieren

# The timeline line while ensemblr_recall_memory runs.
control-calls-recall-memory-pending = Durchsucht Gedächtnis
# The line once ensemblr_recall_memory is done.
control-calls-recall-memory-done = Gedächtnis durchsucht
# ensemblr_recall_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-recall-memory-attempt = Gedächtnis durchsuchen

# The timeline line while ensemblr_get_app_settings runs.
control-calls-get-app-settings-pending = Liest App-Einstellungen
# The line once ensemblr_get_app_settings is done.
control-calls-get-app-settings-done = App-Einstellungen gelesen
# ensemblr_get_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-app-settings-attempt = App-Einstellungen lesen

# The timeline line while ensemblr_update_app_settings runs.
control-calls-update-app-settings-pending = Aktualisiert App-Einstellungen
# The line once ensemblr_update_app_settings is done.
control-calls-update-app-settings-done = App-Einstellungen aktualisiert
# ensemblr_update_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-update-app-settings-attempt = App-Einstellungen aktualisieren

# The timeline line while ensemblr_ask_user_question runs.
control-calls-ask-user-question-pending = Fragt Sie
# The line once ensemblr_ask_user_question is done.
control-calls-ask-user-question-done = Sie gefragt
# ensemblr_ask_user_question as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-ask-user-question-attempt = Sie fragen

# The timeline line while ensemblr_exit_plan_mode runs.
control-calls-exit-plan-mode-pending = Reicht Plan ein
# The line once ensemblr_exit_plan_mode is done.
control-calls-exit-plan-mode-done = Plan eingereicht
# ensemblr_exit_plan_mode as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-exit-plan-mode-attempt = Plan einreichen

# The line of a failed call. $attempt is the action as the end of the sentence ("open Chat tab").
control-calls-failed = Fehlgeschlagen: { $attempt }

# The line of a call the user stopped. $attempt is the action as the end of the sentence.
control-calls-stopped = Abgebrochen: { $attempt }

# The line of a call the user refused. $attempt is the action as the end of the sentence.
control-calls-refused = Abgelehnt: { $attempt }

# The timeline line while a peer Orchestrator starts.
control-calls-peer-pending = Startet Peer-Orchestrator
# The line once a peer Orchestrator started.
control-calls-peer-done = Peer-Orchestrator gestartet
# Starting a peer Orchestrator as the end of "Couldn't …"; lowercase, no full stop.
control-calls-peer-attempt = Peer-Orchestrator starten

# A Child worktree cut as the end of "Couldn't …"; lowercase.
control-calls-cut-attempt = abzweigen

# A Child worktree merge as the end of "Couldn't …"; lowercase.
control-calls-merge-attempt = mergen

# A Child worktree discard as the end of "Couldn't …"; lowercase.
control-calls-discard-attempt = verwerfen

# The launch of a Session in a Child worktree which failed before it could be cut.
control-calls-cut-failed = Worktree { $name } konnte nicht abgezweigt werden

# A discard that could not finish.
control-calls-discard-failed = Worktree { $name } konnte nicht verworfen werden

# The title was kept because the call could not change it.
control-calls-title-kept = Tab-Titel beibehalten

# The branch name was kept because the call could not change it.
control-calls-branch-kept = Branch-Name beibehalten

# A focus call whose target could not be shown.
control-calls-focus-unavailable = Ziel konnte nicht gezeigt werden

# A follow-up that waits for the chat to be ready.
control-calls-follow-up-deferred = Folgenachricht wartet

# A terminal start that restarted the terminal.
control-calls-terminal-restarted = Terminal neu gestartet

# A terminal stop in progress.
control-calls-terminal-closing = Schließt Terminal

# A terminal stop that finished.
control-calls-terminal-closed = Terminal geschlossen

# A review start that reused a review Session.
control-calls-review-reused = Review-Sitzung wiederverwendet

# A question call whose questions got no answer.
control-calls-questions-unanswered = Fragen unbeantwortet

# A job cancel for a job that already ended.
control-calls-job-already-finished = Schon beendet

# A job cancel whose outcome isn't known.
control-calls-cancellation-status-unknown = Abbruchstatus unbekannt

# A job cancel that was requested.
control-calls-cancellation-requested = Jobabbruch angefordert

# A pull request merge that was queued.
control-calls-merge-queued = Merge des Pull- oder Merge-Requests eingereiht

# A job that failed.
control-calls-job-failed = Job fehlgeschlagen

# A job that finished.
control-calls-job-finished = Job beendet

# A job that was queued.
control-calls-job-queued = Job eingereiht

# A job that started.
control-calls-job-running = Job gestartet

# A completed wait with some sub-agents settled and others still working. $settled and $pending are counts.
control-calls-settled-and-working = { $settled } fertig · { $pending } arbeiten noch

# A completed wait: $count sub-agents settled.
control-calls-settled = { $count } fertig

# A completed wait: $count sub-agents still working.
control-calls-still-working = { $count } arbeiten noch

# A wait that finished. $count is how many sub-agents it waited for.
control-calls-wait-done = { $count ->
    [one] Auf { $count } Subagenten gewartet
   *[other] Auf { $count } Subagenten gewartet
}

# A wait that failed. $count is how many sub-agents.
control-calls-wait-failed = { $count ->
    [one] Warten auf { $count } Subagenten fehlgeschlagen
   *[other] Warten auf { $count } Subagenten fehlgeschlagen
}

# A wait the user refused. $count is how many sub-agents.
control-calls-wait-refused = { $count ->
    [one] Warten auf { $count } Subagenten abgelehnt
   *[other] Warten auf { $count } Subagenten abgelehnt
}

# A wait the user stopped. $count is how many sub-agents.
control-calls-wait-stopped = { $count ->
    [one] Warten auf { $count } Subagenten abgebrochen
   *[other] Warten auf { $count } Subagenten abgebrochen
}

# A wait in progress. $count is how many sub-agents.
control-calls-wait-running = { $count ->
    [one] Wartet auf { $count } Subagenten
   *[other] Wartet auf { $count } Subagenten
}

# A failed job with its process exit code. $code is the number.
control-calls-exit-code = Exit-Code { $code }

# A count of models in a call's detail line. $count is the number.
control-calls-count-models = { $count ->
    [one] { $count } Modell
   *[other] { $count } Modelle
}

# A count of scripts in a call's detail line. $count is the number.
control-calls-count-scripts = { $count ->
    [one] { $count } Skript
   *[other] { $count } Skripte
}

# A count of terminals in a call's detail line. $count is the number.
control-calls-count-terminals = { $count ->
    [one] { $count } Terminal
   *[other] { $count } Terminals
}

# A count of Projects in a call's detail line. $count is the number.
control-calls-count-projects = { $count ->
    [one] { $count } Projekt
   *[other] { $count } Projekte
}

# A count of Workspaces in a call's detail line. $count is the number.
# Same as English.
control-calls-count-workspaces = { $count ->
    [one] { $count } Workspace
   *[other] { $count } Workspaces
}

# A count of Child worktrees in a call's detail line. $count is the number.
control-calls-count-worktrees = { $count ->
    [one] { $count } Unter-Worktree
   *[other] { $count } Unter-Worktrees
}

# A count of tabs in a call's detail line. $count is the number.
control-calls-count-tabs = { $count ->
    [one] { $count } Tab
   *[other] { $count } Tabs
}

# A count of files in a call's detail line. $count is the number.
control-calls-count-files = { $count ->
    [one] { $count } Datei
   *[other] { $count } Dateien
}

# A count of comments in a call's detail line. $count is the number.
control-calls-count-comments = { $count ->
    [one] { $count } Kommentar
   *[other] { $count } Kommentare
}

# A count of questions in a call's detail line. $count is the number.
control-calls-count-questions = { $count ->
    [one] { $count } Frage
   *[other] { $count } Fragen
}

# A count of issues in a call's detail line. $count is the number.
control-calls-count-issues = { $count ->
    [one] { $count } Issue
   *[other] { $count } Issues
}

# A count of teams in a call's detail line. $count is the number.
control-calls-count-teams = { $count ->
    [one] { $count } Team
   *[other] { $count } Teams
}

# A count of entries in a call's detail line. $count is the number.
control-calls-count-entries = { $count ->
    [one] { $count } Eintrag
   *[other] { $count } Einträge
}

# A count of jobs in a call's detail line. $count is the number.
control-calls-count-jobs = { $count ->
    [one] { $count } Job
   *[other] { $count } Jobs
}

# The Setup script, as a terminal's kind.
control-calls-setup-script = Setup-Skript

# A Run script, as a terminal's kind.
control-calls-run-script = Run-Skript

# A shell, as a terminal's kind.
# Same as English.
control-calls-shell = Shell

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-general = Allgemein

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-models = Modelle

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-providers = Anbieter

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-git = Git

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-appearance = Darstellung

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-concierge = Concierge

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-experimental = Experimentell

control-calls-kaneo-list-issues-pending = Listet Kaneo-Issues
control-calls-kaneo-list-issues-done = Kaneo-Issues gelistet
control-calls-kaneo-list-issues-attempt = Kaneo-Issues listen
control-calls-kaneo-get-issue-pending = Liest Kaneo-Issue
control-calls-kaneo-get-issue-done = Kaneo-Issue gelesen
control-calls-kaneo-get-issue-attempt = Kaneo-Issue lesen
control-calls-kaneo-get-metadata-pending = Liest Kaneo-Einstellungen
control-calls-kaneo-get-metadata-done = Kaneo-Einstellungen gelesen
control-calls-kaneo-get-metadata-attempt = Kaneo-Einstellungen lesen
control-calls-kaneo-create-comment-pending = Kommentiert Kaneo-Issue
control-calls-kaneo-create-comment-done = Kaneo-Issue kommentiert
control-calls-kaneo-create-comment-attempt = Kaneo-Issue kommentieren
control-calls-kaneo-create-issue-pending = Legt Kaneo-Issue an
control-calls-kaneo-create-issue-done = Kaneo-Issue angelegt
control-calls-kaneo-create-issue-attempt = Kaneo-Issue anlegen
control-calls-kaneo-update-issue-pending = Aktualisiert Kaneo-Issue
control-calls-kaneo-update-issue-done = Kaneo-Issue aktualisiert
control-calls-kaneo-update-issue-attempt = Kaneo-Issue aktualisieren

# The timeline line while ensemblr_save_memory runs.
control-calls-save-memory-pending = Speichert eine Erinnerung

# The line once ensemblr_save_memory is done.
control-calls-save-memory-done = Erinnerung gespeichert

# ensemblr_save_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-save-memory-attempt = Erinnerung speichern

# The timeline line while ensemblr_delete_memory runs.
control-calls-delete-memory-pending = Löscht eine Erinnerung

# The line once ensemblr_delete_memory is done.
control-calls-delete-memory-done = Erinnerung gelöscht

# ensemblr_delete_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-delete-memory-attempt = Erinnerung löschen

# The line once a save replaced an older memory.
control-calls-memory-updated = Erinnerung aktualisiert

# A count of memories in a call’s detail line. $count is the number.
control-calls-count-memories = { $count ->
    [one] { $count } Erinnerung
   *[other] { $count } Erinnerungen
}
