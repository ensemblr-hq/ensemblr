## The Control layer's timeline lines: what each Ensemblr tool call says while it runs, when it is done and as the end of "Couldn't …".

# The timeline line while ensemblr_spawn_chat_tab runs.
control-calls-spawn-chat-tab-pending = 正在開啟聊天分頁
# The line once ensemblr_spawn_chat_tab is done.
control-calls-spawn-chat-tab-done = 已開啟聊天分頁
# ensemblr_spawn_chat_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-spawn-chat-tab-attempt = 開啟聊天分頁

# The timeline line while ensemblr_start_conversation runs.
control-calls-start-conversation-pending = 正在啟動子代理程式
# The line once ensemblr_start_conversation is done.
control-calls-start-conversation-done = 已啟動子代理程式
# ensemblr_start_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-conversation-attempt = 啟動子代理程式

# The timeline line while ensemblr_send_follow_up runs.
control-calls-send-follow-up-pending = 正在傳送後續訊息
# The line once ensemblr_send_follow_up is done.
control-calls-send-follow-up-done = 已傳送後續訊息
# ensemblr_send_follow_up as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-send-follow-up-attempt = 傳送後續訊息

# The timeline line while ensemblr_wait_for_agents runs.
control-calls-wait-for-agents-pending = 正在等候子代理程式
# The line once ensemblr_wait_for_agents is done.
control-calls-wait-for-agents-done = 已等候子代理程式
# ensemblr_wait_for_agents as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-agents-attempt = 等候子代理程式

# The timeline line while ensemblr_notify_orchestrator runs.
control-calls-notify-orchestrator-pending = 正在通知統籌代理程式
# The line once ensemblr_notify_orchestrator is done.
control-calls-notify-orchestrator-done = 已通知統籌代理程式
# ensemblr_notify_orchestrator as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-notify-orchestrator-attempt = 通知統籌代理程式

# The timeline line while ensemblr_message_concierge runs.
control-calls-message-concierge-pending = 正在傳訊息給 Concierge
# The line once ensemblr_message_concierge is done.
control-calls-message-concierge-done = 已傳訊息給 Concierge
# ensemblr_message_concierge as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-message-concierge-attempt = 傳訊息給 Concierge

# The timeline line while ensemblr_list_models runs.
control-calls-list-models-pending = 正在列出模型
# The line once ensemblr_list_models is done.
control-calls-list-models-done = 已列出模型
# ensemblr_list_models as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-models-attempt = 列出模型

# The timeline line while ensemblr_close_tab runs.
control-calls-close-tab-pending = 正在關閉分頁
# The line once ensemblr_close_tab is done.
control-calls-close-tab-done = 已關閉分頁
# ensemblr_close_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-close-tab-attempt = 關閉分頁

# The timeline line while ensemblr_start_terminal runs.
control-calls-start-terminal-pending = 正在啟動終端機
# The line once ensemblr_start_terminal is done.
control-calls-start-terminal-done = 已啟動終端機
# ensemblr_start_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-terminal-attempt = 啟動終端機

# The timeline line while ensemblr_list_run_scripts runs.
control-calls-list-run-scripts-pending = 正在列出執行指令碼
# The line once ensemblr_list_run_scripts is done.
control-calls-list-run-scripts-done = 已列出執行指令碼
# ensemblr_list_run_scripts as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-run-scripts-attempt = 列出執行指令碼

# The timeline line while ensemblr_stop_terminal runs.
control-calls-stop-terminal-pending = 正在停止終端機
# The line once ensemblr_stop_terminal is done.
control-calls-stop-terminal-done = 已停止終端機
# ensemblr_stop_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-stop-terminal-attempt = 停止終端機

# The timeline line while ensemblr_write_terminal runs.
control-calls-write-terminal-pending = 正在寫入終端機
# The line once ensemblr_write_terminal is done.
control-calls-write-terminal-done = 已寫入終端機
# ensemblr_write_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-write-terminal-attempt = 寫入終端機

# The timeline line while ensemblr_read_terminal_output runs.
control-calls-read-terminal-output-pending = 正在讀取終端機輸出
# The line once ensemblr_read_terminal_output is done.
control-calls-read-terminal-output-done = 已讀取終端機輸出
# ensemblr_read_terminal_output as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-terminal-output-attempt = 讀取終端機輸出

# The timeline line while ensemblr_run_queued runs.
control-calls-run-queued-pending = 正在提交作業
# The line once ensemblr_run_queued is done.
control-calls-run-queued-done = 已提交作業
# ensemblr_run_queued as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-run-queued-attempt = 提交作業

# The timeline line while ensemblr_wait_for_job runs.
control-calls-wait-for-job-pending = 正在等候作業
# The line once ensemblr_wait_for_job is done.
control-calls-wait-for-job-done = 已等候作業
# ensemblr_wait_for_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-job-attempt = 等候作業

# The timeline line while ensemblr_cancel_job runs.
control-calls-cancel-job-pending = 正在取消作業
# The line once ensemblr_cancel_job is done.
control-calls-cancel-job-done = 已取消作業
# ensemblr_cancel_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-cancel-job-attempt = 取消作業

# The timeline line while ensemblr_open_tab runs.
control-calls-open-tab-pending = 正在開啟預覽
# The line once ensemblr_open_tab is done.
control-calls-open-tab-done = 已開啟預覽
# ensemblr_open_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-open-tab-attempt = 開啟預覽

# The timeline line while ensemblr_focus_tab runs.
control-calls-focus-tab-pending = 正在切換至聊天分頁
# The line once ensemblr_focus_tab is done.
control-calls-focus-tab-done = 已切換至聊天分頁
# ensemblr_focus_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-tab-attempt = 切換至聊天分頁

# The timeline line while ensemblr_focus_dock_tab runs.
control-calls-focus-dock-tab-pending = 正在切換至底部面板分頁
# The line once ensemblr_focus_dock_tab is done.
control-calls-focus-dock-tab-done = 已切換至底部面板分頁
# ensemblr_focus_dock_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-dock-tab-attempt = 切換至底部面板分頁

# The timeline line while ensemblr_focus_panel runs.
control-calls-focus-panel-pending = 正在切換至面板
# The line once ensemblr_focus_panel is done.
control-calls-focus-panel-done = 已切換至面板
# ensemblr_focus_panel as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-panel-attempt = 切換至面板

# The timeline line while ensemblr_focus_workspace runs.
control-calls-focus-workspace-pending = 正在切換至工作區
# The line once ensemblr_focus_workspace is done.
control-calls-focus-workspace-done = 已切換至工作區
# ensemblr_focus_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-workspace-attempt = 切換至工作區

# The timeline line while ensemblr_create_workspace runs.
control-calls-create-workspace-pending = 正在建立工作區
# The line once ensemblr_create_workspace is done.
control-calls-create-workspace-done = 已建立工作區
# ensemblr_create_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-create-workspace-attempt = 建立工作區

# The timeline line while ensemblr_set_workspace_status runs.
control-calls-set-workspace-status-pending = 正在在看板上移動工作區
# The line once ensemblr_set_workspace_status is done.
control-calls-set-workspace-status-done = 已在看板上移動工作區
# ensemblr_set_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-workspace-status-attempt = 在看板上移動工作區

# The timeline line while ensemblr_merge_pull_request runs.
control-calls-merge-pull-request-pending = 正在合併拉取請求或合併請求
# The line once ensemblr_merge_pull_request is done.
control-calls-merge-pull-request-done = 已合併拉取請求或合併請求
# ensemblr_merge_pull_request as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-pull-request-attempt = 合併拉取請求或合併請求

# The timeline line while ensemblr_get_workspace_status runs.
control-calls-get-workspace-status-pending = 正在讀取工作區狀態
# The line once ensemblr_get_workspace_status is done.
control-calls-get-workspace-status-done = 已讀取工作區狀態
# ensemblr_get_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-status-attempt = 讀取工作區狀態
control-calls-get-linked-issue-pending = 正在讀取關聯議題
control-calls-get-linked-issue-done = 已讀取關聯議題
control-calls-get-linked-issue-attempt = 讀取關聯議題

# The timeline line while ensemblr_list_projects runs.
control-calls-list-projects-pending = 正在列出專案
# The line once ensemblr_list_projects is done.
control-calls-list-projects-done = 已列出專案
# ensemblr_list_projects as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-projects-attempt = 列出專案

# The timeline line while ensemblr_list_workspaces runs.
control-calls-list-workspaces-pending = 正在列出工作區
# The line once ensemblr_list_workspaces is done.
control-calls-list-workspaces-done = 已列出工作區
# ensemblr_list_workspaces as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-workspaces-attempt = 列出工作區

# The timeline line while ensemblr_list_worktrees runs.
control-calls-list-worktrees-pending = 正在列出子工作樹
# The line once ensemblr_list_worktrees is done.
control-calls-list-worktrees-done = 已列出子工作樹
# ensemblr_list_worktrees as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-worktrees-attempt = 列出子工作樹

# The timeline line while ensemblr_merge_worktree runs.
control-calls-merge-worktree-pending = 正在合併工作樹
# The line once ensemblr_merge_worktree is done.
control-calls-merge-worktree-done = 已合併工作樹
# ensemblr_merge_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-worktree-attempt = 合併工作樹

# The timeline line while ensemblr_discard_worktree runs.
control-calls-discard-worktree-pending = 正在捨棄工作樹
# The line once ensemblr_discard_worktree is done.
control-calls-discard-worktree-done = 已捨棄工作樹
# ensemblr_discard_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-discard-worktree-attempt = 捨棄工作樹

# The timeline line while ensemblr_list_tabs runs.
control-calls-list-tabs-pending = 正在列出聊天分頁
# The line once ensemblr_list_tabs is done.
control-calls-list-tabs-done = 已列出聊天分頁
# ensemblr_list_tabs as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-tabs-attempt = 列出聊天分頁

# The timeline line while ensemblr_list_terminals runs.
control-calls-list-terminals-pending = 正在列出終端機
# The line once ensemblr_list_terminals is done.
control-calls-list-terminals-done = 已列出終端機
# ensemblr_list_terminals as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-terminals-attempt = 列出終端機

# The timeline line while ensemblr_set_name runs.
control-calls-set-name-pending = 正在重新命名分頁
# The line once ensemblr_set_name is done.
control-calls-set-name-done = 已重新命名分頁
# ensemblr_set_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-name-attempt = 重新命名分頁

# The timeline line while ensemblr_set_branch_name runs.
control-calls-set-branch-name-pending = 正在重新命名分支
# The line once ensemblr_set_branch_name is done.
control-calls-set-branch-name-done = 已重新命名分支
# ensemblr_set_branch_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-branch-name-attempt = 重新命名分支

# The timeline line while ensemblr_set_summary runs.
control-calls-set-summary-pending = 正在儲存工作階段摘要
# The line once ensemblr_set_summary is done.
control-calls-set-summary-done = 已儲存工作階段摘要
# ensemblr_set_summary as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-summary-attempt = 儲存工作階段摘要

# The timeline line while ensemblr_get_conversation_status runs.
control-calls-get-conversation-status-pending = 正在檢查工作階段狀態
# The line once ensemblr_get_conversation_status is done.
control-calls-get-conversation-status-done = 已檢查工作階段狀態
# ensemblr_get_conversation_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-conversation-status-attempt = 檢查工作階段狀態

# The timeline line while ensemblr_get_last_message runs.
control-calls-get-last-message-pending = 正在讀取報告
# The line once ensemblr_get_last_message is done.
control-calls-get-last-message-done = 已讀取報告
# ensemblr_get_last_message as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-last-message-attempt = 讀取報告

# The timeline line while ensemblr_read_conversation runs.
control-calls-read-conversation-pending = 正在讀取工作階段的歷史記錄
# The line once ensemblr_read_conversation is done.
control-calls-read-conversation-done = 已讀取工作階段的歷史記錄
# ensemblr_read_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-conversation-attempt = 讀取工作階段的歷史記錄

# The timeline line while ensemblr_get_workspace_diff runs.
control-calls-get-workspace-diff-pending = 正在讀取工作區的差異
# The line once ensemblr_get_workspace_diff is done.
control-calls-get-workspace-diff-done = 已讀取工作區的差異
# ensemblr_get_workspace_diff as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-diff-attempt = 讀取工作區的差異

# The timeline line while ensemblr_get_diff_comments runs.
control-calls-get-diff-comments-pending = 正在讀取審查留言
# The line once ensemblr_get_diff_comments is done.
control-calls-get-diff-comments-done = 已讀取審查留言
# ensemblr_get_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-diff-comments-attempt = 讀取審查留言

# The timeline line while ensemblr_add_diff_comments runs.
control-calls-add-diff-comments-pending = 正在新增審查留言
# The line once ensemblr_add_diff_comments is done.
control-calls-add-diff-comments-done = 已新增審查留言
# ensemblr_add_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-add-diff-comments-attempt = 新增審查留言

# The timeline line while ensemblr_resolve_diff_comments runs.
control-calls-resolve-diff-comments-pending = 正在將審查留言標為已解決
# The line once ensemblr_resolve_diff_comments is done.
control-calls-resolve-diff-comments-done = 已將審查留言標為已解決
# ensemblr_resolve_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-resolve-diff-comments-attempt = 將審查留言標為已解決

# The timeline line while ensemblr_start_review runs.
control-calls-start-review-pending = 正在開始審查
# The line once ensemblr_start_review is done.
control-calls-start-review-done = 已開始審查
# ensemblr_start_review as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-review-attempt = 開始審查

# The timeline line while ensemblr_linear_list_issues runs.
control-calls-linear-list-issues-pending = 正在列出 Linear 議題
# The line once ensemblr_linear_list_issues is done.
control-calls-linear-list-issues-done = 已列出 Linear 議題
# ensemblr_linear_list_issues as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-list-issues-attempt = 列出 Linear 議題

# The timeline line while ensemblr_linear_get_issue runs.
control-calls-linear-get-issue-pending = 正在讀取 Linear 議題
# The line once ensemblr_linear_get_issue is done.
control-calls-linear-get-issue-done = 已讀取 Linear 議題
# ensemblr_linear_get_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-issue-attempt = 讀取 Linear 議題

# The timeline line while ensemblr_linear_get_metadata runs.
control-calls-linear-get-metadata-pending = 正在讀取 Linear 設定
# The line once ensemblr_linear_get_metadata is done.
control-calls-linear-get-metadata-done = 已讀取 Linear 設定
# ensemblr_linear_get_metadata as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-metadata-attempt = 讀取 Linear 設定

# The timeline line while ensemblr_linear_create_comment runs.
control-calls-linear-create-comment-pending = 正在在 Linear 議題留言
# The line once ensemblr_linear_create_comment is done.
control-calls-linear-create-comment-done = 已在 Linear 議題留言
# ensemblr_linear_create_comment as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-comment-attempt = 在 Linear 議題留言

# The timeline line while ensemblr_linear_create_issue runs.
control-calls-linear-create-issue-pending = 正在建立 Linear 議題
# The line once ensemblr_linear_create_issue is done.
control-calls-linear-create-issue-done = 已建立 Linear 議題
# ensemblr_linear_create_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-issue-attempt = 建立 Linear 議題

# The timeline line while ensemblr_linear_update_issue runs.
control-calls-linear-update-issue-pending = 正在更新 Linear 議題
# The line once ensemblr_linear_update_issue is done.
control-calls-linear-update-issue-done = 已更新 Linear 議題
# ensemblr_linear_update_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-update-issue-attempt = 更新 Linear 議題

# The timeline line while ensemblr_recall_memory runs.
control-calls-recall-memory-pending = 正在搜尋記憶
# The line once ensemblr_recall_memory is done.
control-calls-recall-memory-done = 已搜尋記憶
# ensemblr_recall_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-recall-memory-attempt = 搜尋記憶

# The timeline line while ensemblr_get_app_settings runs.
control-calls-get-app-settings-pending = 正在讀取應用程式設定
# The line once ensemblr_get_app_settings is done.
control-calls-get-app-settings-done = 已讀取應用程式設定
# ensemblr_get_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-app-settings-attempt = 讀取應用程式設定

# The timeline line while ensemblr_update_app_settings runs.
control-calls-update-app-settings-pending = 正在更新應用程式設定
# The line once ensemblr_update_app_settings is done.
control-calls-update-app-settings-done = 已更新應用程式設定
# ensemblr_update_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-update-app-settings-attempt = 更新應用程式設定

# The timeline line while ensemblr_ask_user_question runs.
control-calls-ask-user-question-pending = 正在向你提問
# The line once ensemblr_ask_user_question is done.
control-calls-ask-user-question-done = 已向你提問
# ensemblr_ask_user_question as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-ask-user-question-attempt = 向你提問

# The timeline line while ensemblr_exit_plan_mode runs.
control-calls-exit-plan-mode-pending = 正在提交計畫
# The line once ensemblr_exit_plan_mode is done.
control-calls-exit-plan-mode-done = 已提交計畫
# ensemblr_exit_plan_mode as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-exit-plan-mode-attempt = 提交計畫

# The line of a failed call. $attempt is the action as the end of the sentence ("open Chat tab").
control-calls-failed = 無法{ $attempt }

# The line of a call the user stopped. $attempt is the action as the end of the sentence.
control-calls-stopped = 已停止嘗試{ $attempt }

# The line of a call the user refused. $attempt is the action as the end of the sentence.
control-calls-refused = 未{ $attempt }

# The timeline line while a peer Orchestrator starts.
control-calls-peer-pending = 正在啟動同層統籌代理程式
# The line once a peer Orchestrator started.
control-calls-peer-done = 已啟動同層統籌代理程式
# Starting a peer Orchestrator as the end of "Couldn't …"; lowercase, no full stop.
control-calls-peer-attempt = 啟動同層統籌代理程式

# A Child worktree cut as the end of "Couldn't …"; lowercase.
control-calls-cut-attempt = 建立

# A Child worktree merge as the end of "Couldn't …"; lowercase.
control-calls-merge-attempt = 合併

# A Child worktree discard as the end of "Couldn't …"; lowercase.
control-calls-discard-attempt = 捨棄

# The launch of a Session in a Child worktree which failed before it could be cut. $name is the worktree's name.
control-calls-cut-failed = 無法建立工作樹 { $name }

# A discard that could not finish. $name is the worktree's name.
control-calls-discard-failed = 無法捨棄工作樹 { $name }

# The title was kept because the call could not change it.
control-calls-title-kept = 已保留分頁標題

# The branch name was kept because the call could not change it.
control-calls-branch-kept = 已保留分支名稱

# A focus call whose target could not be shown.
control-calls-focus-unavailable = 無法顯示目標

# A follow-up that waits for the chat to be ready.
control-calls-follow-up-deferred = 後續訊息等候中

# A terminal start that restarted the terminal.
control-calls-terminal-restarted = 已重新啟動終端機

# A terminal stop in progress.
control-calls-terminal-closing = 正在關閉終端機

# A terminal stop that finished.
control-calls-terminal-closed = 已關閉終端機

# A review start that reused a review Session.
control-calls-review-reused = 已沿用審查工作階段

# A question call whose questions got no answer.
control-calls-questions-unanswered = 問題未回答

# A job cancel for a job that already ended.
control-calls-job-already-finished = 已結束

# A job cancel whose outcome isn't known.
control-calls-cancellation-status-unknown = 取消狀態不明

# A job cancel that was requested.
control-calls-cancellation-requested = 已要求取消作業

# A pull request merge that was queued.
control-calls-merge-queued = 拉取請求或合併請求的合併已加入佇列

# A job that failed.
control-calls-job-failed = 作業失敗

# A job that finished.
control-calls-job-finished = 作業已結束

# A job that was queued.
control-calls-job-queued = 作業已加入佇列

# A job that started.
control-calls-job-running = 作業已開始

# A completed wait with some sub-agents settled and others still working. $settled and $pending are counts.
control-calls-settled-and-working = { $settled } 個已結束 · { $pending } 個仍在處理

# A completed wait: $count sub-agents settled.
control-calls-settled = { $count } 個已結束

# A completed wait: $count sub-agents still working.
control-calls-still-working = { $count } 個仍在處理

# A wait that finished. $count is how many sub-agents it waited for.
control-calls-wait-done = 已等候 { $count } 個子代理程式

# A wait that failed. $count is how many sub-agents.
control-calls-wait-failed = 無法等候 { $count } 個子代理程式

# A wait the user refused. $count is how many sub-agents.
control-calls-wait-refused = 未等候 { $count } 個子代理程式

# A wait the user stopped. $count is how many sub-agents.
control-calls-wait-stopped = 已停止嘗試等候 { $count } 個子代理程式

# A wait in progress. $count is how many sub-agents.
control-calls-wait-running = 正在等候 { $count } 個子代理程式

# A failed job with its process exit code. $code is the number.
control-calls-exit-code = 結束代碼 { $code }

# A count of models in a call's detail line. $count is the number.
control-calls-count-models = { $count } 個模型

# A count of scripts in a call's detail line. $count is the number.
control-calls-count-scripts = { $count } 個指令碼

# A count of terminals in a call's detail line. $count is the number.
control-calls-count-terminals = { $count } 個終端機

# A count of Projects in a call's detail line. $count is the number.
control-calls-count-projects = { $count } 個專案

# A count of Workspaces in a call's detail line. $count is the number.
control-calls-count-workspaces = { $count } 個工作區

# A count of Child worktrees in a call's detail line. $count is the number.
control-calls-count-worktrees = { $count } 個子工作樹

# A count of tabs in a call's detail line. $count is the number.
control-calls-count-tabs = { $count } 個分頁

# A count of files in a call's detail line. $count is the number.
control-calls-count-files = { $count } 個檔案

# A count of comments in a call's detail line. $count is the number.
control-calls-count-comments = { $count } 則留言

# A count of questions in a call's detail line. $count is the number.
control-calls-count-questions = { $count } 個問題

# A count of issues in a call's detail line. $count is the number.
control-calls-count-issues = { $count } 個議題

# A count of teams in a call's detail line. $count is the number.
control-calls-count-teams = { $count } 個團隊

# A count of entries in a call's detail line. $count is the number.
control-calls-count-entries = { $count } 個項目

# A count of jobs in a call's detail line. $count is the number.
control-calls-count-jobs = { $count } 項作業

# The Setup script, as a terminal's kind.
control-calls-setup-script = 設定指令碼

# A Run script, as a terminal's kind.
control-calls-run-script = 執行指令碼

# A shell, as a terminal's kind.
# Same as English.
control-calls-shell = Shell

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-general = 一般

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-models = 模型

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-providers = 供應商

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-git = Git

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-appearance = 外觀

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-concierge = Concierge

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-experimental = 實驗性功能

control-calls-kaneo-list-issues-pending = 正在列出 Kaneo 議題
control-calls-kaneo-list-issues-done = 已列出 Kaneo 議題
control-calls-kaneo-list-issues-attempt = 列出 Kaneo 議題
control-calls-kaneo-get-issue-pending = 正在讀取 Kaneo 議題
control-calls-kaneo-get-issue-done = 已讀取 Kaneo 議題
control-calls-kaneo-get-issue-attempt = 讀取 Kaneo 議題
control-calls-kaneo-get-metadata-pending = 正在讀取 Kaneo 設定
control-calls-kaneo-get-metadata-done = 已讀取 Kaneo 設定
control-calls-kaneo-get-metadata-attempt = 讀取 Kaneo 設定
control-calls-kaneo-create-comment-pending = 正在在 Kaneo 議題留言
control-calls-kaneo-create-comment-done = 已在 Kaneo 議題留言
control-calls-kaneo-create-comment-attempt = 在 Kaneo 議題留言
control-calls-kaneo-create-issue-pending = 正在建立 Kaneo 議題
control-calls-kaneo-create-issue-done = 已建立 Kaneo 議題
control-calls-kaneo-create-issue-attempt = 建立 Kaneo 議題
control-calls-kaneo-update-issue-pending = 正在更新 Kaneo 議題
control-calls-kaneo-update-issue-done = 已更新 Kaneo 議題
control-calls-kaneo-update-issue-attempt = 更新 Kaneo 議題

# The timeline line while ensemblr_save_memory runs.
control-calls-save-memory-pending = 正在儲存記憶

# The line once ensemblr_save_memory is done.
control-calls-save-memory-done = 已儲存記憶

# ensemblr_save_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-save-memory-attempt = 儲存記憶

# The timeline line while ensemblr_delete_memory runs.
control-calls-delete-memory-pending = 正在刪除記憶

# The line once ensemblr_delete_memory is done.
control-calls-delete-memory-done = 已刪除記憶

# ensemblr_delete_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-delete-memory-attempt = 刪除記憶

# The line once a save replaced an older memory.
control-calls-memory-updated = 已更新記憶

# A count of memories in a call’s detail line. $count is the number.
control-calls-count-memories = { $count } 則記憶
