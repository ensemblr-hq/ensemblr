## The Control layer's timeline lines: what each Ensemblr tool call says while it runs, when it is done and as the end of "Couldn't …".

# The timeline line while ensemblr_spawn_chat_tab runs.
control-calls-spawn-chat-tab-pending = チャットタブを開いています
# The line once ensemblr_spawn_chat_tab is done.
control-calls-spawn-chat-tab-done = チャットタブを開きました
# ensemblr_spawn_chat_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-spawn-chat-tab-attempt = チャットタブを開く

# The timeline line while ensemblr_start_conversation runs.
control-calls-start-conversation-pending = サブエージェントを起動中
# The line once ensemblr_start_conversation is done.
control-calls-start-conversation-done = サブエージェントを起動しました
# ensemblr_start_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-conversation-attempt = サブエージェントを起動する

# The timeline line while ensemblr_send_follow_up runs.
control-calls-send-follow-up-pending = フォローアップを送信中
# The line once ensemblr_send_follow_up is done.
control-calls-send-follow-up-done = フォローアップを送信しました
# ensemblr_send_follow_up as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-send-follow-up-attempt = フォローアップを送信する

# The timeline line while ensemblr_wait_for_agents runs.
control-calls-wait-for-agents-pending = サブエージェントの応答待ち
# The line once ensemblr_wait_for_agents is done.
control-calls-wait-for-agents-done = サブエージェントの応答を待ちました
# ensemblr_wait_for_agents as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-agents-attempt = サブエージェントの応答を待つ

# The timeline line while ensemblr_notify_orchestrator runs.
control-calls-notify-orchestrator-pending = オーケストレーターに通知中
# The line once ensemblr_notify_orchestrator is done.
control-calls-notify-orchestrator-done = オーケストレーターに通知しました
# ensemblr_notify_orchestrator as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-notify-orchestrator-attempt = オーケストレーターに通知する

# The timeline line while ensemblr_message_concierge runs.
control-calls-message-concierge-pending = Concierge にメッセージ送信中
# The line once ensemblr_message_concierge is done.
control-calls-message-concierge-done = Concierge にメッセージを送信しました
# ensemblr_message_concierge as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-message-concierge-attempt = Concierge にメッセージを送信する

# The timeline line while ensemblr_list_models runs.
control-calls-list-models-pending = モデルを一覧表示中
# The line once ensemblr_list_models is done.
control-calls-list-models-done = モデルを一覧表示しました
# ensemblr_list_models as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-models-attempt = モデルを一覧表示する

# The timeline line while ensemblr_close_tab runs.
control-calls-close-tab-pending = タブを閉じています
# The line once ensemblr_close_tab is done.
control-calls-close-tab-done = タブを閉じました
# ensemblr_close_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-close-tab-attempt = タブを閉じる

# The timeline line while ensemblr_start_terminal runs.
control-calls-start-terminal-pending = ターミナルを起動中
# The line once ensemblr_start_terminal is done.
control-calls-start-terminal-done = ターミナルを起動しました
# ensemblr_start_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-terminal-attempt = ターミナルを起動する

# The timeline line while ensemblr_list_run_scripts runs.
control-calls-list-run-scripts-pending = 実行スクリプトを一覧表示中
# The line once ensemblr_list_run_scripts is done.
control-calls-list-run-scripts-done = 実行スクリプトを一覧表示しました
# ensemblr_list_run_scripts as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-run-scripts-attempt = 実行スクリプトを一覧表示する

# The timeline line while ensemblr_stop_terminal runs.
control-calls-stop-terminal-pending = ターミナルを停止中
# The line once ensemblr_stop_terminal is done.
control-calls-stop-terminal-done = ターミナルを停止しました
# ensemblr_stop_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-stop-terminal-attempt = ターミナルを停止する

# The timeline line while ensemblr_write_terminal runs.
control-calls-write-terminal-pending = ターミナルに書き込み中
# The line once ensemblr_write_terminal is done.
control-calls-write-terminal-done = ターミナルに書き込みました
# ensemblr_write_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-write-terminal-attempt = ターミナルに書き込む

# The timeline line while ensemblr_read_terminal_output runs.
control-calls-read-terminal-output-pending = ターミナルの出力を読み取り中
# The line once ensemblr_read_terminal_output is done.
control-calls-read-terminal-output-done = ターミナルの出力を読み取りました
# ensemblr_read_terminal_output as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-terminal-output-attempt = ターミナルの出力を読み取る

# The timeline line while ensemblr_run_queued runs.
control-calls-run-queued-pending = ジョブを投入中
# The line once ensemblr_run_queued is done.
control-calls-run-queued-done = ジョブを投入しました
# ensemblr_run_queued as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-run-queued-attempt = ジョブを投入する

# The timeline line while ensemblr_wait_for_job runs.
control-calls-wait-for-job-pending = ジョブの終了待ち
# The line once ensemblr_wait_for_job is done.
control-calls-wait-for-job-done = ジョブの終了を待ちました
# ensemblr_wait_for_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-job-attempt = ジョブの終了を待つ

# The timeline line while ensemblr_cancel_job runs.
control-calls-cancel-job-pending = ジョブをキャンセル中
# The line once ensemblr_cancel_job is done.
control-calls-cancel-job-done = ジョブをキャンセルしました
# ensemblr_cancel_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-cancel-job-attempt = ジョブをキャンセルする

# The timeline line while ensemblr_open_tab runs.
control-calls-open-tab-pending = プレビューを開いています
# The line once ensemblr_open_tab is done.
control-calls-open-tab-done = プレビューを開きました
# ensemblr_open_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-open-tab-attempt = プレビューを開く

# The timeline line while ensemblr_focus_tab runs.
control-calls-focus-tab-pending = チャットタブにフォーカス中
# The line once ensemblr_focus_tab is done.
control-calls-focus-tab-done = チャットタブにフォーカスしました
# ensemblr_focus_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-tab-attempt = チャットタブにフォーカスする

# The timeline line while ensemblr_focus_dock_tab runs.
control-calls-focus-dock-tab-pending = ドックのタブにフォーカス中
# The line once ensemblr_focus_dock_tab is done.
control-calls-focus-dock-tab-done = ドックのタブにフォーカスしました
# ensemblr_focus_dock_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-dock-tab-attempt = ドックのタブにフォーカスする

# The timeline line while ensemblr_focus_panel runs.
control-calls-focus-panel-pending = パネルにフォーカス中
# The line once ensemblr_focus_panel is done.
control-calls-focus-panel-done = パネルにフォーカスしました
# ensemblr_focus_panel as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-panel-attempt = パネルにフォーカスする

# The timeline line while ensemblr_focus_workspace runs.
control-calls-focus-workspace-pending = ワークスペースにフォーカス中
# The line once ensemblr_focus_workspace is done.
control-calls-focus-workspace-done = ワークスペースにフォーカスしました
# ensemblr_focus_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-workspace-attempt = ワークスペースにフォーカスする

# The timeline line while ensemblr_create_workspace runs.
control-calls-create-workspace-pending = ワークスペースを作成中
# The line once ensemblr_create_workspace is done.
control-calls-create-workspace-done = ワークスペースを作成しました
# ensemblr_create_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-create-workspace-attempt = ワークスペースを作成する

# The timeline line while ensemblr_set_workspace_status runs.
control-calls-set-workspace-status-pending = ワークスペースをボード上で移動中
# The line once ensemblr_set_workspace_status is done.
control-calls-set-workspace-status-done = ワークスペースをボード上で移動しました
# ensemblr_set_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-workspace-status-attempt = ワークスペースをボード上で移動する

# The timeline line while ensemblr_merge_pull_request runs.
control-calls-merge-pull-request-pending = プルリクエストまたはマージリクエストをマージ中
# The line once ensemblr_merge_pull_request is done.
control-calls-merge-pull-request-done = プルリクエストまたはマージリクエストをマージしました
# ensemblr_merge_pull_request as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-pull-request-attempt = プルリクエストまたはマージリクエストをマージする

# The timeline line while ensemblr_get_workspace_status runs.
control-calls-get-workspace-status-pending = ワークスペースの状態を読み取り中
# The line once ensemblr_get_workspace_status is done.
control-calls-get-workspace-status-done = ワークスペースの状態を読み取りました
# ensemblr_get_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-status-attempt = ワークスペースの状態を読み取る
control-calls-get-linked-issue-pending = リンクされた課題を読み取り中
control-calls-get-linked-issue-done = リンクされた課題を読み取りました
control-calls-get-linked-issue-attempt = リンクされた課題を読み取る

# The timeline line while ensemblr_list_projects runs.
control-calls-list-projects-pending = プロジェクトを一覧表示中
# The line once ensemblr_list_projects is done.
control-calls-list-projects-done = プロジェクトを一覧表示しました
# ensemblr_list_projects as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-projects-attempt = プロジェクトを一覧表示する

# The timeline line while ensemblr_list_workspaces runs.
control-calls-list-workspaces-pending = ワークスペースを一覧表示中
# The line once ensemblr_list_workspaces is done.
control-calls-list-workspaces-done = ワークスペースを一覧表示しました
# ensemblr_list_workspaces as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-workspaces-attempt = ワークスペースを一覧表示する

# The timeline line while ensemblr_list_worktrees runs.
control-calls-list-worktrees-pending = 子ワークツリーを一覧表示中
# The line once ensemblr_list_worktrees is done.
control-calls-list-worktrees-done = 子ワークツリーを一覧表示しました
# ensemblr_list_worktrees as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-worktrees-attempt = 子ワークツリーを一覧表示する

# The timeline line while ensemblr_merge_worktree runs.
control-calls-merge-worktree-pending = ワークツリーをマージ中
# The line once ensemblr_merge_worktree is done.
control-calls-merge-worktree-done = ワークツリーをマージしました
# ensemblr_merge_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-worktree-attempt = ワークツリーをマージする

# The timeline line while ensemblr_discard_worktree runs.
control-calls-discard-worktree-pending = ワークツリーを破棄中
# The line once ensemblr_discard_worktree is done.
control-calls-discard-worktree-done = ワークツリーを破棄しました
# ensemblr_discard_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-discard-worktree-attempt = ワークツリーを破棄する

# The timeline line while ensemblr_list_tabs runs.
control-calls-list-tabs-pending = チャットタブを一覧表示中
# The line once ensemblr_list_tabs is done.
control-calls-list-tabs-done = チャットタブを一覧表示しました
# ensemblr_list_tabs as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-tabs-attempt = チャットタブを一覧表示する

# The timeline line while ensemblr_list_terminals runs.
control-calls-list-terminals-pending = ターミナルを一覧表示中
# The line once ensemblr_list_terminals is done.
control-calls-list-terminals-done = ターミナルを一覧表示しました
# ensemblr_list_terminals as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-terminals-attempt = ターミナルを一覧表示する

# The timeline line while ensemblr_set_name runs.
control-calls-set-name-pending = タブの名前を変更中
# The line once ensemblr_set_name is done.
control-calls-set-name-done = タブの名前を変更しました
# ensemblr_set_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-name-attempt = タブの名前を変更する

# The timeline line while ensemblr_set_branch_name runs.
control-calls-set-branch-name-pending = ブランチ名を変更中
# The line once ensemblr_set_branch_name is done.
control-calls-set-branch-name-done = ブランチ名を変更しました
# ensemblr_set_branch_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-branch-name-attempt = ブランチ名を変更する

# The timeline line while ensemblr_set_summary runs.
control-calls-set-summary-pending = セッションの要約を保存中
# The line once ensemblr_set_summary is done.
control-calls-set-summary-done = セッションの要約を保存しました
# ensemblr_set_summary as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-summary-attempt = セッションの要約を保存する

# The timeline line while ensemblr_get_conversation_status runs.
control-calls-get-conversation-status-pending = セッションの状態を確認中
# The line once ensemblr_get_conversation_status is done.
control-calls-get-conversation-status-done = セッションの状態を確認しました
# ensemblr_get_conversation_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-conversation-status-attempt = セッションの状態を確認する

# The timeline line while ensemblr_get_last_message runs.
control-calls-get-last-message-pending = 報告を読み取り中
# The line once ensemblr_get_last_message is done.
control-calls-get-last-message-done = 報告を読み取りました
# ensemblr_get_last_message as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-last-message-attempt = 報告を読み取る

# The timeline line while ensemblr_read_conversation runs.
control-calls-read-conversation-pending = セッションの履歴を読み取り中
# The line once ensemblr_read_conversation is done.
control-calls-read-conversation-done = セッションの履歴を読み取りました
# ensemblr_read_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-conversation-attempt = セッションの履歴を読み取る

# The timeline line while ensemblr_get_workspace_diff runs.
control-calls-get-workspace-diff-pending = ワークスペースの差分を読み取り中
# The line once ensemblr_get_workspace_diff is done.
control-calls-get-workspace-diff-done = ワークスペースの差分を読み取りました
# ensemblr_get_workspace_diff as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-diff-attempt = ワークスペースの差分を読み取る

# The timeline line while ensemblr_get_diff_comments runs.
control-calls-get-diff-comments-pending = レビューコメントを読み取り中
# The line once ensemblr_get_diff_comments is done.
control-calls-get-diff-comments-done = レビューコメントを読み取りました
# ensemblr_get_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-diff-comments-attempt = レビューコメントを読み取る

# The timeline line while ensemblr_add_diff_comments runs.
control-calls-add-diff-comments-pending = レビューコメントを追加中
# The line once ensemblr_add_diff_comments is done.
control-calls-add-diff-comments-done = レビューコメントを追加しました
# ensemblr_add_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-add-diff-comments-attempt = レビューコメントを追加する

# The timeline line while ensemblr_resolve_diff_comments runs.
control-calls-resolve-diff-comments-pending = レビューコメントを解決中
# The line once ensemblr_resolve_diff_comments is done.
control-calls-resolve-diff-comments-done = レビューコメントを解決しました
# ensemblr_resolve_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-resolve-diff-comments-attempt = レビューコメントを解決する

# The timeline line while ensemblr_start_review runs.
control-calls-start-review-pending = レビューを開始中
# The line once ensemblr_start_review is done.
control-calls-start-review-done = レビューを開始しました
# ensemblr_start_review as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-review-attempt = レビューを開始する

# The timeline line while ensemblr_linear_list_issues runs.
control-calls-linear-list-issues-pending = Linear の課題を一覧表示中
# The line once ensemblr_linear_list_issues is done.
control-calls-linear-list-issues-done = Linear の課題を一覧表示しました
# ensemblr_linear_list_issues as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-list-issues-attempt = Linear の課題を一覧表示する

# The timeline line while ensemblr_linear_get_issue runs.
control-calls-linear-get-issue-pending = Linear の課題を読み取り中
# The line once ensemblr_linear_get_issue is done.
control-calls-linear-get-issue-done = Linear の課題を読み取りました
# ensemblr_linear_get_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-issue-attempt = Linear の課題を読み取る

# The timeline line while ensemblr_linear_get_metadata runs.
control-calls-linear-get-metadata-pending = Linear の設定を読み取り中
# The line once ensemblr_linear_get_metadata is done.
control-calls-linear-get-metadata-done = Linear の設定を読み取りました
# ensemblr_linear_get_metadata as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-metadata-attempt = Linear の設定を読み取る

# The timeline line while ensemblr_linear_create_comment runs.
control-calls-linear-create-comment-pending = Linear の課題にコメント中
# The line once ensemblr_linear_create_comment is done.
control-calls-linear-create-comment-done = Linear の課題にコメントしました
# ensemblr_linear_create_comment as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-comment-attempt = Linear の課題にコメントする

# The timeline line while ensemblr_linear_create_issue runs.
control-calls-linear-create-issue-pending = Linear の課題を作成中
# The line once ensemblr_linear_create_issue is done.
control-calls-linear-create-issue-done = Linear の課題を作成しました
# ensemblr_linear_create_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-issue-attempt = Linear の課題を作成する

# The timeline line while ensemblr_linear_update_issue runs.
control-calls-linear-update-issue-pending = Linear の課題を更新中
# The line once ensemblr_linear_update_issue is done.
control-calls-linear-update-issue-done = Linear の課題を更新しました
# ensemblr_linear_update_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-update-issue-attempt = Linear の課題を更新する

# The timeline line while ensemblr_recall_memory runs.
control-calls-recall-memory-pending = メモリを検索中
# The line once ensemblr_recall_memory is done.
control-calls-recall-memory-done = メモリを検索しました
# ensemblr_recall_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-recall-memory-attempt = メモリを検索する

# The timeline line while ensemblr_get_app_settings runs.
control-calls-get-app-settings-pending = アプリ設定を読み取り中
# The line once ensemblr_get_app_settings is done.
control-calls-get-app-settings-done = アプリ設定を読み取りました
# ensemblr_get_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-app-settings-attempt = アプリ設定を読み取る

# The timeline line while ensemblr_update_app_settings runs.
control-calls-update-app-settings-pending = アプリ設定を更新中
# The line once ensemblr_update_app_settings is done.
control-calls-update-app-settings-done = アプリ設定を更新しました
# ensemblr_update_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-update-app-settings-attempt = アプリ設定を更新する

# The timeline line while ensemblr_ask_user_question runs.
control-calls-ask-user-question-pending = あなたに質問中
# The line once ensemblr_ask_user_question is done.
control-calls-ask-user-question-done = あなたに質問しました
# ensemblr_ask_user_question as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-ask-user-question-attempt = あなたに質問する

# The timeline line while ensemblr_exit_plan_mode runs.
control-calls-exit-plan-mode-pending = プランを提出中
# The line once ensemblr_exit_plan_mode is done.
control-calls-exit-plan-mode-done = プランを提出しました
# ensemblr_exit_plan_mode as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-exit-plan-mode-attempt = プランを提出する

# The line of a failed call. $attempt is the action as the end of the sentence ("open Chat tab").
control-calls-failed = { $attempt }ことができませんでした

# The line of a call the user stopped. $attempt is the action as the end of the sentence.
control-calls-stopped = { $attempt }ことを途中でやめました

# The line of a call the user refused. $attempt is the action as the end of the sentence.
control-calls-refused = { $attempt }ことは拒否されました

# The timeline line while a peer Orchestrator starts.
control-calls-peer-pending = ピアのオーケストレーターを起動中
# The line once a peer Orchestrator started.
control-calls-peer-done = ピアのオーケストレーターを起動しました
# Starting a peer Orchestrator as the end of "Couldn't …"; lowercase, no full stop.
control-calls-peer-attempt = ピアのオーケストレーターを起動する

# A Child worktree cut as the end of "Couldn't …"; lowercase.
control-calls-cut-attempt = ワークツリーを作成する

# A Child worktree merge as the end of "Couldn't …"; lowercase.
control-calls-merge-attempt = ワークツリーをマージする

# A Child worktree discard as the end of "Couldn't …"; lowercase.
control-calls-discard-attempt = ワークツリーを破棄する

# The launch of a Session in a Child worktree which failed before it could be cut. $name is the worktree's name.
control-calls-cut-failed = ワークツリー「{ $name }」を作成できませんでした

# A discard that could not finish. $name is the worktree's name.
control-calls-discard-failed = ワークツリー「{ $name }」を破棄できませんでした

# The title was kept because the call could not change it.
control-calls-title-kept = タブのタイトルを維持しました

# The branch name was kept because the call could not change it.
control-calls-branch-kept = ブランチ名を維持しました

# A focus call whose target could not be shown.
control-calls-focus-unavailable = 対象を表示できませんでした

# A follow-up that waits for the chat to be ready.
control-calls-follow-up-deferred = フォローアップは保留中

# A terminal start that restarted the terminal.
control-calls-terminal-restarted = ターミナルを再起動しました

# A terminal stop in progress.
control-calls-terminal-closing = ターミナルを閉じています

# A terminal stop that finished.
control-calls-terminal-closed = ターミナルを閉じました

# A review start that reused a review Session.
control-calls-review-reused = レビューのセッションを再利用しました

# A question call whose questions got no answer.
control-calls-questions-unanswered = 質問に回答がありませんでした

# A job cancel for a job that already ended.
control-calls-job-already-finished = すでに完了しています

# A job cancel whose outcome isn't known.
control-calls-cancellation-status-unknown = キャンセルの状態は不明です

# A job cancel that was requested.
control-calls-cancellation-requested = ジョブのキャンセルを要求しました

# A pull request merge that was queued.
control-calls-merge-queued = プルリクエストまたはマージリクエストのマージをキューに追加しました

# A job that failed.
control-calls-job-failed = ジョブが失敗しました

# A job that finished.
control-calls-job-finished = ジョブが完了しました

# A job that was queued.
control-calls-job-queued = ジョブをキューに追加しました

# A job that started.
control-calls-job-running = ジョブを開始しました

# A completed wait with some sub-agents settled and others still working. $settled and $pending are counts.
control-calls-settled-and-working = { $settled }件完了 · { $pending }件作業中

# A completed wait: $count sub-agents settled.
control-calls-settled = { $count }件完了

# A completed wait: $count sub-agents still working.
control-calls-still-working = { $count }件作業中

# A wait that finished. $count is how many sub-agents it waited for.
control-calls-wait-done = { $count ->
   *[other] { $count }個のサブエージェントの応答を待ちました
}

# A wait that failed. $count is how many sub-agents.
control-calls-wait-failed = { $count ->
   *[other] { $count }個のサブエージェントの応答を待てませんでした
}

# A wait the user refused. $count is how many sub-agents.
control-calls-wait-refused = { $count ->
   *[other] { $count }個のサブエージェントの待機は拒否されました
}

# A wait the user stopped. $count is how many sub-agents.
control-calls-wait-stopped = { $count ->
   *[other] { $count }個のサブエージェントの待機を途中でやめました
}

# A wait in progress. $count is how many sub-agents.
control-calls-wait-running = { $count ->
   *[other] { $count }個のサブエージェントの応答待ち
}

# A failed job with its process exit code. $code is the number.
control-calls-exit-code = 終了コード { $code }

# A count of models in a call's detail line. $count is the number.
control-calls-count-models = { $count ->
   *[other] モデル { $count }件
}

# A count of scripts in a call's detail line. $count is the number.
control-calls-count-scripts = { $count ->
   *[other] スクリプト { $count }件
}

# A count of terminals in a call's detail line. $count is the number.
control-calls-count-terminals = { $count ->
   *[other] ターミナル { $count }件
}

# A count of Projects in a call's detail line. $count is the number.
control-calls-count-projects = { $count ->
   *[other] プロジェクト { $count }件
}

# A count of Workspaces in a call's detail line. $count is the number.
control-calls-count-workspaces = { $count ->
   *[other] ワークスペース { $count }件
}

# A count of Child worktrees in a call's detail line. $count is the number.
control-calls-count-worktrees = { $count ->
   *[other] 子ワークツリー { $count }件
}

# A count of tabs in a call's detail line. $count is the number.
control-calls-count-tabs = { $count ->
   *[other] タブ { $count }件
}

# A count of files in a call's detail line. $count is the number.
control-calls-count-files = { $count ->
   *[other] ファイル { $count }件
}

# A count of comments in a call's detail line. $count is the number.
control-calls-count-comments = { $count ->
   *[other] コメント { $count }件
}

# A count of questions in a call's detail line. $count is the number.
control-calls-count-questions = { $count ->
   *[other] 質問 { $count }件
}

# A count of issues in a call's detail line. $count is the number.
control-calls-count-issues = { $count ->
   *[other] 課題 { $count }件
}

# A count of teams in a call's detail line. $count is the number.
control-calls-count-teams = { $count ->
   *[other] チーム { $count }件
}

# A count of entries in a call's detail line. $count is the number.
control-calls-count-entries = { $count ->
   *[other] エントリ { $count }件
}

# A count of jobs in a call's detail line. $count is the number.
control-calls-count-jobs = { $count ->
   *[other] ジョブ { $count }件
}

# The Setup script, as a terminal's kind.
control-calls-setup-script = セットアップスクリプト

# A Run script, as a terminal's kind.
control-calls-run-script = 実行スクリプト

# A shell, as a terminal's kind.
control-calls-shell = シェル

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-general = 一般

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-models = モデル

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-providers = プロバイダー

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-git = Git

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-appearance = 外観

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-concierge = Concierge

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-experimental = 試験的機能

control-calls-kaneo-list-issues-pending = Kaneo の課題を一覧表示中
control-calls-kaneo-list-issues-done = Kaneo の課題を一覧表示しました
control-calls-kaneo-list-issues-attempt = Kaneo の課題を一覧表示する
control-calls-kaneo-get-issue-pending = Kaneo の課題を読み取り中
control-calls-kaneo-get-issue-done = Kaneo の課題を読み取りました
control-calls-kaneo-get-issue-attempt = Kaneo の課題を読み取る
control-calls-kaneo-get-metadata-pending = Kaneo の設定を読み取り中
control-calls-kaneo-get-metadata-done = Kaneo の設定を読み取りました
control-calls-kaneo-get-metadata-attempt = Kaneo の設定を読み取る
control-calls-kaneo-create-comment-pending = Kaneo の課題にコメント中
control-calls-kaneo-create-comment-done = Kaneo の課題にコメントしました
control-calls-kaneo-create-comment-attempt = Kaneo の課題にコメントする
control-calls-kaneo-create-issue-pending = Kaneo の課題を作成中
control-calls-kaneo-create-issue-done = Kaneo の課題を作成しました
control-calls-kaneo-create-issue-attempt = Kaneo の課題を作成する
control-calls-kaneo-update-issue-pending = Kaneo の課題を更新中
control-calls-kaneo-update-issue-done = Kaneo の課題を更新しました
control-calls-kaneo-update-issue-attempt = Kaneo の課題を更新する

# The timeline line while ensemblr_save_memory runs.
control-calls-save-memory-pending = メモリを保存中

# The line once ensemblr_save_memory is done.
control-calls-save-memory-done = メモリを保存しました

# ensemblr_save_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-save-memory-attempt = メモリを保存する

# The timeline line while ensemblr_delete_memory runs.
control-calls-delete-memory-pending = メモリを削除中

# The line once ensemblr_delete_memory is done.
control-calls-delete-memory-done = メモリを削除しました

# ensemblr_delete_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-delete-memory-attempt = メモリを削除する

# The line once a save replaced an older memory.
control-calls-memory-updated = メモリを更新しました

# A count of memories in a call’s detail line. $count is the number.
control-calls-count-memories = { $count } 件のメモリ
