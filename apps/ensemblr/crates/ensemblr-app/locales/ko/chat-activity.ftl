## The activity strip above the composer: the goal, the background work and the two popovers they open.

# The background trigger when the Harness lost contact and its tasks are unknown.
chat-activity-status-unknown = 상태 알 수 없음

# Why the trigger says [`STATUS_UNKNOWN`].
chat-activity-stale-tip = Ensemblr와 하네스의 연결이 끊겼어요. 마지막으로 받은 상태를 표시하고 있으며, 다음 보고가 오면 업데이트돼요.

# The lost-contact banner over the popover's list.
chat-activity-stale-banner = 마지막으로 받은 상태예요. Ensemblr와 하네스의 연결이 끊겼어요. 다음 보고가 오면 목록이 업데이트돼요.

# The lost-contact banner at one line; [`STALE_BANNER`] is its tooltip.
chat-activity-stale-banner-short = 마지막으로 받은 상태예요. 하네스와 연결이 끊겼어요.

# The goal trigger's tooltip.
chat-activity-goal-tip = 목표 보기

# The goal trigger's tooltip while the status is the last one reported.
chat-activity-goal-stale-tip = 목표를 표시해요. 연결이 끊긴 뒤 하네스에서 이 상태를 확인하지 못했어요.

# The goal popover's title.
chat-activity-goal = 목표
# The trigger's line while a goal is set. $objective is the goal, on one line.
chat-activity-goal-line = 목표: { $objective }

# The background popover's title.
chat-activity-background = 백그라운드 작업
# The trigger's line while background work runs. $count is how many.
chat-activity-background-count = 백그라운드 작업 { $count }개

# The background trigger's label when nothing runs but its popover is still open for the last output.
chat-activity-none-running = 실행 중인 작업 없음

# The goal trigger's label where no goal shows: the Harness may or may not have one, so it names no state.
chat-activity-goal-trigger = 목표

# The popover when no task runs and none is on show.
chat-activity-no-tasks = 백그라운드에서 실행 중인 작업이 없어요.

# The detail of a sub-agent: where its work is. A Claude Code Subagent has no chat of its own; its messages sit in this conversation under the call that launched it.
chat-activity-subagent-output = 이 대화에서 하위 에이전트를 호출한 곳에 작업 내용이 표시돼요.

# The detail of a sub-agent beside its Show in conversation button, which already says where.
chat-activity-subagent-output-shown = 호출 아래에 작업 내용이 표시돼요.

# Scrolls the conversation to the call that launched a sub-agent.
chat-activity-show-in-conversation = 대화에서 보기

# [`SHOW_IN_CONVERSATION`]'s tooltip.
chat-activity-show-in-conversation-tip = 이 화면을 닫고 대화에서 하위 에이전트를 시작한 호출로 이동

# The expanded output's collapser.
chat-activity-show-fewer-lines = 줄 접기

# What a goal status means, for its tooltip. Case: GoalStatus::Active
chat-activity-goal-status-tip-the-harness-works-toward = 하네스가 목표를 향해 작업 중이에요.

# What a goal status means, for its tooltip. Case: GoalStatus::Paused
chat-activity-goal-status-tip-the-goal-is-paused = 목표가 일시 정지됐어요. 계속하려면 재개해 주세요.

# What a goal status means, for its tooltip. Case: GoalStatus::Blocked
chat-activity-goal-status-tip-the-harness-can-t = 하네스가 목표를 더 진행할 수 없어요.

# What a goal status means, for its tooltip. Case: GoalStatus::UsageLimited
chat-activity-goal-status-tip-the-goal-stopped-on = 하네스 사용량 한도에 도달해 목표가 중지됐어요.

# What a goal status means, for its tooltip. Case: GoalStatus::BudgetLimited
chat-activity-goal-status-tip-the-goal-stopped-on-2 = 토큰 한도에 도달해 목표가 중지됐어요.

# What a goal status means, for its tooltip. Case: GoalStatus::Complete
chat-activity-goal-status-tip-the-harness-reports-the = 하네스가 목표 달성을 보고했어요.

# What a goal status means, for its tooltip. Case: GoalStatus::Other(_)
chat-activity-goal-status-tip-the-status-the-harness = 하네스에서 보고한 상태예요.

# The goal's labels in its popover.
chat-activity-objective = 목표 내용

# The status row's label.
chat-activity-status = 상태

# The usage row's label.
chat-activity-usage = 사용량

# The last reason's label.
chat-activity-last-reason = 마지막 사유

# The goal's actions.
chat-activity-edit = 편집

# Clear the goal.
chat-activity-clear = 지우기

# Pause the goal.
chat-activity-pause = 일시 정지

# Resume the goal.
chat-activity-resume = 재개

# Open the editor with no goal set.
chat-activity-set-goal = 목표 설정

# The Edit button's tooltip.
chat-activity-edit-tip = 목표 내용 변경

# The Clear button's tooltip.
chat-activity-clear-tip = 목표를 지우면 하네스가 해당 목표에 대한 작업을 중지해요.

# The Pause button's tooltip.
chat-activity-pause-tip = 재개할 때까지 목표를 일시 정지

# The Resume button's tooltip.
chat-activity-resume-tip = 목표 작업 재개

# Why a goal action is off: the Harness has no goal of its own.
chat-activity-no-goal-support = 이 하네스에서는 여기서 목표를 변경할 수 없어요.

# Why a goal action is off: a change is on its way.
chat-activity-goal-pending = 목표 변경 요청을 보내고 있어요.

# The goal popover with no goal.
chat-activity-no-goal = 목표 없음

# The goal popover on a Harness that never reports a goal.
chat-activity-no-goal-unknown = Ensemblr가 목표 설정 여부를 확인하지 못했어요. '목표 지우기'로 이 채팅에 설정된 목표를 지울 수 있어요.

# The label of Clear where the goal can't be seen: it names what it clears.
chat-activity-clear-goal = 목표 지우기

# Clear's tooltip where the goal can't be seen: it still sends the clear.
chat-activity-clear-unknown-tip = Ensemblr가 목표 설정 여부를 확인하지 못했어요. 그래도 지우기 요청을 보내요.

# The Set goal button's tooltip.
chat-activity-set-goal-tip = 에이전트가 수행할 목표 설정

# The editor's title over a goal that exists.
chat-activity-edit-title = 목표 편집

# The Save button's tooltip.
chat-activity-save-tip = 이 내용을 목표로 설정

# The goal editor.
chat-activity-editor-objective-placeholder = 에이전트가 어떤 목표를 수행할까요?

# The budget field's label.
chat-activity-budget = 토큰 한도

# The budget field's placeholder.
chat-activity-budget-placeholder = 제한 없음

# The budget field's unit, after its digits.
chat-activity-tokens-unit = 토큰

# Save the goal.
chat-activity-save = 목표 저장

# Back out of the editor.
chat-activity-cancel = 취소

# The empty-objective message.
chat-activity-objective-required = 목표를 입력해 주세요.

# The not-a-number message.
chat-activity-budget-invalid = 토큰 수를 정수로 입력하거나 비워 두세요.

# A task's state, as a word. Case: BackgroundStatus::Running
chat-activity-state-running = 실행 중

# A task's state, as a word. Case: BackgroundStatus::Paused
chat-activity-state-paused = 일시 정지됨

# A task's state, as a word. Case: BackgroundStatus::Stopping
chat-activity-state-stopping = 중지 중…

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Running
chat-activity-state-stale-last-seen-running = 마지막 상태 · 실행 중

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Paused
chat-activity-state-stale-last-seen-paused = 마지막 상태 · 일시 정지됨

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Stopping
chat-activity-state-stale-last-seen-stopping = 마지막 상태 · 중지 중

# No output has arrived.
chat-activity-no-output = 아직 출력이 없어요.

# The task has no output to read.
chat-activity-no-output-kind = 이 유형의 작업에는 표시할 출력이 없어요.

# The tail is loading for the first time.
chat-activity-loading-output = 출력 읽는 중…

# The Harness can't read output.
chat-activity-no-read = 이 하네스에서는 작업 출력을 표시할 수 없어요.

# Nothing is selected.
chat-activity-select-a-task = 출력을 볼 작업을 선택해 주세요.

# Opens a task's output tail.
chat-activity-show-output = 출력 보기

# The Copy button.
chat-activity-copy = 복사

# The Copy button's tooltip.
chat-activity-copy-tip = 표시된 출력 복사

# The Copy button while earlier output was discarded: it copies the retained tail only.
chat-activity-copy-tail = 출력 끝부분 복사

# Why Copy is off.
chat-activity-copy-off = 아직 복사할 출력이 없어요.

# Why a stop or a goal change is off: Ensemblr lost contact with the Harness.
chat-activity-stale-off = 하네스와 연결이 끊겼어요. 다시 연결될 때까지 요청을 보낼 수 없어요.

# The footer's short reason while contact is lost: Stop is off.
chat-activity-stale-stop-note = 중지하려면 하네스에 연결되어 있어야 해요

# Why Stop is off: the task already ended.
chat-activity-task-ended = 이 작업은 종료됐어요.

# The Stop button.
chat-activity-stop = 중지

# The Stop button, while the stop is on its way.
chat-activity-stopping = 중지 중…

# Why Stop is off: the Harness stops no single task.
chat-activity-no-stop-support = 이 하네스는 개별 작업 중지를 지원하지 않아요.

# Why Stop is off: the task has no stop of its own.
chat-activity-no-stop-task = 이 작업만 따로 중지할 수 없어요. 작업을 마치거나 세션이 끝나면 종료돼요.

# Why Stop is off: a sub-agent ends with its turn.
chat-activity-no-stop-subagent = 하위 에이전트만 따로 중지할 수 없어요. 해당 턴이 끝나면 종료돼요.

# Why Stop is off: it already runs.
chat-activity-stop-pending = 중지 요청을 보내고 있어요.

# The Harness declined the stop.
chat-activity-stop-refused = 하네스가 이 작업의 중지 요청을 거부했어요.

# The stop's reply never came.
chat-activity-stop-unknown = 중지 요청을 보냈지만 결과를 알 수 없어요. 다음 상태 업데이트에서 확인할 수 있어요.

# A running task's name in a counted list; the trigger joins these with a dot. $count is how many.
chat-activity-count-running = 실행 중 { $count }개
chat-activity-count-stopping = 중지 중 { $count }개
chat-activity-count-paused = 일시 정지 { $count }개
# The background trigger's label after contact was lost. $what is what the strip last counted.
chat-activity-last-seen = 마지막 상태 · { $what }
# The compact goal trigger's tooltip. $status is the goal's status, $objective its objective.
chat-activity-goal-compact-tip = 목표 보기. { $status }: { $objective }
# The compact background trigger's label. $count is how many tasks.
chat-activity-tasks = 작업 { $count }개
# The background trigger's tooltip when nothing runs.
chat-activity-background-tip-none = 마지막 백그라운드 작업 보기
# The background trigger's tooltip. $count is how many tasks.
chat-activity-background-tip = 백그라운드 작업 { $count }개 보기
# The accessible name of the Stop button of a task. $name is the task.
chat-activity-stop-name = { $name } 중지
# A long command output's expander. $count is how many lines it adds.
chat-activity-show-more-lines = { $count }줄 더 보기
# A goal's status as the Harness reports it.
chat-activity-goal-active = 진행 중
chat-activity-goal-paused = 일시 정지됨
chat-activity-goal-blocked = 진행 불가
chat-activity-goal-usage-limited = 사용량 한도 도달
chat-activity-goal-budget-limited = 토큰 한도 도달
chat-activity-goal-complete = 완료
# Usage of a goal: Claude's iterations.
chat-activity-iterations = { $count }회 반복
# Usage of a goal: Codex's tokens. $used is a compact count such as 1.2k.
chat-activity-tokens = 토큰 { $used }개
# Usage of a goal: tokens against the budget. $used and $budget are compact counts.
chat-activity-tokens-of = 토큰 { $budget }개 중 { $used }개 사용
# A count in thousands. $number is such as 1.2 or 10; keep the suffix short.
# Same as English.
chat-activity-compact-thousands = { $number }k
# A count in millions. $number is such as 3.4; keep the suffix short.
# Same as English.
chat-activity-compact-millions = { $number }M
# A duration of whole seconds; keep it short.
chat-activity-elapsed-seconds = { $seconds }초
# A duration of whole minutes; keep it short.
chat-activity-elapsed-minutes = { $minutes }분
# A duration of whole hours; keep it short.
chat-activity-elapsed-hours = { $hours }시간
# A duration of hours and minutes; keep it short.
chat-activity-elapsed-hours-minutes = { $hours }시간 { $minutes }분
# A kind of background work, as a word.
chat-activity-kind-subagent = 하위 에이전트
chat-activity-kind-shell = 셸
chat-activity-kind-monitor = 모니터
chat-activity-kind-workflow = 워크플로
chat-activity-kind-mcp-task = MCP 작업
# The tool a task ran last. $tool is the tool's name.
chat-activity-last-tool = 마지막 도구: { $tool }
# The note that a task's output tail was cut. $shown and $total are sizes such as 8 KB.
chat-activity-cut = 전체 { $total }개 중 마지막 { $shown }개를 표시해요.
# The same note when the harness didn't say how much output there was.
chat-activity-cut-unknown = 출력의 끝부분만 표시해요.
# A size in bytes.
# Same as English.
chat-activity-bytes = { $count } B
# A size in kilobytes. $number is such as 8 or 2.4.
# Same as English.
chat-activity-kilobytes = { $number } KB
# A size in megabytes. $number is such as 2.4.
# Same as English.
chat-activity-megabytes = { $number } MB
# The Copy button's tooltip while earlier output was discarded. $kept is the note on the cut, such as "Showing the last 8 KB of 3 MB".
chat-activity-copy-tail-tip = 표시된 출력을 복사해요. { $kept }. 이전 출력은 삭제됐어요.
# A stale row's age: how long ago the task started. $elapsed is such as 4m.
chat-activity-started-ago = { $elapsed } 전에 시작
# The Stop button's tooltip for a task. $name is the task.
chat-activity-stop-tip = '{ $name }' 작업을 중지해요. 현재 턴과 다른 작업은 계속돼요.
# A failure of a request from the strip: the Harness can't do it.
chat-activity-failure-unsupported = 이 하네스는 해당 기능을 지원하지 않아요.
# A failure of a request from the strip: no Session is running.
chat-activity-failure-not-running = 세션이 실행 중이 아니어서 요청할 수 없어요.
# The popover's key hints, joined with dots; keep each short.
chat-activity-key-select = ↑↓ 선택
chat-activity-key-show-output = ↵ 출력 보기
chat-activity-key-stop = ⌫ 중지
chat-activity-key-close = Esc 닫기
