## The Control layer's timeline lines: what each Ensemblr tool call says while it runs, when it is done and as the end of "Couldn't …".

# The timeline line while ensemblr_spawn_chat_tab runs.
control-calls-spawn-chat-tab-pending = 正在打开聊天标签页
# The line once ensemblr_spawn_chat_tab is done.
control-calls-spawn-chat-tab-done = 已打开聊天标签页
# ensemblr_spawn_chat_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-spawn-chat-tab-attempt = 打开聊天标签页

# The timeline line while ensemblr_start_conversation runs.
control-calls-start-conversation-pending = 正在启动子智能体
# The line once ensemblr_start_conversation is done.
control-calls-start-conversation-done = 已启动子智能体
# ensemblr_start_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-conversation-attempt = 启动子智能体

# The timeline line while ensemblr_send_follow_up runs.
control-calls-send-follow-up-pending = 正在发送后续消息
# The line once ensemblr_send_follow_up is done.
control-calls-send-follow-up-done = 已发送后续消息
# ensemblr_send_follow_up as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-send-follow-up-attempt = 发送后续消息

# The timeline line while ensemblr_wait_for_agents runs.
control-calls-wait-for-agents-pending = 正在等待子智能体
# The line once ensemblr_wait_for_agents is done.
control-calls-wait-for-agents-done = 已等待子智能体
# ensemblr_wait_for_agents as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-agents-attempt = 等待子智能体

# The timeline line while ensemblr_notify_orchestrator runs.
control-calls-notify-orchestrator-pending = 正在通知协调者
# The line once ensemblr_notify_orchestrator is done.
control-calls-notify-orchestrator-done = 已通知协调者
# ensemblr_notify_orchestrator as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-notify-orchestrator-attempt = 通知协调者

# The timeline line while ensemblr_message_concierge runs.
control-calls-message-concierge-pending = 正在向 Concierge 发消息
# The line once ensemblr_message_concierge is done.
control-calls-message-concierge-done = 已向 Concierge 发消息
# ensemblr_message_concierge as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-message-concierge-attempt = 向 Concierge 发消息

# The timeline line while ensemblr_list_models runs.
control-calls-list-models-pending = 正在列出模型
# The line once ensemblr_list_models is done.
control-calls-list-models-done = 已列出模型
# ensemblr_list_models as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-models-attempt = 列出模型

# The timeline line while ensemblr_close_tab runs.
control-calls-close-tab-pending = 正在关闭标签页
# The line once ensemblr_close_tab is done.
control-calls-close-tab-done = 已关闭标签页
# ensemblr_close_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-close-tab-attempt = 关闭标签页

# The timeline line while ensemblr_start_terminal runs.
control-calls-start-terminal-pending = 正在启动终端
# The line once ensemblr_start_terminal is done.
control-calls-start-terminal-done = 已启动终端
# ensemblr_start_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-terminal-attempt = 启动终端

# The timeline line while ensemblr_list_run_scripts runs.
control-calls-list-run-scripts-pending = 正在列出运行脚本
# The line once ensemblr_list_run_scripts is done.
control-calls-list-run-scripts-done = 已列出运行脚本
# ensemblr_list_run_scripts as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-run-scripts-attempt = 列出运行脚本

# The timeline line while ensemblr_stop_terminal runs.
control-calls-stop-terminal-pending = 正在停止终端
# The line once ensemblr_stop_terminal is done.
control-calls-stop-terminal-done = 已停止终端
# ensemblr_stop_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-stop-terminal-attempt = 停止终端

# The timeline line while ensemblr_write_terminal runs.
control-calls-write-terminal-pending = 正在写入终端
# The line once ensemblr_write_terminal is done.
control-calls-write-terminal-done = 已写入终端
# ensemblr_write_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-write-terminal-attempt = 写入终端

# The timeline line while ensemblr_read_terminal_output runs.
control-calls-read-terminal-output-pending = 正在读取终端输出
# The line once ensemblr_read_terminal_output is done.
control-calls-read-terminal-output-done = 已读取终端输出
# ensemblr_read_terminal_output as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-terminal-output-attempt = 读取终端输出

# The timeline line while ensemblr_run_queued runs.
control-calls-run-queued-pending = 正在提交作业
# The line once ensemblr_run_queued is done.
control-calls-run-queued-done = 已提交作业
# ensemblr_run_queued as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-run-queued-attempt = 提交作业

# The timeline line while ensemblr_wait_for_job runs.
control-calls-wait-for-job-pending = 正在等待作业
# The line once ensemblr_wait_for_job is done.
control-calls-wait-for-job-done = 已等待作业
# ensemblr_wait_for_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-job-attempt = 等待作业

# The timeline line while ensemblr_cancel_job runs.
control-calls-cancel-job-pending = 正在取消作业
# The line once ensemblr_cancel_job is done.
control-calls-cancel-job-done = 已取消作业
# ensemblr_cancel_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-cancel-job-attempt = 取消作业

# The timeline line while ensemblr_open_tab runs.
control-calls-open-tab-pending = 正在打开预览
# The line once ensemblr_open_tab is done.
control-calls-open-tab-done = 已打开预览
# ensemblr_open_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-open-tab-attempt = 打开预览

# The timeline line while ensemblr_focus_tab runs.
control-calls-focus-tab-pending = 正在切到聊天标签页
# The line once ensemblr_focus_tab is done.
control-calls-focus-tab-done = 已切到聊天标签页
# ensemblr_focus_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-tab-attempt = 切到聊天标签页

# The timeline line while ensemblr_focus_dock_tab runs.
control-calls-focus-dock-tab-pending = 正在切到底栏标签页
# The line once ensemblr_focus_dock_tab is done.
control-calls-focus-dock-tab-done = 已切到底栏标签页
# ensemblr_focus_dock_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-dock-tab-attempt = 切到底栏标签页

# The timeline line while ensemblr_focus_panel runs.
control-calls-focus-panel-pending = 正在切到面板
# The line once ensemblr_focus_panel is done.
control-calls-focus-panel-done = 已切到面板
# ensemblr_focus_panel as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-panel-attempt = 切到面板

# The timeline line while ensemblr_focus_workspace runs.
control-calls-focus-workspace-pending = 正在切到工作区
# The line once ensemblr_focus_workspace is done.
control-calls-focus-workspace-done = 已切到工作区
# ensemblr_focus_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-workspace-attempt = 切到工作区

# The timeline line while ensemblr_create_workspace runs.
control-calls-create-workspace-pending = 正在创建工作区
# The line once ensemblr_create_workspace is done.
control-calls-create-workspace-done = 已创建工作区
# ensemblr_create_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-create-workspace-attempt = 创建工作区

# The timeline line while ensemblr_set_workspace_status runs.
control-calls-set-workspace-status-pending = 正在看板上移动工作区
# The line once ensemblr_set_workspace_status is done.
control-calls-set-workspace-status-done = 已在看板上移动工作区
# ensemblr_set_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-workspace-status-attempt = 在看板上移动工作区

# The timeline line while ensemblr_merge_pull_request runs.
control-calls-merge-pull-request-pending = 正在合并拉取请求或合并请求
# The line once ensemblr_merge_pull_request is done.
control-calls-merge-pull-request-done = 已合并拉取请求或合并请求
# ensemblr_merge_pull_request as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-pull-request-attempt = 合并拉取请求或合并请求

# The timeline line while ensemblr_get_workspace_status runs.
control-calls-get-workspace-status-pending = 正在读取工作区状态
# The line once ensemblr_get_workspace_status is done.
control-calls-get-workspace-status-done = 已读取工作区状态
# ensemblr_get_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-status-attempt = 读取工作区状态
control-calls-get-linked-issue-pending = 正在读取关联事项
control-calls-get-linked-issue-done = 已读取关联事项
control-calls-get-linked-issue-attempt = 读取关联事项

# The timeline line while ensemblr_list_projects runs.
control-calls-list-projects-pending = 正在列出项目
# The line once ensemblr_list_projects is done.
control-calls-list-projects-done = 已列出项目
# ensemblr_list_projects as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-projects-attempt = 列出项目

# The timeline line while ensemblr_list_workspaces runs.
control-calls-list-workspaces-pending = 正在列出工作区
# The line once ensemblr_list_workspaces is done.
control-calls-list-workspaces-done = 已列出工作区
# ensemblr_list_workspaces as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-workspaces-attempt = 列出工作区

# The timeline line while ensemblr_list_worktrees runs.
control-calls-list-worktrees-pending = 正在列出子工作树
# The line once ensemblr_list_worktrees is done.
control-calls-list-worktrees-done = 已列出子工作树
# ensemblr_list_worktrees as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-worktrees-attempt = 列出子工作树

# The timeline line while ensemblr_merge_worktree runs.
control-calls-merge-worktree-pending = 正在合并工作树
# The line once ensemblr_merge_worktree is done.
control-calls-merge-worktree-done = 已合并工作树
# ensemblr_merge_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-worktree-attempt = 合并工作树

# The timeline line while ensemblr_discard_worktree runs.
control-calls-discard-worktree-pending = 正在丢弃工作树
# The line once ensemblr_discard_worktree is done.
control-calls-discard-worktree-done = 已丢弃工作树
# ensemblr_discard_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-discard-worktree-attempt = 丢弃工作树

# The timeline line while ensemblr_list_tabs runs.
control-calls-list-tabs-pending = 正在列出聊天标签页
# The line once ensemblr_list_tabs is done.
control-calls-list-tabs-done = 已列出聊天标签页
# ensemblr_list_tabs as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-tabs-attempt = 列出聊天标签页

# The timeline line while ensemblr_list_terminals runs.
control-calls-list-terminals-pending = 正在列出终端
# The line once ensemblr_list_terminals is done.
control-calls-list-terminals-done = 已列出终端
# ensemblr_list_terminals as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-terminals-attempt = 列出终端

# The timeline line while ensemblr_set_name runs.
control-calls-set-name-pending = 正在重命名标签页
# The line once ensemblr_set_name is done.
control-calls-set-name-done = 已重命名标签页
# ensemblr_set_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-name-attempt = 重命名标签页

# The timeline line while ensemblr_set_branch_name runs.
control-calls-set-branch-name-pending = 正在重命名分支
# The line once ensemblr_set_branch_name is done.
control-calls-set-branch-name-done = 已重命名分支
# ensemblr_set_branch_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-branch-name-attempt = 重命名分支

# The timeline line while ensemblr_set_summary runs.
control-calls-set-summary-pending = 正在保存会话摘要
# The line once ensemblr_set_summary is done.
control-calls-set-summary-done = 已保存会话摘要
# ensemblr_set_summary as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-summary-attempt = 保存会话摘要

# The timeline line while ensemblr_get_conversation_status runs.
control-calls-get-conversation-status-pending = 正在检查会话状态
# The line once ensemblr_get_conversation_status is done.
control-calls-get-conversation-status-done = 已检查会话状态
# ensemblr_get_conversation_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-conversation-status-attempt = 检查会话状态

# The timeline line while ensemblr_get_last_message runs.
control-calls-get-last-message-pending = 正在读取报告
# The line once ensemblr_get_last_message is done.
control-calls-get-last-message-done = 已读取报告
# ensemblr_get_last_message as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-last-message-attempt = 读取报告

# The timeline line while ensemblr_read_conversation runs.
control-calls-read-conversation-pending = 正在读取会话历史
# The line once ensemblr_read_conversation is done.
control-calls-read-conversation-done = 已读取会话历史
# ensemblr_read_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-conversation-attempt = 读取会话历史

# The timeline line while ensemblr_get_workspace_diff runs.
control-calls-get-workspace-diff-pending = 正在读取工作区差异
# The line once ensemblr_get_workspace_diff is done.
control-calls-get-workspace-diff-done = 已读取工作区差异
# ensemblr_get_workspace_diff as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-diff-attempt = 读取工作区差异

# The timeline line while ensemblr_get_diff_comments runs.
control-calls-get-diff-comments-pending = 正在读取审查评论
# The line once ensemblr_get_diff_comments is done.
control-calls-get-diff-comments-done = 已读取审查评论
# ensemblr_get_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-diff-comments-attempt = 读取审查评论

# The timeline line while ensemblr_add_diff_comments runs.
control-calls-add-diff-comments-pending = 正在添加审查评论
# The line once ensemblr_add_diff_comments is done.
control-calls-add-diff-comments-done = 已添加审查评论
# ensemblr_add_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-add-diff-comments-attempt = 添加审查评论

# The timeline line while ensemblr_resolve_diff_comments runs.
control-calls-resolve-diff-comments-pending = 正在解决审查评论
# The line once ensemblr_resolve_diff_comments is done.
control-calls-resolve-diff-comments-done = 已解决审查评论
# ensemblr_resolve_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-resolve-diff-comments-attempt = 解决审查评论

# The timeline line while ensemblr_start_review runs.
control-calls-start-review-pending = 正在发起审查
# The line once ensemblr_start_review is done.
control-calls-start-review-done = 已发起审查
# ensemblr_start_review as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-review-attempt = 发起审查

# The timeline line while ensemblr_linear_list_issues runs.
control-calls-linear-list-issues-pending = 正在列出 Linear 事项
# The line once ensemblr_linear_list_issues is done.
control-calls-linear-list-issues-done = 已列出 Linear 事项
# ensemblr_linear_list_issues as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-list-issues-attempt = 列出 Linear 事项

# The timeline line while ensemblr_linear_get_issue runs.
control-calls-linear-get-issue-pending = 正在读取 Linear 事项
# The line once ensemblr_linear_get_issue is done.
control-calls-linear-get-issue-done = 已读取 Linear 事项
# ensemblr_linear_get_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-issue-attempt = 读取 Linear 事项

# The timeline line while ensemblr_linear_get_metadata runs.
control-calls-linear-get-metadata-pending = 正在读取 Linear 设置
# The line once ensemblr_linear_get_metadata is done.
control-calls-linear-get-metadata-done = 已读取 Linear 设置
# ensemblr_linear_get_metadata as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-metadata-attempt = 读取 Linear 设置

# The timeline line while ensemblr_linear_create_comment runs.
control-calls-linear-create-comment-pending = 正在 Linear 事项中发表评论
# The line once ensemblr_linear_create_comment is done.
control-calls-linear-create-comment-done = 已在 Linear 事项中发表评论
# ensemblr_linear_create_comment as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-comment-attempt = 在 Linear 事项中发表评论

# The timeline line while ensemblr_linear_create_issue runs.
control-calls-linear-create-issue-pending = 正在创建 Linear 事项
# The line once ensemblr_linear_create_issue is done.
control-calls-linear-create-issue-done = 已创建 Linear 事项
# ensemblr_linear_create_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-issue-attempt = 创建 Linear 事项

# The timeline line while ensemblr_linear_update_issue runs.
control-calls-linear-update-issue-pending = 正在更新 Linear 事项
# The line once ensemblr_linear_update_issue is done.
control-calls-linear-update-issue-done = 已更新 Linear 事项
# ensemblr_linear_update_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-update-issue-attempt = 更新 Linear 事项

# The timeline line while ensemblr_recall_memory runs.
control-calls-recall-memory-pending = 正在搜索记忆
# The line once ensemblr_recall_memory is done.
control-calls-recall-memory-done = 已搜索记忆
# ensemblr_recall_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-recall-memory-attempt = 搜索记忆

# The timeline line while ensemblr_get_app_settings runs.
control-calls-get-app-settings-pending = 正在读取应用设置
# The line once ensemblr_get_app_settings is done.
control-calls-get-app-settings-done = 已读取应用设置
# ensemblr_get_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-app-settings-attempt = 读取应用设置

# The timeline line while ensemblr_update_app_settings runs.
control-calls-update-app-settings-pending = 正在更新应用设置
# The line once ensemblr_update_app_settings is done.
control-calls-update-app-settings-done = 已更新应用设置
# ensemblr_update_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-update-app-settings-attempt = 更新应用设置

# The timeline line while ensemblr_ask_user_question runs.
control-calls-ask-user-question-pending = 正在向你提问
# The line once ensemblr_ask_user_question is done.
control-calls-ask-user-question-done = 已向你提问
# ensemblr_ask_user_question as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-ask-user-question-attempt = 向你提问

# The timeline line while ensemblr_exit_plan_mode runs.
control-calls-exit-plan-mode-pending = 正在提交计划
# The line once ensemblr_exit_plan_mode is done.
control-calls-exit-plan-mode-done = 已提交计划
# ensemblr_exit_plan_mode as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-exit-plan-mode-attempt = 提交计划

# The line of a failed call. $attempt is the action as the end of the sentence ("open Chat tab").
control-calls-failed = 无法{ $attempt }

# The line of a call the user stopped. $attempt is the action as the end of the sentence.
control-calls-stopped = 已停止尝试{ $attempt }

# The line of a call the user refused. $attempt is the action as the end of the sentence.
control-calls-refused = 未{ $attempt }

# The timeline line while a peer Orchestrator starts.
control-calls-peer-pending = 正在启动并行协调者
# The line once a peer Orchestrator started.
control-calls-peer-done = 已启动并行协调者
# Starting a peer Orchestrator as the end of "Couldn't …"; lowercase, no full stop.
control-calls-peer-attempt = 启动并行协调者

# A Child worktree cut as the end of "Couldn't …"; lowercase.
control-calls-cut-attempt = 创建

# A Child worktree merge as the end of "Couldn't …"; lowercase.
control-calls-merge-attempt = 合并

# A Child worktree discard as the end of "Couldn't …"; lowercase.
control-calls-discard-attempt = 丢弃

# The launch of a Session in a Child worktree which failed before it could be cut. $name is the worktree's name.
control-calls-cut-failed = 无法创建工作树 { $name }

# A discard that could not finish. $name is the worktree's name.
control-calls-discard-failed = 无法丢弃工作树 { $name }

# The title was kept because the call could not change it.
control-calls-title-kept = 已保留标签页标题

# The branch name was kept because the call could not change it.
control-calls-branch-kept = 已保留分支名称

# A focus call whose target could not be shown.
control-calls-focus-unavailable = 无法显示目标

# A follow-up that waits for the chat to be ready.
control-calls-follow-up-deferred = 后续消息等待发送

# A terminal start that restarted the terminal.
control-calls-terminal-restarted = 已重启终端

# A terminal stop in progress.
control-calls-terminal-closing = 正在关闭终端

# A terminal stop that finished.
control-calls-terminal-closed = 已关闭终端

# A review start that reused a review Session.
control-calls-review-reused = 已复用审查会话

# A question call whose questions got no answer.
control-calls-questions-unanswered = 问题未回答

# A job cancel for a job that already ended.
control-calls-job-already-finished = 已经完成

# A job cancel whose outcome isn't known.
control-calls-cancellation-status-unknown = 取消状态未知

# A job cancel that was requested.
control-calls-cancellation-requested = 已请求取消作业

# A pull request merge that was queued.
control-calls-merge-queued = 拉取请求或合并请求的合并已进入队列

# A job that failed.
control-calls-job-failed = 作业失败

# A job that finished.
control-calls-job-finished = 作业已完成

# A job that was queued.
control-calls-job-queued = 作业已进入队列

# A job that started.
control-calls-job-running = 作业已启动

# A completed wait with some sub-agents settled and others still working. $settled and $pending are counts.
control-calls-settled-and-working = { $settled } 个已结束 · { $pending } 个仍在工作

# A completed wait: $count sub-agents settled.
control-calls-settled = { $count } 个已结束

# A completed wait: $count sub-agents still working.
control-calls-still-working = { $count } 个仍在工作

# A wait that finished. $count is how many sub-agents it waited for.
control-calls-wait-done = 已等待 { $count } 个子智能体

# A wait that failed. $count is how many sub-agents.
control-calls-wait-failed = 无法等待 { $count } 个子智能体

# A wait the user refused. $count is how many sub-agents.
control-calls-wait-refused = 未等待 { $count } 个子智能体

# A wait the user stopped. $count is how many sub-agents.
control-calls-wait-stopped = 已停止等待 { $count } 个子智能体

# A wait in progress. $count is how many sub-agents.
control-calls-wait-running = 正在等待 { $count } 个子智能体

# A failed job with its process exit code. $code is the number.
control-calls-exit-code = 退出代码 { $code }

# A count of models in a call's detail line. $count is the number.
control-calls-count-models = { $count } 个模型

# A count of scripts in a call's detail line. $count is the number.
control-calls-count-scripts = { $count } 个脚本

# A count of terminals in a call's detail line. $count is the number.
control-calls-count-terminals = { $count } 个终端

# A count of Projects in a call's detail line. $count is the number.
control-calls-count-projects = { $count } 个项目

# A count of Workspaces in a call's detail line. $count is the number.
control-calls-count-workspaces = { $count } 个工作区

# A count of Child worktrees in a call's detail line. $count is the number.
control-calls-count-worktrees = { $count } 个子工作树

# A count of tabs in a call's detail line. $count is the number.
control-calls-count-tabs = { $count } 个标签页

# A count of files in a call's detail line. $count is the number.
control-calls-count-files = { $count } 个文件

# A count of comments in a call's detail line. $count is the number.
control-calls-count-comments = { $count } 条评论

# A count of questions in a call's detail line. $count is the number.
control-calls-count-questions = { $count } 个问题

# A count of issues in a call's detail line. $count is the number.
control-calls-count-issues = { $count } 个事项

# A count of teams in a call's detail line. $count is the number.
control-calls-count-teams = { $count } 个团队

# A count of entries in a call's detail line. $count is the number.
control-calls-count-entries = { $count } 条记录

# A count of jobs in a call's detail line. $count is the number.
control-calls-count-jobs = { $count } 个作业

# The Setup script, as a terminal's kind.
control-calls-setup-script = 初始化脚本

# A Run script, as a terminal's kind.
control-calls-run-script = 运行脚本

# A shell, as a terminal's kind.
# Same as English.
control-calls-shell = Shell

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-general = 常规

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-models = 模型

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-providers = 服务提供方

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-git = Git

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-appearance = 外观

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-concierge = Concierge

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-experimental = 实验性

control-calls-kaneo-list-issues-pending = 正在列出 Kaneo 事项
control-calls-kaneo-list-issues-done = 已列出 Kaneo 事项
control-calls-kaneo-list-issues-attempt = 列出 Kaneo 事项
control-calls-kaneo-get-issue-pending = 正在读取 Kaneo 事项
control-calls-kaneo-get-issue-done = 已读取 Kaneo 事项
control-calls-kaneo-get-issue-attempt = 读取 Kaneo 事项
control-calls-kaneo-get-metadata-pending = 正在读取 Kaneo 设置
control-calls-kaneo-get-metadata-done = 已读取 Kaneo 设置
control-calls-kaneo-get-metadata-attempt = 读取 Kaneo 设置
control-calls-kaneo-create-comment-pending = 正在 Kaneo 事项中发表评论
control-calls-kaneo-create-comment-done = 已在 Kaneo 事项中发表评论
control-calls-kaneo-create-comment-attempt = 在 Kaneo 事项中发表评论
control-calls-kaneo-create-issue-pending = 正在创建 Kaneo 事项
control-calls-kaneo-create-issue-done = 已创建 Kaneo 事项
control-calls-kaneo-create-issue-attempt = 创建 Kaneo 事项
control-calls-kaneo-update-issue-pending = 正在更新 Kaneo 事项
control-calls-kaneo-update-issue-done = 已更新 Kaneo 事项
control-calls-kaneo-update-issue-attempt = 更新 Kaneo 事项

# The timeline line while ensemblr_save_memory runs.
control-calls-save-memory-pending = 正在保存记忆

# The line once ensemblr_save_memory is done.
control-calls-save-memory-done = 已保存记忆

# ensemblr_save_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-save-memory-attempt = 保存记忆

# The timeline line while ensemblr_delete_memory runs.
control-calls-delete-memory-pending = 正在删除记忆

# The line once ensemblr_delete_memory is done.
control-calls-delete-memory-done = 已删除记忆

# ensemblr_delete_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-delete-memory-attempt = 删除记忆

# The line once a save replaced an older memory.
control-calls-memory-updated = 已更新记忆

# A count of memories in a call’s detail line. $count is the number.
control-calls-count-memories = { $count } 条记忆
