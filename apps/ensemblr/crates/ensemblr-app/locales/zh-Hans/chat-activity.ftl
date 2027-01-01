## The activity strip above the composer: the goal, the background work and the two popovers they open.

# The background trigger when the Harness lost contact and its tasks are unknown.
chat-activity-status-unknown = 状态未知

# Why the trigger says [`STATUS_UNKNOWN`].
chat-activity-stale-tip = Ensemblr 与智能体程序失去连接。这里显示的是上次报告的状态，下次报告后会更新。

# The lost-contact banner over the popover's list.
chat-activity-stale-banner = Ensemblr 与智能体程序失去连接。以下为上次报告的状态，下次报告后会更新。

# The lost-contact banner at one line; [`STALE_BANNER`] is its tooltip.
chat-activity-stale-banner-short = 已与智能体程序失去连接，显示的是上次报告的状态。

# The goal trigger's tooltip.
chat-activity-goal-tip = 查看目标

# The goal trigger's tooltip while the status is the last one reported.
chat-activity-goal-stale-tip = 查看目标。失去连接后，智能体程序尚未确认此状态。

# The goal popover's title.
chat-activity-goal = 目标
# The trigger's line while a goal is set. $objective is the goal, on one line.
chat-activity-goal-line = 目标：{ $objective }

# The background popover's title.
chat-activity-background = 后台工作
# The trigger's line while background work runs. $count is how many.
chat-activity-background-count = 后台工作 · { $count }

# The background trigger's label when nothing runs but its popover is still open for the last output.
chat-activity-none-running = 没有正在运行的任务

# The goal trigger's label where no goal shows: the Harness may or may not have one, so it names no state.
chat-activity-goal-trigger = 目标

# The popover when no task runs and none is on show.
chat-activity-no-tasks = 没有后台任务。

# The detail of a sub-agent: where its work is. A Claude Code Subagent has no chat of its own; its messages sit in this conversation under the call that launched it.
chat-activity-subagent-output = 可以在此会话中对应的调用下查看其进度。

# The detail of a sub-agent beside its Show in conversation button, which already says where.
chat-activity-subagent-output-shown = 可以在对应的调用下查看其进度。

# Scrolls the conversation to the call that launched a sub-agent.
chat-activity-show-in-conversation = 在会话中查看

# [`SHOW_IN_CONVERSATION`]'s tooltip.
chat-activity-show-in-conversation-tip = 关闭此处并跳转到会话中启动子智能体的调用

# The expanded output's collapser.
chat-activity-show-fewer-lines = 收起部分输出

# What a goal status means, for its tooltip. Case: GoalStatus::Active
chat-activity-goal-status-tip-the-harness-works-toward = 智能体程序正在为实现此目标工作。

# What a goal status means, for its tooltip. Case: GoalStatus::Paused
chat-activity-goal-status-tip-the-goal-is-paused = 目标已暂停。选择继续即可恢复。

# What a goal status means, for its tooltip. Case: GoalStatus::Blocked
chat-activity-goal-status-tip-the-harness-can-t = 智能体程序无法继续推进此目标。

# What a goal status means, for its tooltip. Case: GoalStatus::UsageLimited
chat-activity-goal-status-tip-the-goal-stopped-on = 已达到智能体程序的用量上限，目标已停止。

# What a goal status means, for its tooltip. Case: GoalStatus::BudgetLimited
chat-activity-goal-status-tip-the-goal-stopped-on-2 = 已用完词元预算，目标已停止。

# What a goal status means, for its tooltip. Case: GoalStatus::Complete
chat-activity-goal-status-tip-the-harness-reports-the = 智能体程序报告目标已达成。

# What a goal status means, for its tooltip. Case: GoalStatus::Other(_)
chat-activity-goal-status-tip-the-status-the-harness = 智能体程序报告的状态。

# The goal's labels in its popover.
chat-activity-objective = 目标内容

# The status row's label.
chat-activity-status = 状态

# The usage row's label.
chat-activity-usage = 用量

# The last reason's label.
chat-activity-last-reason = 上次原因

# The goal's actions.
chat-activity-edit = 编辑

# Clear the goal.
chat-activity-clear = 清除

# Pause the goal.
chat-activity-pause = 暂停

# Resume the goal.
chat-activity-resume = 继续

# Open the editor with no goal set.
chat-activity-set-goal = 设置目标

# The Edit button's tooltip.
chat-activity-edit-tip = 修改目标内容

# The Clear button's tooltip.
chat-activity-clear-tip = 移除目标。智能体程序将停止推进此目标。

# The Pause button's tooltip.
chat-activity-pause-tip = 暂停推进目标，直到你选择继续

# The Resume button's tooltip.
chat-activity-resume-tip = 继续推进目标

# Why a goal action is off: the Harness has no goal of its own.
chat-activity-no-goal-support = 此智能体程序没有可在此处修改的目标。

# Why a goal action is off: a change is on its way.
chat-activity-goal-pending = 正在提交目标变更。

# The goal popover with no goal.
chat-activity-no-goal = 没有目标

# The goal popover on a Harness that never reports a goal.
chat-activity-no-goal-unknown = Ensemblr 无法确认是否已设置目标。清除目标会移除此聊天已设置的目标。

# The label of Clear where the goal can't be seen: it names what it clears.
chat-activity-clear-goal = 清除目标

# Clear's tooltip where the goal can't be seen: it still sends the clear.
chat-activity-clear-unknown-tip = Ensemblr 无法确认是否已设置目标。此操作仍会发送清除请求。

# The Set goal button's tooltip.
chat-activity-set-goal-tip = 为智能体设置要实现的目标

# The editor's title over a goal that exists.
chat-activity-edit-title = 编辑目标

# The Save button's tooltip.
chat-activity-save-tip = 设为目标

# The goal editor.
chat-activity-editor-objective-placeholder = 智能体要实现什么目标？

# The budget field's label.
chat-activity-budget = 词元预算

# The budget field's placeholder.
chat-activity-budget-placeholder = 无限制

# The budget field's unit, after its digits.
chat-activity-tokens-unit = 词元

# Save the goal.
chat-activity-save = 保存目标

# Back out of the editor.
chat-activity-cancel = 取消

# The empty-objective message.
chat-activity-objective-required = 请输入目标。

# The not-a-number message.
chat-activity-budget-invalid = 请输入整数形式的词元数，或留空。

# A task's state, as a word. Case: BackgroundStatus::Running
chat-activity-state-running = 运行中

# A task's state, as a word. Case: BackgroundStatus::Paused
chat-activity-state-paused = 已暂停

# A task's state, as a word. Case: BackgroundStatus::Stopping
chat-activity-state-stopping = 正在停止…

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Running
chat-activity-state-stale-last-seen-running = 上次状态为运行中

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Paused
chat-activity-state-stale-last-seen-paused = 上次状态为已暂停

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Stopping
chat-activity-state-stale-last-seen-stopping = 上次状态为正在停止

# No output has arrived.
chat-activity-no-output = 还没有输出。

# The task has no output to read.
chat-activity-no-output-kind = 这类任务没有可显示的输出。

# The tail is loading for the first time.
chat-activity-loading-output = 正在读取输出…

# The Harness can't read output.
chat-activity-no-read = 此智能体程序无法显示任务输出。

# Nothing is selected.
chat-activity-select-a-task = 选择任务以查看其输出。

# Opens a task's output tail.
chat-activity-show-output = 查看输出

# The Copy button.
chat-activity-copy = 复制

# The Copy button's tooltip.
chat-activity-copy-tip = 复制当前显示的输出

# The Copy button while earlier output was discarded: it copies the retained tail only.
chat-activity-copy-tail = 复制末尾输出

# Why Copy is off.
chat-activity-copy-off = 还没有可复制的输出。

# Why a stop or a goal change is off: Ensemblr lost contact with the Harness.
chat-activity-stale-off = 已与智能体程序失去连接，重新连接后才能发送。

# The footer's short reason while contact is lost: Stop is off.
chat-activity-stale-stop-note = 与智能体程序连接后才能停止任务

# Why Stop is off: the task already ended.
chat-activity-task-ended = 此任务已结束。

# The Stop button.
chat-activity-stop = 停止

# The Stop button, while the stop is on its way.
chat-activity-stopping = 正在停止…

# Why Stop is off: the Harness stops no single task.
chat-activity-no-stop-support = 此智能体程序无法单独停止任务。

# Why Stop is off: the task has no stop of its own.
chat-activity-no-stop-task = 此任务无法单独停止。工作完成或会话结束时，它会结束。

# Why Stop is off: a sub-agent ends with its turn.
chat-activity-no-stop-subagent = 子智能体无法单独停止。它会在当前轮次结束时停止。

# Why Stop is off: it already runs.
chat-activity-stop-pending = 正在发送停止请求。

# The Harness declined the stop.
chat-activity-stop-refused = 智能体程序拒绝停止此任务。

# The stop's reply never came.
chat-activity-stop-unknown = 已发送停止请求，但结果未知。下次更新时会确认。

# A running task's name in a counted list; the trigger joins these with a dot. $count is how many.
chat-activity-count-running = { $count } 个正在运行
chat-activity-count-stopping = { $count } 个正在停止
chat-activity-count-paused = { $count } 个已暂停
# The background trigger's label after contact was lost. $what is what the strip last counted.
chat-activity-last-seen = 上次状态：{ $what }
# The compact goal trigger's tooltip. $status is the goal's status, $objective its objective.
chat-activity-goal-compact-tip = 查看目标。{ $status }：{ $objective }
# The compact background trigger's label. $count is how many tasks.
chat-activity-tasks = { $count } 个任务
# The background trigger's tooltip when nothing runs.
chat-activity-background-tip-none = 查看上次的后台工作
# The background trigger's tooltip. $count is how many tasks.
chat-activity-background-tip = 查看 { $count } 个后台任务
# The accessible name of the Stop button of a task. $name is the task.
chat-activity-stop-name = 停止 { $name }
# A long command output's expander. $count is how many lines it adds.
chat-activity-show-more-lines = 再显示 { $count } 行
# A goal's status as the Harness reports it.
chat-activity-goal-active = 进行中
chat-activity-goal-paused = 已暂停
chat-activity-goal-blocked = 受阻
chat-activity-goal-usage-limited = 已达用量上限
chat-activity-goal-budget-limited = 已达预算上限
chat-activity-goal-complete = 已完成
# Usage of a goal: Claude's iterations.
chat-activity-iterations = 已迭代 { $count } 次
# Usage of a goal: Codex's tokens. $used is a compact count such as 1.2k.
chat-activity-tokens = { $used } 个词元
# Usage of a goal: tokens against the budget. $used and $budget are compact counts.
chat-activity-tokens-of = { $used } / { $budget } 个词元
# A count in thousands. $number is such as 1.2 or 10; keep the suffix short.
# Same as English.
chat-activity-compact-thousands = { $number }k
# A count in millions. $number is such as 3.4; keep the suffix short.
# Same as English.
chat-activity-compact-millions = { $number }M
# A duration of whole seconds; keep it short.
chat-activity-elapsed-seconds = { $seconds } 秒
# A duration of whole minutes; keep it short.
chat-activity-elapsed-minutes = { $minutes } 分钟
# A duration of whole hours; keep it short.
chat-activity-elapsed-hours = { $hours } 小时
# A duration of hours and minutes; keep it short.
chat-activity-elapsed-hours-minutes = { $hours } 小时 { $minutes } 分钟
# A kind of background work, as a word.
chat-activity-kind-subagent = 子智能体
# Same as English.
chat-activity-kind-shell = Shell
chat-activity-kind-monitor = 监控
chat-activity-kind-workflow = 工作流
chat-activity-kind-mcp-task = MCP 任务
# The tool a task ran last. $tool is the tool's name.
chat-activity-last-tool = 上次使用的工具：{ $tool }
# The note that a task's output tail was cut. $shown and $total are sizes such as 8 KB.
chat-activity-cut = 显示最后 { $shown }（共 { $total }）。
# The same note when the harness didn't say how much output there was.
chat-activity-cut-unknown = 仅显示输出的末尾。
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
chat-activity-copy-tail-tip = 复制当前显示的输出。{ $kept }，更早的输出已清除。
# A stale row's age: how long ago the task started. $elapsed is such as 4m.
chat-activity-started-ago = { $elapsed }前开始
# The Stop button's tooltip for a task. $name is the task.
chat-activity-stop-tip = 停止「{ $name }」。当前轮次和其他任务会继续。
# A failure of a request from the strip: the Harness can't do it.
chat-activity-failure-unsupported = 此智能体程序不支持该操作。
# A failure of a request from the strip: no Session is running.
chat-activity-failure-not-running = 会话未运行，无法发送请求。
# The popover's key hints, joined with dots; keep each short.
chat-activity-key-select = ↑↓ 选择
chat-activity-key-show-output = ↵ 查看输出
chat-activity-key-stop = ⌫ 停止
chat-activity-key-close = Esc 关闭
