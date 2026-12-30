## The Control layer's timeline lines: what each Ensemblr tool call says while it runs, when it is done and as the end of "Couldn't …".

# The timeline line while ensemblr_spawn_chat_tab runs.
control-calls-spawn-chat-tab-pending = Opening Chat tab
# The line once ensemblr_spawn_chat_tab is done.
control-calls-spawn-chat-tab-done = Opened Chat tab
# ensemblr_spawn_chat_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-spawn-chat-tab-attempt = open Chat tab

# The timeline line while ensemblr_start_conversation runs.
control-calls-start-conversation-pending = Starting sub-agent
# The line once ensemblr_start_conversation is done.
control-calls-start-conversation-done = Started sub-agent
# ensemblr_start_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-conversation-attempt = start sub-agent

# The timeline line while ensemblr_send_follow_up runs.
control-calls-send-follow-up-pending = Sending follow-up
# The line once ensemblr_send_follow_up is done.
control-calls-send-follow-up-done = Followed up
# ensemblr_send_follow_up as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-send-follow-up-attempt = send follow-up

# The timeline line while ensemblr_wait_for_agents runs.
control-calls-wait-for-agents-pending = Waiting for sub-agents
# The line once ensemblr_wait_for_agents is done.
control-calls-wait-for-agents-done = Waited for sub-agents
# ensemblr_wait_for_agents as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-agents-attempt = wait for sub-agents

# The timeline line while ensemblr_notify_orchestrator runs.
control-calls-notify-orchestrator-pending = Notifying Orchestrator
# The line once ensemblr_notify_orchestrator is done.
control-calls-notify-orchestrator-done = Notified Orchestrator
# ensemblr_notify_orchestrator as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-notify-orchestrator-attempt = notify Orchestrator

# The timeline line while ensemblr_message_concierge runs.
control-calls-message-concierge-pending = Messaging Concierge
# The line once ensemblr_message_concierge is done.
control-calls-message-concierge-done = Messaged Concierge
# ensemblr_message_concierge as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-message-concierge-attempt = message Concierge

# The timeline line while ensemblr_list_models runs.
control-calls-list-models-pending = Listing models
# The line once ensemblr_list_models is done.
control-calls-list-models-done = Listed models
# ensemblr_list_models as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-models-attempt = list models

# The timeline line while ensemblr_close_tab runs.
control-calls-close-tab-pending = Closing tab
# The line once ensemblr_close_tab is done.
control-calls-close-tab-done = Closed tab
# ensemblr_close_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-close-tab-attempt = close tab

# The timeline line while ensemblr_start_terminal runs.
control-calls-start-terminal-pending = Starting terminal
# The line once ensemblr_start_terminal is done.
control-calls-start-terminal-done = Started terminal
# ensemblr_start_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-terminal-attempt = start terminal

# The timeline line while ensemblr_list_run_scripts runs.
control-calls-list-run-scripts-pending = Listing Run scripts
# The line once ensemblr_list_run_scripts is done.
control-calls-list-run-scripts-done = Listed Run scripts
# ensemblr_list_run_scripts as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-run-scripts-attempt = list Run scripts

# The timeline line while ensemblr_stop_terminal runs.
control-calls-stop-terminal-pending = Stopping terminal
# The line once ensemblr_stop_terminal is done.
control-calls-stop-terminal-done = Stopped terminal
# ensemblr_stop_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-stop-terminal-attempt = stop terminal

# The timeline line while ensemblr_write_terminal runs.
control-calls-write-terminal-pending = Writing to terminal
# The line once ensemblr_write_terminal is done.
control-calls-write-terminal-done = Wrote to terminal
# ensemblr_write_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-write-terminal-attempt = write to terminal

# The timeline line while ensemblr_read_terminal_output runs.
control-calls-read-terminal-output-pending = Reading terminal output
# The line once ensemblr_read_terminal_output is done.
control-calls-read-terminal-output-done = Read terminal output
# ensemblr_read_terminal_output as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-terminal-output-attempt = read terminal output

# The timeline line while ensemblr_run_queued runs.
control-calls-run-queued-pending = Submitting job
# The line once ensemblr_run_queued is done.
control-calls-run-queued-done = Submitted job
# ensemblr_run_queued as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-run-queued-attempt = submit job

# The timeline line while ensemblr_wait_for_job runs.
control-calls-wait-for-job-pending = Waiting for job
# The line once ensemblr_wait_for_job is done.
control-calls-wait-for-job-done = Waited for job
# ensemblr_wait_for_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-job-attempt = wait for job

# The timeline line while ensemblr_cancel_job runs.
control-calls-cancel-job-pending = Cancelling job
# The line once ensemblr_cancel_job is done.
control-calls-cancel-job-done = Cancelled job
# ensemblr_cancel_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-cancel-job-attempt = cancel job

# The timeline line while ensemblr_open_tab runs.
control-calls-open-tab-pending = Opening preview
# The line once ensemblr_open_tab is done.
control-calls-open-tab-done = Opened preview
# ensemblr_open_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-open-tab-attempt = open preview

# The timeline line while ensemblr_focus_tab runs.
control-calls-focus-tab-pending = Focusing Chat tab
# The line once ensemblr_focus_tab is done.
control-calls-focus-tab-done = Focused Chat tab
# ensemblr_focus_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-tab-attempt = focus Chat tab

# The timeline line while ensemblr_focus_dock_tab runs.
control-calls-focus-dock-tab-pending = Focusing Dock tab
# The line once ensemblr_focus_dock_tab is done.
control-calls-focus-dock-tab-done = Focused Dock tab
# ensemblr_focus_dock_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-dock-tab-attempt = focus Dock tab

# The timeline line while ensemblr_focus_panel runs.
control-calls-focus-panel-pending = Focusing panel
# The line once ensemblr_focus_panel is done.
control-calls-focus-panel-done = Focused panel
# ensemblr_focus_panel as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-panel-attempt = focus panel

# The timeline line while ensemblr_focus_workspace runs.
control-calls-focus-workspace-pending = Focusing Workspace
# The line once ensemblr_focus_workspace is done.
control-calls-focus-workspace-done = Focused Workspace
# ensemblr_focus_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-workspace-attempt = focus Workspace

# The timeline line while ensemblr_create_workspace runs.
control-calls-create-workspace-pending = Creating Workspace
# The line once ensemblr_create_workspace is done.
control-calls-create-workspace-done = Created Workspace
# ensemblr_create_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-create-workspace-attempt = create Workspace

# The timeline line while ensemblr_set_workspace_status runs.
control-calls-set-workspace-status-pending = Moving Workspace on Board
# The line once ensemblr_set_workspace_status is done.
control-calls-set-workspace-status-done = Moved Workspace on Board
# ensemblr_set_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-workspace-status-attempt = move Workspace on Board

# The timeline line while ensemblr_merge_pull_request runs.
control-calls-merge-pull-request-pending = Merging pull or merge request
# The line once ensemblr_merge_pull_request is done.
control-calls-merge-pull-request-done = Merged pull or merge request
# ensemblr_merge_pull_request as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-pull-request-attempt = merge pull or merge request

# The timeline line while ensemblr_get_workspace_status runs.
control-calls-get-workspace-status-pending = Reading Workspace status
# The line once ensemblr_get_workspace_status is done.
control-calls-get-workspace-status-done = Read Workspace status
# ensemblr_get_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-status-attempt = read Workspace status
control-calls-get-linked-issue-pending = Reading linked issue
control-calls-get-linked-issue-done = Read linked issue
control-calls-get-linked-issue-attempt = read linked issue

# The timeline line while ensemblr_list_projects runs.
control-calls-list-projects-pending = Listing Projects
# The line once ensemblr_list_projects is done.
control-calls-list-projects-done = Listed Projects
# ensemblr_list_projects as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-projects-attempt = list Projects

# The timeline line while ensemblr_list_workspaces runs.
control-calls-list-workspaces-pending = Listing Workspaces
# The line once ensemblr_list_workspaces is done.
control-calls-list-workspaces-done = Listed Workspaces
# ensemblr_list_workspaces as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-workspaces-attempt = list Workspaces

# The timeline line while ensemblr_list_worktrees runs.
control-calls-list-worktrees-pending = Listing Child worktrees
# The line once ensemblr_list_worktrees is done.
control-calls-list-worktrees-done = Listed Child worktrees
# ensemblr_list_worktrees as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-worktrees-attempt = list Child worktrees

# The timeline line while ensemblr_merge_worktree runs.
control-calls-merge-worktree-pending = Merging worktree
# The line once ensemblr_merge_worktree is done.
control-calls-merge-worktree-done = Merged worktree
# ensemblr_merge_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-worktree-attempt = merge worktree

# The timeline line while ensemblr_discard_worktree runs.
control-calls-discard-worktree-pending = Discarding worktree
# The line once ensemblr_discard_worktree is done.
control-calls-discard-worktree-done = Discarded worktree
# ensemblr_discard_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-discard-worktree-attempt = discard worktree

# The timeline line while ensemblr_list_tabs runs.
control-calls-list-tabs-pending = Listing Chat tabs
# The line once ensemblr_list_tabs is done.
control-calls-list-tabs-done = Listed Chat tabs
# ensemblr_list_tabs as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-tabs-attempt = list Chat tabs

# The timeline line while ensemblr_list_terminals runs.
control-calls-list-terminals-pending = Listing terminals
# The line once ensemblr_list_terminals is done.
control-calls-list-terminals-done = Listed terminals
# ensemblr_list_terminals as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-terminals-attempt = list terminals

# The timeline line while ensemblr_set_name runs.
control-calls-set-name-pending = Renaming tab
# The line once ensemblr_set_name is done.
control-calls-set-name-done = Renamed tab
# ensemblr_set_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-name-attempt = rename tab

# The timeline line while ensemblr_set_branch_name runs.
control-calls-set-branch-name-pending = Renaming branch
# The line once ensemblr_set_branch_name is done.
control-calls-set-branch-name-done = Renamed branch
# ensemblr_set_branch_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-branch-name-attempt = rename branch

# The timeline line while ensemblr_set_summary runs.
control-calls-set-summary-pending = Saving Session summary
# The line once ensemblr_set_summary is done.
control-calls-set-summary-done = Saved Session summary
# ensemblr_set_summary as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-summary-attempt = save Session summary

# The timeline line while ensemblr_get_conversation_status runs.
control-calls-get-conversation-status-pending = Checking Session status
# The line once ensemblr_get_conversation_status is done.
control-calls-get-conversation-status-done = Checked Session status
# ensemblr_get_conversation_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-conversation-status-attempt = check Session status

# The timeline line while ensemblr_get_last_message runs.
control-calls-get-last-message-pending = Reading report
# The line once ensemblr_get_last_message is done.
control-calls-get-last-message-done = Read report
# ensemblr_get_last_message as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-last-message-attempt = read report

# The timeline line while ensemblr_read_conversation runs.
control-calls-read-conversation-pending = Reading Session history
# The line once ensemblr_read_conversation is done.
control-calls-read-conversation-done = Read Session history
# ensemblr_read_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-conversation-attempt = read Session history

# The timeline line while ensemblr_get_workspace_diff runs.
control-calls-get-workspace-diff-pending = Reading Workspace diff
# The line once ensemblr_get_workspace_diff is done.
control-calls-get-workspace-diff-done = Read Workspace diff
# ensemblr_get_workspace_diff as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-diff-attempt = read Workspace diff

# The timeline line while ensemblr_get_diff_comments runs.
control-calls-get-diff-comments-pending = Reading Review comments
# The line once ensemblr_get_diff_comments is done.
control-calls-get-diff-comments-done = Read Review comments
# ensemblr_get_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-diff-comments-attempt = read Review comments

# The timeline line while ensemblr_add_diff_comments runs.
control-calls-add-diff-comments-pending = Adding Review comments
# The line once ensemblr_add_diff_comments is done.
control-calls-add-diff-comments-done = Added Review comments
# ensemblr_add_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-add-diff-comments-attempt = add Review comments

# The timeline line while ensemblr_resolve_diff_comments runs.
control-calls-resolve-diff-comments-pending = Resolving Review comments
# The line once ensemblr_resolve_diff_comments is done.
control-calls-resolve-diff-comments-done = Resolved Review comments
# ensemblr_resolve_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-resolve-diff-comments-attempt = resolve Review comments

# The timeline line while ensemblr_start_review runs.
control-calls-start-review-pending = Starting review
# The line once ensemblr_start_review is done.
control-calls-start-review-done = Started review
# ensemblr_start_review as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-review-attempt = start review

# The timeline line while ensemblr_linear_list_issues runs.
control-calls-linear-list-issues-pending = Listing Linear issues
# The line once ensemblr_linear_list_issues is done.
control-calls-linear-list-issues-done = Listed Linear issues
# ensemblr_linear_list_issues as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-list-issues-attempt = list Linear issues

# The timeline line while ensemblr_linear_get_issue runs.
control-calls-linear-get-issue-pending = Reading Linear issue
# The line once ensemblr_linear_get_issue is done.
control-calls-linear-get-issue-done = Read Linear issue
# ensemblr_linear_get_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-issue-attempt = read Linear issue

# The timeline line while ensemblr_linear_get_metadata runs.
control-calls-linear-get-metadata-pending = Reading Linear settings
# The line once ensemblr_linear_get_metadata is done.
control-calls-linear-get-metadata-done = Read Linear settings
# ensemblr_linear_get_metadata as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-metadata-attempt = read Linear settings

# The timeline line while ensemblr_linear_create_comment runs.
control-calls-linear-create-comment-pending = Commenting on Linear issue
# The line once ensemblr_linear_create_comment is done.
control-calls-linear-create-comment-done = Commented on Linear issue
# ensemblr_linear_create_comment as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-comment-attempt = comment on Linear issue

# The timeline line while ensemblr_linear_create_issue runs.
control-calls-linear-create-issue-pending = Creating Linear issue
# The line once ensemblr_linear_create_issue is done.
control-calls-linear-create-issue-done = Created Linear issue
# ensemblr_linear_create_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-issue-attempt = create Linear issue

# The timeline line while ensemblr_linear_update_issue runs.
control-calls-linear-update-issue-pending = Updating Linear issue
# The line once ensemblr_linear_update_issue is done.
control-calls-linear-update-issue-done = Updated Linear issue
# ensemblr_linear_update_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-update-issue-attempt = update Linear issue

# The timeline line while ensemblr_recall_memory runs.
control-calls-recall-memory-pending = Searching memory
# The line once ensemblr_recall_memory is done.
control-calls-recall-memory-done = Searched memory
# ensemblr_recall_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-recall-memory-attempt = search memory

# The timeline line while ensemblr_get_app_settings runs.
control-calls-get-app-settings-pending = Reading app settings
# The line once ensemblr_get_app_settings is done.
control-calls-get-app-settings-done = Read app settings
# ensemblr_get_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-app-settings-attempt = read app settings

# The timeline line while ensemblr_update_app_settings runs.
control-calls-update-app-settings-pending = Updating app settings
# The line once ensemblr_update_app_settings is done.
control-calls-update-app-settings-done = Updated app settings
# ensemblr_update_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-update-app-settings-attempt = update app settings

# The timeline line while ensemblr_ask_user_question runs.
control-calls-ask-user-question-pending = Asking you
# The line once ensemblr_ask_user_question is done.
control-calls-ask-user-question-done = Asked you
# ensemblr_ask_user_question as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-ask-user-question-attempt = ask you

# The timeline line while ensemblr_exit_plan_mode runs.
control-calls-exit-plan-mode-pending = Submitting plan
# The line once ensemblr_exit_plan_mode is done.
control-calls-exit-plan-mode-done = Submitted plan
# ensemblr_exit_plan_mode as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-exit-plan-mode-attempt = submit plan

# The line of a failed call. $attempt is the action as the end of the sentence ("open Chat tab").
control-calls-failed = Couldn't { $attempt }

# The line of a call the user stopped. $attempt is the action as the end of the sentence.
control-calls-stopped = Stopped trying to { $attempt }

# The line of a call the user refused. $attempt is the action as the end of the sentence.
control-calls-refused = Didn't { $attempt }

# The timeline line while a peer Orchestrator starts.
control-calls-peer-pending = Starting peer Orchestrator
# The line once a peer Orchestrator started.
control-calls-peer-done = Started peer Orchestrator
# Starting a peer Orchestrator as the end of "Couldn't …"; lowercase, no full stop.
control-calls-peer-attempt = start peer Orchestrator

# A Child worktree cut as the end of "Couldn't …"; lowercase.
control-calls-cut-attempt = cut

# A Child worktree merge as the end of "Couldn't …"; lowercase.
control-calls-merge-attempt = merge

# A Child worktree discard as the end of "Couldn't …"; lowercase.
control-calls-discard-attempt = discard

# The launch of a Session in a Child worktree which failed before it could be cut. $name is the worktree's name.
control-calls-cut-failed = Couldn't cut worktree { $name }

# A discard that could not finish. $name is the worktree's name.
control-calls-discard-failed = Couldn't discard worktree { $name }

# The title was kept because the call could not change it.
control-calls-title-kept = Kept tab title

# The branch name was kept because the call could not change it.
control-calls-branch-kept = Kept branch name

# A focus call whose target could not be shown.
control-calls-focus-unavailable = Couldn't show target

# A follow-up that waits for the chat to be ready.
control-calls-follow-up-deferred = Follow-up waiting

# A terminal start that restarted the terminal.
control-calls-terminal-restarted = Restarted terminal

# A terminal stop in progress.
control-calls-terminal-closing = Closing terminal

# A terminal stop that finished.
control-calls-terminal-closed = Closed terminal

# A review start that reused a review Session.
control-calls-review-reused = Reused review Session

# A question call whose questions got no answer.
control-calls-questions-unanswered = Questions unanswered

# A job cancel for a job that already ended.
control-calls-job-already-finished = Already finished

# A job cancel whose outcome isn't known.
control-calls-cancellation-status-unknown = Cancellation status unknown

# A job cancel that was requested.
control-calls-cancellation-requested = Requested job cancellation

# A pull request merge that was queued.
control-calls-merge-queued = Queued pull or merge request merge

# A job that failed.
control-calls-job-failed = Job failed

# A job that finished.
control-calls-job-finished = Job finished

# A job that was queued.
control-calls-job-queued = Queued job

# A job that started.
control-calls-job-running = Started job

# A completed wait with some sub-agents settled and others still working. $settled and $pending are counts.
control-calls-settled-and-working = { $settled } settled · { $pending } still working

# A completed wait: $count sub-agents settled.
control-calls-settled = { $count } settled

# A completed wait: $count sub-agents still working.
control-calls-still-working = { $count } still working

# A wait that finished. $count is how many sub-agents it waited for.
control-calls-wait-done = { $count ->
    [one] Waited for { $count } sub-agent
   *[other] Waited for { $count } sub-agents
}

# A wait that failed. $count is how many sub-agents.
control-calls-wait-failed = { $count ->
    [one] Couldn't wait for { $count } sub-agent
   *[other] Couldn't wait for { $count } sub-agents
}

# A wait the user refused. $count is how many sub-agents.
control-calls-wait-refused = { $count ->
    [one] Didn't wait for { $count } sub-agent
   *[other] Didn't wait for { $count } sub-agents
}

# A wait the user stopped. $count is how many sub-agents.
control-calls-wait-stopped = { $count ->
    [one] Stopped trying to wait for { $count } sub-agent
   *[other] Stopped trying to wait for { $count } sub-agents
}

# A wait in progress. $count is how many sub-agents.
control-calls-wait-running = { $count ->
    [one] Waiting for { $count } sub-agent
   *[other] Waiting for { $count } sub-agents
}

# A failed job with its process exit code. $code is the number.
control-calls-exit-code = Exit code { $code }

# A count of models in a call's detail line. $count is the number.
control-calls-count-models = { $count ->
    [one] { $count } model
   *[other] { $count } models
}

# A count of scripts in a call's detail line. $count is the number.
control-calls-count-scripts = { $count ->
    [one] { $count } script
   *[other] { $count } scripts
}

# A count of terminals in a call's detail line. $count is the number.
control-calls-count-terminals = { $count ->
    [one] { $count } terminal
   *[other] { $count } terminals
}

# A count of Projects in a call's detail line. $count is the number.
control-calls-count-projects = { $count ->
    [one] { $count } Project
   *[other] { $count } Projects
}

# A count of Workspaces in a call's detail line. $count is the number.
control-calls-count-workspaces = { $count ->
    [one] { $count } Workspace
   *[other] { $count } Workspaces
}

# A count of Child worktrees in a call's detail line. $count is the number.
control-calls-count-worktrees = { $count ->
    [one] { $count } Child worktree
   *[other] { $count } Child worktrees
}

# A count of tabs in a call's detail line. $count is the number.
control-calls-count-tabs = { $count ->
    [one] { $count } tab
   *[other] { $count } tabs
}

# A count of files in a call's detail line. $count is the number.
control-calls-count-files = { $count ->
    [one] { $count } file
   *[other] { $count } files
}

# A count of comments in a call's detail line. $count is the number.
control-calls-count-comments = { $count ->
    [one] { $count } comment
   *[other] { $count } comments
}

# A count of questions in a call's detail line. $count is the number.
control-calls-count-questions = { $count ->
    [one] { $count } question
   *[other] { $count } questions
}

# A count of issues in a call's detail line. $count is the number.
control-calls-count-issues = { $count ->
    [one] { $count } issue
   *[other] { $count } issues
}

# A count of teams in a call's detail line. $count is the number.
control-calls-count-teams = { $count ->
    [one] { $count } team
   *[other] { $count } teams
}

# A count of entries in a call's detail line. $count is the number.
control-calls-count-entries = { $count ->
    [one] { $count } entry
   *[other] { $count } entries
}

# A count of jobs in a call's detail line. $count is the number.
control-calls-count-jobs = { $count ->
    [one] { $count } job
   *[other] { $count } jobs
}

# The Setup script, as a terminal's kind.
control-calls-setup-script = Setup script

# A Run script, as a terminal's kind.
control-calls-run-script = Run script

# A shell, as a terminal's kind.
control-calls-shell = Shell

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-general = General

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-models = Models

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-providers = Providers

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-git = Git

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-appearance = Appearance

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-concierge = Concierge

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-experimental = Experimental

control-calls-kaneo-list-issues-pending = Listing Kaneo issues
control-calls-kaneo-list-issues-done = Listed Kaneo issues
control-calls-kaneo-list-issues-attempt = list Kaneo issues
control-calls-kaneo-get-issue-pending = Reading Kaneo issue
control-calls-kaneo-get-issue-done = Read Kaneo issue
control-calls-kaneo-get-issue-attempt = read Kaneo issue
control-calls-kaneo-get-metadata-pending = Reading Kaneo settings
control-calls-kaneo-get-metadata-done = Read Kaneo settings
control-calls-kaneo-get-metadata-attempt = read Kaneo settings
control-calls-kaneo-create-comment-pending = Commenting on Kaneo issue
control-calls-kaneo-create-comment-done = Commented on Kaneo issue
control-calls-kaneo-create-comment-attempt = comment on Kaneo issue
control-calls-kaneo-create-issue-pending = Creating Kaneo issue
control-calls-kaneo-create-issue-done = Created Kaneo issue
control-calls-kaneo-create-issue-attempt = create Kaneo issue
control-calls-kaneo-update-issue-pending = Updating Kaneo issue
control-calls-kaneo-update-issue-done = Updated Kaneo issue
control-calls-kaneo-update-issue-attempt = update Kaneo issue

# The timeline line while ensemblr_save_memory runs.
control-calls-save-memory-pending = Saving a memory

# The line once ensemblr_save_memory is done.
control-calls-save-memory-done = Saved a memory

# ensemblr_save_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-save-memory-attempt = save a memory

# The timeline line while ensemblr_delete_memory runs.
control-calls-delete-memory-pending = Deleting a memory

# The line once ensemblr_delete_memory is done.
control-calls-delete-memory-done = Deleted a memory

# ensemblr_delete_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-delete-memory-attempt = delete a memory

# The line once a save replaced an older memory.
control-calls-memory-updated = Updated a memory

# A count of memories in a call’s detail line. $count is the number.
control-calls-count-memories = { $count ->
    [one] { $count } memory
   *[other] { $count } memories
}
