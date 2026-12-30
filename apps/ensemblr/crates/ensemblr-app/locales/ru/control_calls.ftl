## The Control layer's timeline lines: what each Ensemblr tool call says while it runs, when it is done and as the end of "Couldn't …".

# The timeline line while ensemblr_spawn_chat_tab runs.
control-calls-spawn-chat-tab-pending = Открытие вкладки чата
# The line once ensemblr_spawn_chat_tab is done.
control-calls-spawn-chat-tab-done = Вкладка чата открыта
# ensemblr_spawn_chat_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-spawn-chat-tab-attempt = открыть вкладку чата

# The timeline line while ensemblr_start_conversation runs.
control-calls-start-conversation-pending = Запуск суб-агента
# The line once ensemblr_start_conversation is done.
control-calls-start-conversation-done = Суб-агент запущен
# ensemblr_start_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-conversation-attempt = запустить суб-агента

# The timeline line while ensemblr_send_follow_up runs.
control-calls-send-follow-up-pending = Отправка дополнения
# The line once ensemblr_send_follow_up is done.
control-calls-send-follow-up-done = Дополнение отправлено
# ensemblr_send_follow_up as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-send-follow-up-attempt = отправить дополнение

# The timeline line while ensemblr_wait_for_agents runs.
control-calls-wait-for-agents-pending = Ожидание суб-агентов
# The line once ensemblr_wait_for_agents is done.
control-calls-wait-for-agents-done = Суб-агенты дождались
# ensemblr_wait_for_agents as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-agents-attempt = дождаться суб-агентов

# The timeline line while ensemblr_notify_orchestrator runs.
control-calls-notify-orchestrator-pending = Уведомление родительского чата
# The line once ensemblr_notify_orchestrator is done.
control-calls-notify-orchestrator-done = Родительский чат уведомлён
# ensemblr_notify_orchestrator as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-notify-orchestrator-attempt = уведомить родительский чат

# The timeline line while ensemblr_message_concierge runs.
control-calls-message-concierge-pending = Отправка сообщения Concierge
# The line once ensemblr_message_concierge is done.
control-calls-message-concierge-done = Сообщение Concierge отправлено
# ensemblr_message_concierge as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-message-concierge-attempt = написать Concierge

# The timeline line while ensemblr_list_models runs.
control-calls-list-models-pending = Получение списка моделей
# The line once ensemblr_list_models is done.
control-calls-list-models-done = Список моделей получен
# ensemblr_list_models as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-models-attempt = получить список моделей

# The timeline line while ensemblr_close_tab runs.
control-calls-close-tab-pending = Закрытие вкладки
# The line once ensemblr_close_tab is done.
control-calls-close-tab-done = Вкладка закрыта
# ensemblr_close_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-close-tab-attempt = закрыть вкладку

# The timeline line while ensemblr_start_terminal runs.
control-calls-start-terminal-pending = Запуск терминала
# The line once ensemblr_start_terminal is done.
control-calls-start-terminal-done = Терминал запущен
# ensemblr_start_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-terminal-attempt = запустить терминал

# The timeline line while ensemblr_list_run_scripts runs.
control-calls-list-run-scripts-pending = Получение списка скриптов запуска
# The line once ensemblr_list_run_scripts is done.
control-calls-list-run-scripts-done = Список скриптов запуска получен
# ensemblr_list_run_scripts as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-run-scripts-attempt = получить список скриптов запуска

# The timeline line while ensemblr_stop_terminal runs.
control-calls-stop-terminal-pending = Остановка терминала
# The line once ensemblr_stop_terminal is done.
control-calls-stop-terminal-done = Терминал остановлен
# ensemblr_stop_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-stop-terminal-attempt = остановить терминал

# The timeline line while ensemblr_write_terminal runs.
control-calls-write-terminal-pending = Запись в терминал
# The line once ensemblr_write_terminal is done.
control-calls-write-terminal-done = Записано в терминал
# ensemblr_write_terminal as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-write-terminal-attempt = записать в терминал

# The timeline line while ensemblr_read_terminal_output runs.
control-calls-read-terminal-output-pending = Чтение вывода терминала
# The line once ensemblr_read_terminal_output is done.
control-calls-read-terminal-output-done = Вывод терминала прочитан
# ensemblr_read_terminal_output as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-terminal-output-attempt = прочитать вывод терминала

# The timeline line while ensemblr_run_queued runs.
control-calls-run-queued-pending = Отправка задания
# The line once ensemblr_run_queued is done.
control-calls-run-queued-done = Задание отправлено
# ensemblr_run_queued as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-run-queued-attempt = отправить задание

# The timeline line while ensemblr_wait_for_job runs.
control-calls-wait-for-job-pending = Ожидание задания
# The line once ensemblr_wait_for_job is done.
control-calls-wait-for-job-done = Ожидание задания завершено
# ensemblr_wait_for_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-wait-for-job-attempt = дождаться задания

# The timeline line while ensemblr_cancel_job runs.
control-calls-cancel-job-pending = Отмена задания
# The line once ensemblr_cancel_job is done.
control-calls-cancel-job-done = Задание отменено
# ensemblr_cancel_job as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-cancel-job-attempt = отменить задание

# The timeline line while ensemblr_open_tab runs.
control-calls-open-tab-pending = Открытие предпросмотра
# The line once ensemblr_open_tab is done.
control-calls-open-tab-done = Предпросмотр открыт
# ensemblr_open_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-open-tab-attempt = открыть предпросмотр

# The timeline line while ensemblr_focus_tab runs.
control-calls-focus-tab-pending = Переход к вкладке чата
# The line once ensemblr_focus_tab is done.
control-calls-focus-tab-done = Переход к вкладке чата выполнен
# ensemblr_focus_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-tab-attempt = перейти к вкладке чата

# The timeline line while ensemblr_focus_dock_tab runs.
control-calls-focus-dock-tab-pending = Переход к вкладке дока
# The line once ensemblr_focus_dock_tab is done.
control-calls-focus-dock-tab-done = Переход к вкладке дока выполнен
# ensemblr_focus_dock_tab as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-dock-tab-attempt = перейти к вкладке дока

# The timeline line while ensemblr_focus_panel runs.
control-calls-focus-panel-pending = Показ панели
# The line once ensemblr_focus_panel is done.
control-calls-focus-panel-done = Панель показана
# ensemblr_focus_panel as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-panel-attempt = показать панель

# The timeline line while ensemblr_focus_workspace runs.
control-calls-focus-workspace-pending = Переход к пространству
# The line once ensemblr_focus_workspace is done.
control-calls-focus-workspace-done = Переход к пространству выполнен
# ensemblr_focus_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-focus-workspace-attempt = перейти к пространству

# The timeline line while ensemblr_create_workspace runs.
control-calls-create-workspace-pending = Создание пространства
# The line once ensemblr_create_workspace is done.
control-calls-create-workspace-done = Пространство создано
# ensemblr_create_workspace as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-create-workspace-attempt = создать пространство

# The timeline line while ensemblr_set_workspace_status runs.
control-calls-set-workspace-status-pending = Перемещение пространства на доске
# The line once ensemblr_set_workspace_status is done.
control-calls-set-workspace-status-done = Пространство перемещено на доске
# ensemblr_set_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-workspace-status-attempt = переместить пространство на доске

# The timeline line while ensemblr_merge_pull_request runs.
control-calls-merge-pull-request-pending = Выполняется merge pull request или запроса на слияние
# The line once ensemblr_merge_pull_request is done.
control-calls-merge-pull-request-done = Merge pull request или запроса на слияние выполнен
# ensemblr_merge_pull_request as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-pull-request-attempt = выполнить merge pull request или запроса на слияние

# The timeline line while ensemblr_get_workspace_status runs.
control-calls-get-workspace-status-pending = Чтение статуса пространства
# The line once ensemblr_get_workspace_status is done.
control-calls-get-workspace-status-done = Статус пространства прочитан
# ensemblr_get_workspace_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-status-attempt = прочитать статус пространства
control-calls-get-linked-issue-pending = Чтение связанной задачи
control-calls-get-linked-issue-done = Связанная задача прочитана
control-calls-get-linked-issue-attempt = прочитать связанную задачу

# The timeline line while ensemblr_list_projects runs.
control-calls-list-projects-pending = Получение списка проектов
# The line once ensemblr_list_projects is done.
control-calls-list-projects-done = Список проектов получен
# ensemblr_list_projects as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-projects-attempt = получить список проектов

# The timeline line while ensemblr_list_workspaces runs.
control-calls-list-workspaces-pending = Получение списка пространств
# The line once ensemblr_list_workspaces is done.
control-calls-list-workspaces-done = Список пространств получен
# ensemblr_list_workspaces as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-workspaces-attempt = получить список пространств

# The timeline line while ensemblr_list_worktrees runs.
control-calls-list-worktrees-pending = Получение списка дочерних worktree
# The line once ensemblr_list_worktrees is done.
control-calls-list-worktrees-done = Список дочерних worktree получен
# ensemblr_list_worktrees as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-worktrees-attempt = получить список дочерних worktree

# The timeline line while ensemblr_merge_worktree runs.
control-calls-merge-worktree-pending = Выполняется merge worktree
# The line once ensemblr_merge_worktree is done.
control-calls-merge-worktree-done = Merge worktree выполнен
# ensemblr_merge_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-merge-worktree-attempt = выполнить merge worktree

# The timeline line while ensemblr_discard_worktree runs.
control-calls-discard-worktree-pending = Удаление worktree
# The line once ensemblr_discard_worktree is done.
control-calls-discard-worktree-done = Worktree удалён
# ensemblr_discard_worktree as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-discard-worktree-attempt = удалить worktree

# The timeline line while ensemblr_list_tabs runs.
control-calls-list-tabs-pending = Получение списка вкладок чатов
# The line once ensemblr_list_tabs is done.
control-calls-list-tabs-done = Список вкладок чатов получен
# ensemblr_list_tabs as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-tabs-attempt = получить список вкладок чатов

# The timeline line while ensemblr_list_terminals runs.
control-calls-list-terminals-pending = Получение списка терминалов
# The line once ensemblr_list_terminals is done.
control-calls-list-terminals-done = Список терминалов получен
# ensemblr_list_terminals as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-list-terminals-attempt = получить список терминалов

# The timeline line while ensemblr_set_name runs.
control-calls-set-name-pending = Переименование вкладки
# The line once ensemblr_set_name is done.
control-calls-set-name-done = Вкладка переименована
# ensemblr_set_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-name-attempt = переименовать вкладку

# The timeline line while ensemblr_set_branch_name runs.
control-calls-set-branch-name-pending = Переименование ветки
# The line once ensemblr_set_branch_name is done.
control-calls-set-branch-name-done = Ветка переименована
# ensemblr_set_branch_name as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-branch-name-attempt = переименовать ветку

# The timeline line while ensemblr_set_summary runs.
control-calls-set-summary-pending = Сохранение сводки сессии
# The line once ensemblr_set_summary is done.
control-calls-set-summary-done = Сводка сессии сохранена
# ensemblr_set_summary as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-set-summary-attempt = сохранить сводку сессии

# The timeline line while ensemblr_get_conversation_status runs.
control-calls-get-conversation-status-pending = Проверка статуса сессии
# The line once ensemblr_get_conversation_status is done.
control-calls-get-conversation-status-done = Статус сессии проверен
# ensemblr_get_conversation_status as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-conversation-status-attempt = проверить статус сессии

# The timeline line while ensemblr_get_last_message runs.
control-calls-get-last-message-pending = Чтение отчёта
# The line once ensemblr_get_last_message is done.
control-calls-get-last-message-done = Отчёт прочитан
# ensemblr_get_last_message as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-last-message-attempt = прочитать отчёт

# The timeline line while ensemblr_read_conversation runs.
control-calls-read-conversation-pending = Чтение истории сессии
# The line once ensemblr_read_conversation is done.
control-calls-read-conversation-done = История сессии прочитана
# ensemblr_read_conversation as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-read-conversation-attempt = прочитать историю сессии

# The timeline line while ensemblr_get_workspace_diff runs.
control-calls-get-workspace-diff-pending = Чтение diff пространства
# The line once ensemblr_get_workspace_diff is done.
control-calls-get-workspace-diff-done = Diff пространства прочитан
# ensemblr_get_workspace_diff as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-workspace-diff-attempt = прочитать diff пространства

# The timeline line while ensemblr_get_diff_comments runs.
control-calls-get-diff-comments-pending = Чтение комментариев к ревью
# The line once ensemblr_get_diff_comments is done.
control-calls-get-diff-comments-done = Комментарии к ревью прочитаны
# ensemblr_get_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-diff-comments-attempt = прочитать комментарии к ревью

# The timeline line while ensemblr_add_diff_comments runs.
control-calls-add-diff-comments-pending = Добавление комментариев к ревью
# The line once ensemblr_add_diff_comments is done.
control-calls-add-diff-comments-done = Комментарии к ревью добавлены
# ensemblr_add_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-add-diff-comments-attempt = добавить комментарии к ревью

# The timeline line while ensemblr_resolve_diff_comments runs.
control-calls-resolve-diff-comments-pending = Закрытие комментариев к ревью
# The line once ensemblr_resolve_diff_comments is done.
control-calls-resolve-diff-comments-done = Комментарии к ревью закрыты
# ensemblr_resolve_diff_comments as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-resolve-diff-comments-attempt = закрыть комментарии к ревью

# The timeline line while ensemblr_start_review runs.
control-calls-start-review-pending = Запуск ревью
# The line once ensemblr_start_review is done.
control-calls-start-review-done = Ревью запущено
# ensemblr_start_review as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-start-review-attempt = запустить ревью

# The timeline line while ensemblr_linear_list_issues runs.
control-calls-linear-list-issues-pending = Получение списка задач Linear
# The line once ensemblr_linear_list_issues is done.
control-calls-linear-list-issues-done = Список задач Linear получен
# ensemblr_linear_list_issues as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-list-issues-attempt = получить список задач Linear

# The timeline line while ensemblr_linear_get_issue runs.
control-calls-linear-get-issue-pending = Чтение задачи Linear
# The line once ensemblr_linear_get_issue is done.
control-calls-linear-get-issue-done = Задача Linear прочитана
# ensemblr_linear_get_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-issue-attempt = прочитать задачу Linear

# The timeline line while ensemblr_linear_get_metadata runs.
control-calls-linear-get-metadata-pending = Чтение настроек Linear
# The line once ensemblr_linear_get_metadata is done.
control-calls-linear-get-metadata-done = Настройки Linear прочитаны
# ensemblr_linear_get_metadata as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-get-metadata-attempt = прочитать настройки Linear

# The timeline line while ensemblr_linear_create_comment runs.
control-calls-linear-create-comment-pending = Комментирование задачи Linear
# The line once ensemblr_linear_create_comment is done.
control-calls-linear-create-comment-done = Задача Linear прокомментирована
# ensemblr_linear_create_comment as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-comment-attempt = прокомментировать задачу Linear

# The timeline line while ensemblr_linear_create_issue runs.
control-calls-linear-create-issue-pending = Создание задачи Linear
# The line once ensemblr_linear_create_issue is done.
control-calls-linear-create-issue-done = Задача Linear создана
# ensemblr_linear_create_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-create-issue-attempt = создать задачу Linear

# The timeline line while ensemblr_linear_update_issue runs.
control-calls-linear-update-issue-pending = Обновление задачи Linear
# The line once ensemblr_linear_update_issue is done.
control-calls-linear-update-issue-done = Задача Linear обновлена
# ensemblr_linear_update_issue as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-linear-update-issue-attempt = обновить задачу Linear

# The timeline line while ensemblr_recall_memory runs.
control-calls-recall-memory-pending = Поиск в памяти
# The line once ensemblr_recall_memory is done.
control-calls-recall-memory-done = Поиск в памяти выполнен
# ensemblr_recall_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-recall-memory-attempt = выполнить поиск в памяти

# The timeline line while ensemblr_get_app_settings runs.
control-calls-get-app-settings-pending = Чтение настроек приложения
# The line once ensemblr_get_app_settings is done.
control-calls-get-app-settings-done = Настройки приложения прочитаны
# ensemblr_get_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-get-app-settings-attempt = прочитать настройки приложения

# The timeline line while ensemblr_update_app_settings runs.
control-calls-update-app-settings-pending = Обновление настроек приложения
# The line once ensemblr_update_app_settings is done.
control-calls-update-app-settings-done = Настройки приложения обновлены
# ensemblr_update_app_settings as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-update-app-settings-attempt = обновить настройки приложения

# The timeline line while ensemblr_ask_user_question runs.
control-calls-ask-user-question-pending = Вопрос вам
# The line once ensemblr_ask_user_question is done.
control-calls-ask-user-question-done = Вопрос задан
# ensemblr_ask_user_question as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-ask-user-question-attempt = задать вам вопрос

# The timeline line while ensemblr_exit_plan_mode runs.
control-calls-exit-plan-mode-pending = Отправка плана
# The line once ensemblr_exit_plan_mode is done.
control-calls-exit-plan-mode-done = План отправлен
# ensemblr_exit_plan_mode as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-exit-plan-mode-attempt = отправить план

# The line of a failed call. $attempt is the action as the end of the sentence ("open Chat tab").
control-calls-failed = Не удалось { $attempt }

# The line of a call the user stopped. $attempt is the action as the end of the sentence.
control-calls-stopped = Остановлено: { $attempt }

# The line of a call the user refused. $attempt is the action as the end of the sentence.
control-calls-refused = Отклонено: { $attempt }

# The timeline line while a peer Orchestrator starts.
control-calls-peer-pending = Запуск независимого чата
# The line once a peer Orchestrator started.
control-calls-peer-done = Независимый чат запущен
# Starting a peer Orchestrator as the end of "Couldn't …"; lowercase, no full stop.
control-calls-peer-attempt = запустить независимый чат

# A Child worktree cut as the end of "Couldn't …"; lowercase.
control-calls-cut-attempt = создать worktree

# A Child worktree merge as the end of "Couldn't …"; lowercase.
control-calls-merge-attempt = выполнить merge

# A Child worktree discard as the end of "Couldn't …"; lowercase.
control-calls-discard-attempt = удалить worktree

# The launch of a Session in a Child worktree which failed before it could be cut. $name is the worktree's name.
control-calls-cut-failed = Не удалось создать worktree { $name }

# A discard that could not finish. $name is the worktree's name.
control-calls-discard-failed = Не удалось удалить worktree { $name }

# The title was kept because the call could not change it.
control-calls-title-kept = Название вкладки сохранено

# The branch name was kept because the call could not change it.
control-calls-branch-kept = Название ветки сохранено

# A focus call whose target could not be shown.
control-calls-focus-unavailable = Не удалось показать цель

# A follow-up that waits for the chat to be ready.
control-calls-follow-up-deferred = Дополнение ожидает

# A terminal start that restarted the terminal.
control-calls-terminal-restarted = Терминал перезапущен

# A terminal stop in progress.
control-calls-terminal-closing = Закрытие терминала

# A terminal stop that finished.
control-calls-terminal-closed = Терминал закрыт

# A review start that reused a review Session.
control-calls-review-reused = Использована прежняя сессия ревью

# A question call whose questions got no answer.
control-calls-questions-unanswered = Вопросы без ответа

# A job cancel for a job that already ended.
control-calls-job-already-finished = Уже завершено

# A job cancel whose outcome isn't known.
control-calls-cancellation-status-unknown = Статус отмены неизвестен

# A job cancel that was requested.
control-calls-cancellation-requested = Отмена задания запрошена

# A pull request merge that was queued.
control-calls-merge-queued = Merge pull request или запроса на слияние поставлен в очередь

# A job that failed.
control-calls-job-failed = Задание завершилось сбоем

# A job that finished.
control-calls-job-finished = Задание завершено

# A job that was queued.
control-calls-job-queued = Задание в очереди

# A job that started.
control-calls-job-running = Задание запущено

# A completed wait with some sub-agents settled and others still working. $settled and $pending are counts.
control-calls-settled-and-working = Завершили работу: { $settled } · Ещё работают: { $pending }

# A completed wait: $count sub-agents settled.
control-calls-settled = Завершили работу: { $count }

# A completed wait: $count sub-agents still working.
control-calls-still-working = Ещё работают: { $count }

# A wait that finished. $count is how many sub-agents it waited for.
control-calls-wait-done = { $count ->
    [one] Ожидание { $count } суб-агента завершено
    [few] Ожидание { $count } суб-агентов завершено
    [many] Ожидание { $count } суб-агентов завершено
   *[other] Ожидание { $count } суб-агентов завершено
}

# A wait that failed. $count is how many sub-agents.
control-calls-wait-failed = { $count ->
    [one] Не удалось дождаться { $count } суб-агента
    [few] Не удалось дождаться { $count } суб-агентов
    [many] Не удалось дождаться { $count } суб-агентов
   *[other] Не удалось дождаться { $count } суб-агентов
}

# A wait the user refused. $count is how many sub-agents.
control-calls-wait-refused = { $count ->
    [one] Отклонено ожидание { $count } суб-агента
    [few] Отклонено ожидание { $count } суб-агентов
    [many] Отклонено ожидание { $count } суб-агентов
   *[other] Отклонено ожидание { $count } суб-агентов
}

# A wait the user stopped. $count is how many sub-agents.
control-calls-wait-stopped = { $count ->
    [one] Остановлено ожидание { $count } суб-агента
    [few] Остановлено ожидание { $count } суб-агентов
    [many] Остановлено ожидание { $count } суб-агентов
   *[other] Остановлено ожидание { $count } суб-агентов
}

# A wait in progress. $count is how many sub-agents.
control-calls-wait-running = { $count ->
    [one] Ожидание { $count } суб-агента
    [few] Ожидание { $count } суб-агентов
    [many] Ожидание { $count } суб-агентов
   *[other] Ожидание { $count } суб-агентов
}

# A failed job with its process exit code. $code is the number.
control-calls-exit-code = Код выхода { $code }

# A count of models in a call's detail line. $count is the number.
control-calls-count-models = { $count ->
    [one] { $count } модель
    [few] { $count } модели
    [many] { $count } моделей
   *[other] { $count } модели
}

# A count of scripts in a call's detail line. $count is the number.
control-calls-count-scripts = { $count ->
    [one] { $count } скрипт
    [few] { $count } скрипта
    [many] { $count } скриптов
   *[other] { $count } скрипта
}

# A count of terminals in a call's detail line. $count is the number.
control-calls-count-terminals = { $count ->
    [one] { $count } терминал
    [few] { $count } терминала
    [many] { $count } терминалов
   *[other] { $count } терминала
}

# A count of Projects in a call's detail line. $count is the number.
control-calls-count-projects = { $count ->
    [one] { $count } проект
    [few] { $count } проекта
    [many] { $count } проектов
   *[other] { $count } проекта
}

# A count of Workspaces in a call's detail line. $count is the number.
control-calls-count-workspaces = { $count ->
    [one] { $count } пространство
    [few] { $count } пространства
    [many] { $count } пространств
   *[other] { $count } пространства
}

# A count of Child worktrees in a call's detail line. $count is the number.
control-calls-count-worktrees = { $count ->
    [one] { $count } дочерний worktree
    [few] { $count } дочерних worktree
    [many] { $count } дочерних worktree
   *[other] { $count } дочерних worktree
}

# A count of tabs in a call's detail line. $count is the number.
control-calls-count-tabs = { $count ->
    [one] { $count } вкладка
    [few] { $count } вкладки
    [many] { $count } вкладок
   *[other] { $count } вкладки
}

# A count of files in a call's detail line. $count is the number.
control-calls-count-files = { $count ->
    [one] { $count } файл
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файла
}

# A count of comments in a call's detail line. $count is the number.
control-calls-count-comments = { $count ->
    [one] { $count } комментарий
    [few] { $count } комментария
    [many] { $count } комментариев
   *[other] { $count } комментария
}

# A count of questions in a call's detail line. $count is the number.
control-calls-count-questions = { $count ->
    [one] { $count } вопрос
    [few] { $count } вопроса
    [many] { $count } вопросов
   *[other] { $count } вопроса
}

# A count of issues in a call's detail line. $count is the number.
control-calls-count-issues = { $count ->
    [one] { $count } задача
    [few] { $count } задачи
    [many] { $count } задач
   *[other] { $count } задачи
}

# A count of teams in a call's detail line. $count is the number.
control-calls-count-teams = { $count ->
    [one] { $count } команда
    [few] { $count } команды
    [many] { $count } команд
   *[other] { $count } команды
}

# A count of entries in a call's detail line. $count is the number.
control-calls-count-entries = { $count ->
    [one] { $count } запись
    [few] { $count } записи
    [many] { $count } записей
   *[other] { $count } записи
}

# A count of jobs in a call's detail line. $count is the number.
control-calls-count-jobs = { $count ->
    [one] { $count } задание
    [few] { $count } задания
    [many] { $count } заданий
   *[other] { $count } задания
}

# The Setup script, as a terminal's kind.
control-calls-setup-script = Скрипт настройки

# A Run script, as a terminal's kind.
control-calls-run-script = Скрипт запуска

# A shell, as a terminal's kind.
control-calls-shell = Оболочка

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-general = Основные

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-models = Модели

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-providers = Провайдеры

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-git = Git

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-appearance = Внешний вид

# A settings group the Control layer accepts, as the timeline names it.
# Same as English.
control-calls-group-concierge = Concierge

# A settings group the Control layer accepts, as the timeline names it.
control-calls-group-experimental = Экспериментальные

control-calls-kaneo-list-issues-pending = Получение списка задач Kaneo
control-calls-kaneo-list-issues-done = Список задач Kaneo получен
control-calls-kaneo-list-issues-attempt = получить список задач Kaneo
control-calls-kaneo-get-issue-pending = Чтение задачи Kaneo
control-calls-kaneo-get-issue-done = Задача Kaneo прочитана
control-calls-kaneo-get-issue-attempt = прочитать задачу Kaneo
control-calls-kaneo-get-metadata-pending = Чтение настроек Kaneo
control-calls-kaneo-get-metadata-done = Настройки Kaneo прочитаны
control-calls-kaneo-get-metadata-attempt = прочитать настройки Kaneo
control-calls-kaneo-create-comment-pending = Комментирование задачи Kaneo
control-calls-kaneo-create-comment-done = Задача Kaneo прокомментирована
control-calls-kaneo-create-comment-attempt = прокомментировать задачу Kaneo
control-calls-kaneo-create-issue-pending = Создание задачи Kaneo
control-calls-kaneo-create-issue-done = Задача Kaneo создана
control-calls-kaneo-create-issue-attempt = создать задачу Kaneo
control-calls-kaneo-update-issue-pending = Обновление задачи Kaneo
control-calls-kaneo-update-issue-done = Задача Kaneo обновлена
control-calls-kaneo-update-issue-attempt = обновить задачу Kaneo

# The timeline line while ensemblr_save_memory runs.
control-calls-save-memory-pending = Сохранение в память

# The line once ensemblr_save_memory is done.
control-calls-save-memory-done = Сохранено в память

# ensemblr_save_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-save-memory-attempt = сохранить в память

# The timeline line while ensemblr_delete_memory runs.
control-calls-delete-memory-pending = Удаление из памяти

# The line once ensemblr_delete_memory is done.
control-calls-delete-memory-done = Удалено из памяти

# ensemblr_delete_memory as the end of "Couldn't …", "Didn't …" and "Stopped trying to …"; lowercase, no full stop.
control-calls-delete-memory-attempt = удалить из памяти

# The line once a save replaced an older memory.
control-calls-memory-updated = Запись в памяти обновлена

# A count of memories in a call’s detail line. $count is the number.
control-calls-count-memories = { $count ->
    [one] { $count } запись
    [few] { $count } записи
    [many] { $count } записей
   *[other] { $count } записи
}
