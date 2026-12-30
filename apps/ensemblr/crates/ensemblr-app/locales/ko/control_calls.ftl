## The Control layer's timeline lines: what each Ensemblr tool call says while it runs, when it is done and as the end of "Couldn't …".

# The timeline line while ensemblr_spawn_chat_tab runs.
control-calls-spawn-chat-tab-pending = 채팅 탭 여는 중
# The line once ensemblr_spawn_chat_tab is done.
control-calls-spawn-chat-tab-done = 채팅 탭 열림
# ensemblr_spawn_chat_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-spawn-chat-tab-attempt = 채팅 탭 열기

# The timeline line while ensemblr_start_conversation runs.
control-calls-start-conversation-pending = 하위 에이전트 시작 중
# The line once ensemblr_start_conversation is done.
control-calls-start-conversation-done = 하위 에이전트 시작 완료
# ensemblr_start_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-conversation-attempt = 하위 에이전트 시작

# The timeline line while ensemblr_send_follow_up runs.
control-calls-send-follow-up-pending = 후속 메시지 전송 중
# The line once ensemblr_send_follow_up is done.
control-calls-send-follow-up-done = 후속 메시지 전송 완료
# ensemblr_send_follow_up as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-send-follow-up-attempt = 후속 메시지 전송

# The timeline line while ensemblr_wait_for_agents runs.
control-calls-wait-for-agents-pending = 하위 에이전트 대기 중
# The line once ensemblr_wait_for_agents is done.
control-calls-wait-for-agents-done = 하위 에이전트 대기 완료
# ensemblr_wait_for_agents as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-agents-attempt = 하위 에이전트 대기

# The timeline line while ensemblr_notify_orchestrator runs.
control-calls-notify-orchestrator-pending = 오케스트레이터에 알림 중
# The line once ensemblr_notify_orchestrator is done.
control-calls-notify-orchestrator-done = 오케스트레이터에 알림 완료
# ensemblr_notify_orchestrator as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-notify-orchestrator-attempt = 오케스트레이터에 알림

# The timeline line while ensemblr_message_concierge runs.
control-calls-message-concierge-pending = Concierge에 메시지 전송 중
# The line once ensemblr_message_concierge is done.
control-calls-message-concierge-done = Concierge에 메시지 전송 완료
# ensemblr_message_concierge as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-message-concierge-attempt = Concierge에 메시지 전송

# The timeline line while ensemblr_list_models runs.
control-calls-list-models-pending = 모델 목록 조회 중
# The line once ensemblr_list_models is done.
control-calls-list-models-done = 모델 목록 조회 완료
# ensemblr_list_models as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-models-attempt = 모델 목록 조회

# The timeline line while ensemblr_close_tab runs.
control-calls-close-tab-pending = 탭 닫는 중
# The line once ensemblr_close_tab is done.
control-calls-close-tab-done = 탭 닫힘
# ensemblr_close_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-close-tab-attempt = 탭 닫기

# The timeline line while ensemblr_start_terminal runs.
control-calls-start-terminal-pending = 터미널 시작 중
# The line once ensemblr_start_terminal is done.
control-calls-start-terminal-done = 터미널 시작 완료
# ensemblr_start_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-terminal-attempt = 터미널 시작

# The timeline line while ensemblr_list_run_scripts runs.
control-calls-list-run-scripts-pending = 실행 스크립트 목록 조회 중
# The line once ensemblr_list_run_scripts is done.
control-calls-list-run-scripts-done = 실행 스크립트 목록 조회 완료
# ensemblr_list_run_scripts as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-run-scripts-attempt = 실행 스크립트 목록 조회

# The timeline line while ensemblr_stop_terminal runs.
control-calls-stop-terminal-pending = 터미널 중지 중
# The line once ensemblr_stop_terminal is done.
control-calls-stop-terminal-done = 터미널 중지 완료
# ensemblr_stop_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-stop-terminal-attempt = 터미널 중지

# The timeline line while ensemblr_write_terminal runs.
control-calls-write-terminal-pending = 터미널에 입력 중
# The line once ensemblr_write_terminal is done.
control-calls-write-terminal-done = 터미널에 입력 완료
# ensemblr_write_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-write-terminal-attempt = 터미널에 입력

# The timeline line while ensemblr_read_terminal_output runs.
control-calls-read-terminal-output-pending = 터미널 출력 읽는 중
# The line once ensemblr_read_terminal_output is done.
control-calls-read-terminal-output-done = 터미널 출력 읽음
# ensemblr_read_terminal_output as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-terminal-output-attempt = 터미널 출력 읽기

# The timeline line while ensemblr_run_queued runs.
control-calls-run-queued-pending = 작업 제출 중
# The line once ensemblr_run_queued is done.
control-calls-run-queued-done = 작업 제출 완료
# ensemblr_run_queued as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-run-queued-attempt = 작업 제출

# The timeline line while ensemblr_wait_for_job runs.
control-calls-wait-for-job-pending = 작업 대기 중
# The line once ensemblr_wait_for_job is done.
control-calls-wait-for-job-done = 작업 대기 완료
# ensemblr_wait_for_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-job-attempt = 작업 대기

# The timeline line while ensemblr_cancel_job runs.
control-calls-cancel-job-pending = 작업 취소 중
# The line once ensemblr_cancel_job is done.
control-calls-cancel-job-done = 작업 취소 완료
# ensemblr_cancel_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-cancel-job-attempt = 작업 취소

# The timeline line while ensemblr_open_tab runs.
control-calls-open-tab-pending = 미리보기 여는 중
# The line once ensemblr_open_tab is done.
control-calls-open-tab-done = 미리보기 열림
# ensemblr_open_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-open-tab-attempt = 미리보기 열기

# The timeline line while ensemblr_focus_tab runs.
control-calls-focus-tab-pending = 채팅 탭으로 이동 중
# The line once ensemblr_focus_tab is done.
control-calls-focus-tab-done = 채팅 탭으로 이동 완료
# ensemblr_focus_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-tab-attempt = 채팅 탭으로 이동

# The timeline line while ensemblr_focus_dock_tab runs.
control-calls-focus-dock-tab-pending = 독 탭으로 이동 중
# The line once ensemblr_focus_dock_tab is done.
control-calls-focus-dock-tab-done = 독 탭으로 이동 완료
# ensemblr_focus_dock_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-dock-tab-attempt = 독 탭으로 이동

# The timeline line while ensemblr_focus_panel runs.
control-calls-focus-panel-pending = 패널로 이동 중
# The line once ensemblr_focus_panel is done.
control-calls-focus-panel-done = 패널로 이동 완료
# ensemblr_focus_panel as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-panel-attempt = 패널로 이동

# The timeline line while ensemblr_focus_workspace runs.
control-calls-focus-workspace-pending = 워크스페이스로 이동 중
# The line once ensemblr_focus_workspace is done.
control-calls-focus-workspace-done = 워크스페이스로 이동 완료
# ensemblr_focus_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-workspace-attempt = 워크스페이스로 이동

# The timeline line while ensemblr_create_workspace runs.
control-calls-create-workspace-pending = 워크스페이스 생성 중
# The line once ensemblr_create_workspace is done.
control-calls-create-workspace-done = 워크스페이스 생성 완료
# ensemblr_create_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-create-workspace-attempt = 워크스페이스 생성

# The timeline line while ensemblr_set_workspace_status runs.
control-calls-set-workspace-status-pending = 보드에서 워크스페이스 이동 중
# The line once ensemblr_set_workspace_status is done.
control-calls-set-workspace-status-done = 보드에서 워크스페이스 이동 완료
# ensemblr_set_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-workspace-status-attempt = 보드에서 워크스페이스 이동

# The timeline line while ensemblr_merge_pull_request runs.
control-calls-merge-pull-request-pending = 풀 리퀘스트 또는 병합 요청 병합 중
# The line once ensemblr_merge_pull_request is done.
control-calls-merge-pull-request-done = 풀 리퀘스트 또는 병합 요청 병합 완료
# ensemblr_merge_pull_request as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-pull-request-attempt = 풀 리퀘스트 또는 병합 요청 병합

# The timeline line while ensemblr_get_workspace_status runs.
control-calls-get-workspace-status-pending = 워크스페이스 상태 조회 중
# The line once ensemblr_get_workspace_status is done.
control-calls-get-workspace-status-done = 워크스페이스 상태 조회 완료
# ensemblr_get_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-status-attempt = 워크스페이스 상태 조회
control-calls-get-linked-issue-pending = 연결된 이슈 읽는 중
control-calls-get-linked-issue-done = 연결된 이슈 읽음
control-calls-get-linked-issue-attempt = 연결된 이슈 읽기

# The timeline line while ensemblr_list_projects runs.
control-calls-list-projects-pending = 프로젝트 목록 조회 중
# The line once ensemblr_list_projects is done.
control-calls-list-projects-done = 프로젝트 목록 조회 완료
# ensemblr_list_projects as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-projects-attempt = 프로젝트 목록 조회

# The timeline line while ensemblr_list_workspaces runs.
control-calls-list-workspaces-pending = 워크스페이스 목록 조회 중
# The line once ensemblr_list_workspaces is done.
control-calls-list-workspaces-done = 워크스페이스 목록 조회 완료
# ensemblr_list_workspaces as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-workspaces-attempt = 워크스페이스 목록 조회

# The timeline line while ensemblr_list_worktrees runs.
control-calls-list-worktrees-pending = 하위 워크트리 목록 조회 중
# The line once ensemblr_list_worktrees is done.
control-calls-list-worktrees-done = 하위 워크트리 목록 조회 완료
# ensemblr_list_worktrees as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-worktrees-attempt = 하위 워크트리 목록 조회

# The timeline line while ensemblr_merge_worktree runs.
control-calls-merge-worktree-pending = 워크트리 병합 중
# The line once ensemblr_merge_worktree is done.
control-calls-merge-worktree-done = 워크트리 병합 완료
# ensemblr_merge_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-worktree-attempt = 워크트리 병합

# The timeline line while ensemblr_discard_worktree runs.
control-calls-discard-worktree-pending = 워크트리 폐기 중
# The line once ensemblr_discard_worktree is done.
control-calls-discard-worktree-done = 워크트리 폐기 완료
# ensemblr_discard_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-discard-worktree-attempt = 워크트리 폐기

# The timeline line while ensemblr_list_tabs runs.
control-calls-list-tabs-pending = 채팅 탭 목록 조회 중
# The line once ensemblr_list_tabs is done.
control-calls-list-tabs-done = 채팅 탭 목록 조회 완료
# ensemblr_list_tabs as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-tabs-attempt = 채팅 탭 목록 조회

# The timeline line while ensemblr_list_terminals runs.
control-calls-list-terminals-pending = 터미널 목록 조회 중
# The line once ensemblr_list_terminals is done.
control-calls-list-terminals-done = 터미널 목록 조회 완료
# ensemblr_list_terminals as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-terminals-attempt = 터미널 목록 조회

# The timeline line while ensemblr_set_name runs.
control-calls-set-name-pending = 탭 이름 변경 중
# The line once ensemblr_set_name is done.
control-calls-set-name-done = 탭 이름 변경 완료
# ensemblr_set_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-name-attempt = 탭 이름 변경

# The timeline line while ensemblr_set_branch_name runs.
control-calls-set-branch-name-pending = 브랜치 이름 변경 중
# The line once ensemblr_set_branch_name is done.
control-calls-set-branch-name-done = 브랜치 이름 변경 완료
# ensemblr_set_branch_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-branch-name-attempt = 브랜치 이름 변경

# The timeline line while ensemblr_set_summary runs.
control-calls-set-summary-pending = 세션 요약 저장 중
# The line once ensemblr_set_summary is done.
control-calls-set-summary-done = 세션 요약 저장 완료
# ensemblr_set_summary as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-summary-attempt = 세션 요약 저장

# The timeline line while ensemblr_get_conversation_status runs.
control-calls-get-conversation-status-pending = 세션 상태 확인 중
# The line once ensemblr_get_conversation_status is done.
control-calls-get-conversation-status-done = 세션 상태 확인 완료
# ensemblr_get_conversation_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-conversation-status-attempt = 세션 상태 확인

# The timeline line while ensemblr_get_last_message runs.
control-calls-get-last-message-pending = 보고서 읽는 중
# The line once ensemblr_get_last_message is done.
control-calls-get-last-message-done = 보고서 읽음
# ensemblr_get_last_message as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-last-message-attempt = 보고서 읽기

# The timeline line while ensemblr_read_conversation runs.
control-calls-read-conversation-pending = 세션 기록 읽는 중
# The line once ensemblr_read_conversation is done.
control-calls-read-conversation-done = 세션 기록 읽음
# ensemblr_read_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-conversation-attempt = 세션 기록 읽기

# The timeline line while ensemblr_get_workspace_diff runs.
control-calls-get-workspace-diff-pending = 워크스페이스 변경 내용 읽는 중
# The line once ensemblr_get_workspace_diff is done.
control-calls-get-workspace-diff-done = 워크스페이스 변경 내용 읽음
# ensemblr_get_workspace_diff as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-diff-attempt = 워크스페이스 변경 내용 읽기

# The timeline line while ensemblr_get_diff_comments runs.
control-calls-get-diff-comments-pending = 검토 댓글 읽는 중
# The line once ensemblr_get_diff_comments is done.
control-calls-get-diff-comments-done = 검토 댓글 읽음
# ensemblr_get_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-diff-comments-attempt = 검토 댓글 읽기

# The timeline line while ensemblr_add_diff_comments runs.
control-calls-add-diff-comments-pending = 검토 댓글 추가 중
# The line once ensemblr_add_diff_comments is done.
control-calls-add-diff-comments-done = 검토 댓글 추가 완료
# ensemblr_add_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-add-diff-comments-attempt = 검토 댓글 추가

# The timeline line while ensemblr_resolve_diff_comments runs.
control-calls-resolve-diff-comments-pending = 검토 댓글 해결 중
# The line once ensemblr_resolve_diff_comments is done.
control-calls-resolve-diff-comments-done = 검토 댓글 해결 완료
# ensemblr_resolve_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-resolve-diff-comments-attempt = 검토 댓글 해결

# The timeline line while ensemblr_start_review runs.
control-calls-start-review-pending = 검토 시작 중
# The line once ensemblr_start_review is done.
control-calls-start-review-done = 검토 시작 완료
# ensemblr_start_review as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-review-attempt = 검토 시작

# The timeline line while ensemblr_linear_list_issues runs.
control-calls-linear-list-issues-pending = Linear 이슈 목록 조회 중
# The line once ensemblr_linear_list_issues is done.
control-calls-linear-list-issues-done = Linear 이슈 목록 조회 완료
# ensemblr_linear_list_issues as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-list-issues-attempt = Linear 이슈 목록 조회

# The timeline line while ensemblr_linear_get_issue runs.
control-calls-linear-get-issue-pending = Linear 이슈 읽는 중
# The line once ensemblr_linear_get_issue is done.
control-calls-linear-get-issue-done = Linear 이슈 읽음
# ensemblr_linear_get_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-issue-attempt = Linear 이슈 읽기

# The timeline line while ensemblr_linear_get_metadata runs.
control-calls-linear-get-metadata-pending = Linear 설정 읽는 중
# The line once ensemblr_linear_get_metadata is done.
control-calls-linear-get-metadata-done = Linear 설정 읽음
# ensemblr_linear_get_metadata as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-metadata-attempt = Linear 설정 읽기

# The timeline line while ensemblr_linear_create_comment runs.
control-calls-linear-create-comment-pending = Linear 이슈에 댓글 작성 중
# The line once ensemblr_linear_create_comment is done.
control-calls-linear-create-comment-done = Linear 이슈에 댓글 작성 완료
# ensemblr_linear_create_comment as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-comment-attempt = Linear 이슈에 댓글 작성

# The timeline line while ensemblr_linear_create_issue runs.
control-calls-linear-create-issue-pending = Linear 이슈 생성 중
# The line once ensemblr_linear_create_issue is done.
control-calls-linear-create-issue-done = Linear 이슈 생성 완료
# ensemblr_linear_create_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-issue-attempt = Linear 이슈 생성

# The timeline line while ensemblr_linear_update_issue runs.
control-calls-linear-update-issue-pending = Linear 이슈 업데이트 중
# The line once ensemblr_linear_update_issue is done.
control-calls-linear-update-issue-done = Linear 이슈 업데이트 완료
# ensemblr_linear_update_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-update-issue-attempt = Linear 이슈 업데이트

# The timeline line while ensemblr_recall_memory runs.
control-calls-recall-memory-pending = 메모리 검색 중
# The line once ensemblr_recall_memory is done.
control-calls-recall-memory-done = 메모리 검색 완료
# ensemblr_recall_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-recall-memory-attempt = 메모리 검색

# The timeline line while ensemblr_get_app_settings runs.
control-calls-get-app-settings-pending = 앱 설정 읽는 중
# The line once ensemblr_get_app_settings is done.
control-calls-get-app-settings-done = 앱 설정 읽음
# ensemblr_get_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-app-settings-attempt = 앱 설정 읽기

# The timeline line while ensemblr_update_app_settings runs.
control-calls-update-app-settings-pending = 앱 설정 업데이트 중
# The line once ensemblr_update_app_settings is done.
control-calls-update-app-settings-done = 앱 설정 업데이트 완료
# ensemblr_update_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-update-app-settings-attempt = 앱 설정 업데이트

# The timeline line while ensemblr_ask_user_question runs.
control-calls-ask-user-question-pending = 사용자에게 질문 중
# The line once ensemblr_ask_user_question is done.
control-calls-ask-user-question-done = 사용자에게 질문 완료
# ensemblr_ask_user_question as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-ask-user-question-attempt = 사용자에게 질문

# The timeline line while ensemblr_exit_plan_mode runs.
control-calls-exit-plan-mode-pending = 계획 제출 중
# The line once ensemblr_exit_plan_mode is done.
control-calls-exit-plan-mode-done = 계획 제출 완료
# ensemblr_exit_plan_mode as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-exit-plan-mode-attempt = 계획 제출

# The line of a failed call. $attempt is the action as the end of the sentence ("open Chat tab").
control-calls-failed = 실패 · { $attempt }

# The line of a call the user stopped. $attempt is the action as the end of the sentence.
control-calls-stopped = 중지됨 · { $attempt }

# The line of a call the user refused. $attempt is the action as the end of the sentence.
control-calls-refused = 실행 안 함 · { $attempt }

# The timeline line while a peer Orchestrator starts.
control-calls-peer-pending = 동료 오케스트레이터 시작 중
# The line once a peer Orchestrator started.
control-calls-peer-done = 동료 오케스트레이터 시작 완료
# Starting a peer Orchestrator as the end of "Couldn't …"; lowercase, no full stop.
control-calls-peer-attempt = 동료 오케스트레이터 시작

# A Child worktree cut as the end of "Couldn't …"; lowercase.
control-calls-cut-attempt = 생성

# A Child worktree merge as the end of "Couldn't …"; lowercase.
control-calls-merge-attempt = 병합

# A Child worktree discard as the end of "Couldn't …"; lowercase.
control-calls-discard-attempt = 폐기

# The launch of a Session in a Child worktree which failed before it could be cut. $name is the worktree's name.
control-calls-cut-failed = { $name } 워크트리를 만들지 못했어요

# A discard that could not finish. $name is the worktree's name.
control-calls-discard-failed = { $name } 워크트리를 폐기하지 못했어요

# The title was kept because the call could not change it.
control-calls-title-kept = 탭 제목 유지

# The branch name was kept because the call could not change it.
control-calls-branch-kept = 브랜치 이름 유지

# A focus call whose target could not be shown.
control-calls-focus-unavailable = 대상을 표시하지 못했어요

# A follow-up that waits for the chat to be ready.
control-calls-follow-up-deferred = 후속 메시지 대기 중

# A terminal start that restarted the terminal.
control-calls-terminal-restarted = 터미널 다시 시작됨

# A terminal stop in progress.
control-calls-terminal-closing = 터미널 닫는 중

# A terminal stop that finished.
control-calls-terminal-closed = 터미널 닫힘

# A review start that reused a review Session.
control-calls-review-reused = 기존 검토 세션 재사용

# A question call whose questions got no answer.
control-calls-questions-unanswered = 응답하지 않은 질문

# A job cancel for a job that already ended.
control-calls-job-already-finished = 이미 완료

# A job cancel whose outcome isn't known.
control-calls-cancellation-status-unknown = 취소 상태 알 수 없음

# A job cancel that was requested.
control-calls-cancellation-requested = 작업 취소 요청됨

# A pull request merge that was queued.
control-calls-merge-queued = 풀 리퀘스트 또는 병합 요청 병합 대기 중

# A job that failed.
control-calls-job-failed = 작업 실패

# A job that finished.
control-calls-job-finished = 작업 완료

# A job that was queued.
control-calls-job-queued = 작업 대기 중

# A job that started.
control-calls-job-running = 작업 시작됨

# A completed wait with some sub-agents settled and others still working. $settled and $pending are counts.
control-calls-settled-and-working = 종료 { $settled }개 · 작업 중 { $pending }개

# A completed wait: $count sub-agents settled.
control-calls-settled = 종료 { $count }개

# A completed wait: $count sub-agents still working.
control-calls-still-working = 작업 중 { $count }개

# A wait that finished. $count is how many sub-agents it waited for.
control-calls-wait-done = 하위 에이전트 { $count }개 대기 완료

# A wait that failed. $count is how many sub-agents.
control-calls-wait-failed = 하위 에이전트 { $count }개를 기다리지 못했어요

# A wait the user refused. $count is how many sub-agents.
control-calls-wait-refused = 하위 에이전트 { $count }개를 기다리지 않았어요

# A wait the user stopped. $count is how many sub-agents.
control-calls-wait-stopped = 하위 에이전트 { $count }개 대기 중지

# A wait in progress. $count is how many sub-agents.
control-calls-wait-running = 하위 에이전트 { $count }개 대기 중

# A failed job with its process exit code. $code is the number.
control-calls-exit-code = 종료 코드 { $code }

# A count of models in a call's detail line. $count is the number.
control-calls-count-models = 모델 { $count }개

# A count of scripts in a call's detail line. $count is the number.
control-calls-count-scripts = 스크립트 { $count }개

# A count of terminals in a call's detail line. $count is the number.
control-calls-count-terminals = 터미널 { $count }개

# A count of Projects in a call's detail line. $count is the number.
control-calls-count-projects = 프로젝트 { $count }개

# A count of Workspaces in a call's detail line. $count is the number.
control-calls-count-workspaces = 워크스페이스 { $count }개

# A count of Child worktrees in a call's detail line. $count is the number.
control-calls-count-worktrees = 하위 워크트리 { $count }개

# A count of tabs in a call's detail line. $count is the number.
control-calls-count-tabs = 탭 { $count }개

# A count of files in a call's detail line. $count is the number.
control-calls-count-files = 파일 { $count }개

# A count of comments in a call's detail line. $count is the number.
control-calls-count-comments = 댓글 { $count }개

# A count of questions in a call's detail line. $count is the number.
control-calls-count-questions = 질문 { $count }개

# A count of issues in a call's detail line. $count is the number.
control-calls-count-issues = 이슈 { $count }개

# A count of teams in a call's detail line. $count is the number.
control-calls-count-teams = 팀 { $count }개

# A count of entries in a call's detail line. $count is the number.
control-calls-count-entries = 항목 { $count }개

# A count of jobs in a call's detail line. $count is the number.
control-calls-count-jobs = 작업 { $count }개

# The Setup script, as a terminal's kind.
control-calls-setup-script = 설정 스크립트

# A Run script, as a terminal's kind.
control-calls-run-script = 실행 스크립트

# A shell, as a terminal's kind.
control-calls-shell = 셸

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-general = 일반

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-models = 모델

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-providers = 제공업체

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-git = Git

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-appearance = 모양

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-concierge = Concierge

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-experimental = 실험 기능

control-calls-kaneo-list-issues-pending = Kaneo 이슈 목록 조회 중
control-calls-kaneo-list-issues-done = Kaneo 이슈 목록 조회 완료
control-calls-kaneo-list-issues-attempt = Kaneo 이슈 목록 조회
control-calls-kaneo-get-issue-pending = Kaneo 이슈 읽는 중
control-calls-kaneo-get-issue-done = Kaneo 이슈 읽음
control-calls-kaneo-get-issue-attempt = Kaneo 이슈 읽기
control-calls-kaneo-get-metadata-pending = Kaneo 설정 읽는 중
control-calls-kaneo-get-metadata-done = Kaneo 설정 읽음
control-calls-kaneo-get-metadata-attempt = Kaneo 설정 읽기
control-calls-kaneo-create-comment-pending = Kaneo 이슈에 댓글 작성 중
control-calls-kaneo-create-comment-done = Kaneo 이슈에 댓글 작성 완료
control-calls-kaneo-create-comment-attempt = Kaneo 이슈에 댓글 작성
control-calls-kaneo-create-issue-pending = Kaneo 이슈 생성 중
control-calls-kaneo-create-issue-done = Kaneo 이슈 생성 완료
control-calls-kaneo-create-issue-attempt = Kaneo 이슈 생성
control-calls-kaneo-update-issue-pending = Kaneo 이슈 업데이트 중
control-calls-kaneo-update-issue-done = Kaneo 이슈 업데이트 완료
control-calls-kaneo-update-issue-attempt = Kaneo 이슈 업데이트

# The timeline line while ensemblr_save_memory runs.
control-calls-save-memory-pending = 메모리 저장 중

# The line once ensemblr_save_memory is done.
control-calls-save-memory-done = 메모리 저장 완료

# ensemblr_save_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-save-memory-attempt = 메모리 저장

# The timeline line while ensemblr_delete_memory runs.
control-calls-delete-memory-pending = 메모리 삭제 중

# The line once ensemblr_delete_memory is done.
control-calls-delete-memory-done = 메모리 삭제 완료

# ensemblr_delete_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-delete-memory-attempt = 메모리 삭제

# The line once a save replaced an older memory.
control-calls-memory-updated = 메모리 업데이트 완료

# A count of memories in a call’s detail line. $count is the number.
control-calls-count-memories = 메모리 { $count }개
