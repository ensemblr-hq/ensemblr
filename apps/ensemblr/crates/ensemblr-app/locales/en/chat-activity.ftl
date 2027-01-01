## The activity strip above the composer: the goal, the background work and the two popovers they open.

# The background trigger when the Harness lost contact and its tasks are unknown.
chat-activity-status-unknown = Status unknown

# Why the trigger says [`STATUS_UNKNOWN`].
chat-activity-stale-tip = Ensemblr lost contact with the Harness. What it lists is the last it reported; the next report replaces it.

# The lost-contact banner over the popover's list.
chat-activity-stale-banner = Last reported. Ensemblr lost contact with the Harness; the next report replaces these rows.

# The lost-contact banner at one line; [`STALE_BANNER`] is its tooltip.
chat-activity-stale-banner-short = Last reported. Contact with the Harness was lost.

# The goal trigger's tooltip.
chat-activity-goal-tip = Show the goal

# The goal trigger's tooltip while the status is the last one reported.
chat-activity-goal-stale-tip = Show the goal. The Harness hasn't confirmed this status since contact was lost.

# The goal popover's title.
chat-activity-goal = Goal
# The trigger's line while a goal is set. $objective is the goal, on one line.
chat-activity-goal-line = Goal: { $objective }

# The background popover's title.
chat-activity-background = Background work
# The trigger's line while background work runs. $count is how many.
chat-activity-background-count = Background work · { $count }

# The background trigger's label when nothing runs but its popover is still open for the last output.
chat-activity-none-running = None running

# The goal trigger's label where no goal shows: the Harness may or may not have one, so it names no state.
chat-activity-goal-trigger = Goal

# The popover when no task runs and none is on show.
chat-activity-no-tasks = Nothing runs in the background.

# The detail of a sub-agent: where its work is. A Claude Code Subagent has no chat of its own; its messages sit in this conversation under the call that launched it.
chat-activity-subagent-output = Its work shows in this conversation, under its call.

# The detail of a sub-agent beside its Show in conversation button, which already says where.
chat-activity-subagent-output-shown = Its work shows under its call.

# Scrolls the conversation to the call that launched a sub-agent.
chat-activity-show-in-conversation = Show in conversation

# [`SHOW_IN_CONVERSATION`]'s tooltip.
chat-activity-show-in-conversation-tip = Close this and scroll the conversation to the call that started the sub-agent

# The expanded output's collapser.
chat-activity-show-fewer-lines = Show fewer lines

# What a goal status means, for its tooltip. Case: GoalStatus::Active
chat-activity-goal-status-tip-the-harness-works-toward = The Harness works toward the goal.

# What a goal status means, for its tooltip. Case: GoalStatus::Paused
chat-activity-goal-status-tip-the-goal-is-paused = The goal is paused. Resume it to carry on.

# What a goal status means, for its tooltip. Case: GoalStatus::Blocked
chat-activity-goal-status-tip-the-harness-can-t = The Harness can't make progress toward the goal.

# What a goal status means, for its tooltip. Case: GoalStatus::UsageLimited
chat-activity-goal-status-tip-the-goal-stopped-on = The goal stopped on the Harness's usage limit.

# What a goal status means, for its tooltip. Case: GoalStatus::BudgetLimited
chat-activity-goal-status-tip-the-goal-stopped-on-2 = The goal stopped on its token budget.

# What a goal status means, for its tooltip. Case: GoalStatus::Complete
chat-activity-goal-status-tip-the-harness-reports-the = The Harness reports the goal reached.

# What a goal status means, for its tooltip. Case: GoalStatus::Other(_)
chat-activity-goal-status-tip-the-status-the-harness = The status the Harness reported.

# The goal's labels in its popover.
chat-activity-objective = Objective

# The status row's label.
chat-activity-status = Status

# The usage row's label.
chat-activity-usage = Usage

# The last reason's label.
chat-activity-last-reason = Last reason

# The goal's actions.
chat-activity-edit = Edit

# Clear the goal.
chat-activity-clear = Clear

# Pause the goal.
chat-activity-pause = Pause

# Resume the goal.
chat-activity-resume = Resume

# Open the editor with no goal set.
chat-activity-set-goal = Set goal

# The Edit button's tooltip.
chat-activity-edit-tip = Change the objective

# The Clear button's tooltip.
chat-activity-clear-tip = Remove the goal. The Harness stops working toward it.

# The Pause button's tooltip.
chat-activity-pause-tip = Pause the goal until you resume it

# The Resume button's tooltip.
chat-activity-resume-tip = Resume working toward the goal

# Why a goal action is off: the Harness has no goal of its own.
chat-activity-no-goal-support = This Harness has no goal to change from here.

# Why a goal action is off: a change is on its way.
chat-activity-goal-pending = A goal change is on its way.

# The goal popover with no goal.
chat-activity-no-goal = No goal

# The goal popover on a Harness that never reports a goal.
chat-activity-no-goal-unknown = Ensemblr can't tell whether a goal is set. Clear goal removes any goal set for this chat.

# The label of Clear where the goal can't be seen: it names what it clears.
chat-activity-clear-goal = Clear goal

# Clear's tooltip where the goal can't be seen: it still sends the clear.
chat-activity-clear-unknown-tip = Ensemblr can't tell whether a goal is set. This sends the clear anyway.

# The Set goal button's tooltip.
chat-activity-set-goal-tip = Give the agent a goal to work toward

# The editor's title over a goal that exists.
chat-activity-edit-title = Edit goal

# The Save button's tooltip.
chat-activity-save-tip = Set this as the goal

# The goal editor.
chat-activity-editor-objective-placeholder = What should the agent work toward?

# The budget field's label.
chat-activity-budget = Token budget

# The budget field's placeholder.
chat-activity-budget-placeholder = No limit

# The budget field's unit, after its digits.
chat-activity-tokens-unit = tokens

# Save the goal.
chat-activity-save = Save goal

# Back out of the editor.
chat-activity-cancel = Cancel

# The empty-objective message.
chat-activity-objective-required = Enter an objective.

# The not-a-number message.
chat-activity-budget-invalid = Enter a whole number of tokens, or leave it empty.

# A task's state, as a word. Case: BackgroundStatus::Running
chat-activity-state-running = Running

# A task's state, as a word. Case: BackgroundStatus::Paused
chat-activity-state-paused = Paused

# A task's state, as a word. Case: BackgroundStatus::Stopping
chat-activity-state-stopping = Stopping…

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Running
chat-activity-state-stale-last-seen-running = Last seen running

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Paused
chat-activity-state-stale-last-seen-paused = Last seen paused

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Stopping
chat-activity-state-stale-last-seen-stopping = Last seen stopping

# No output has arrived.
chat-activity-no-output = No output yet.

# The task has no output to read.
chat-activity-no-output-kind = This kind of task has no output to show.

# The tail is loading for the first time.
chat-activity-loading-output = Reading the output…

# The Harness can't read output.
chat-activity-no-read = This Harness can't show a task's output.

# Nothing is selected.
chat-activity-select-a-task = Select a task to see its output.

# Opens a task's output tail.
chat-activity-show-output = Show output

# The Copy button.
chat-activity-copy = Copy

# The Copy button's tooltip.
chat-activity-copy-tip = Copy the output shown

# The Copy button while earlier output was discarded: it copies the retained tail only.
chat-activity-copy-tail = Copy tail

# Why Copy is off.
chat-activity-copy-off = There is no output to copy yet.

# Why a stop or a goal change is off: Ensemblr lost contact with the Harness.
chat-activity-stale-off = Contact with the Harness was lost, so nothing can be sent until it is back.

# The footer's short reason while contact is lost: Stop is off.
chat-activity-stale-stop-note = Stop needs contact with the Harness

# Why Stop is off: the task already ended.
chat-activity-task-ended = This task has ended.

# The Stop button.
chat-activity-stop = Stop

# The Stop button, while the stop is on its way.
chat-activity-stopping = Stopping…

# Why Stop is off: the Harness stops no single task.
chat-activity-no-stop-support = This Harness can't stop a single task.

# Why Stop is off: the task has no stop of its own.
chat-activity-no-stop-task = This task has no stop of its own. It ends with its work or with the Session.

# Why Stop is off: a sub-agent ends with its turn.
chat-activity-no-stop-subagent = A sub-agent has no stop of its own. It ends when its turn ends.

# Why Stop is off: it already runs.
chat-activity-stop-pending = The stop is on its way.

# The Harness declined the stop.
chat-activity-stop-refused = The Harness refused to stop this task.

# The stop's reply never came.
chat-activity-stop-unknown = The stop went out but the outcome is unknown. The next update settles it.

# A running task's name in a counted list; the trigger joins these with a dot. $count is how many.
chat-activity-count-running = { $count } running
chat-activity-count-stopping = { $count } stopping
chat-activity-count-paused = { $count } paused
# The background trigger's label after contact was lost. $what is what the strip last counted.
chat-activity-last-seen = Last seen { $what }
# The compact goal trigger's tooltip. $status is the goal's status, $objective its objective.
chat-activity-goal-compact-tip = Show the goal. { $status }: { $objective }
# The compact background trigger's label. $count is how many tasks.
chat-activity-tasks = { $count ->
    [one] { $count } task
   *[other] { $count } tasks
}
# The background trigger's tooltip when nothing runs.
chat-activity-background-tip-none = Show the last background work
# The background trigger's tooltip. $count is how many tasks.
chat-activity-background-tip = { $count ->
    [one] Show the { $count } task in the background
   *[other] Show the { $count } tasks in the background
}
# The accessible name of the Stop button of a task. $name is the task.
chat-activity-stop-name = Stop { $name }
# A long command output's expander. $count is how many lines it adds.
chat-activity-show-more-lines = { $count ->
    [one] Show { $count } more line
   *[other] Show { $count } more lines
}
# A goal's status as the Harness reports it.
chat-activity-goal-active = Active
chat-activity-goal-paused = Paused
chat-activity-goal-blocked = Blocked
chat-activity-goal-usage-limited = Usage limited
chat-activity-goal-budget-limited = Budget reached
chat-activity-goal-complete = Complete
# Usage of a goal: Claude's iterations.
chat-activity-iterations = { $count ->
    [one] { $count } iteration
   *[other] { $count } iterations
}
# Usage of a goal: Codex's tokens. $used is a compact count such as 1.2k.
chat-activity-tokens = { $used } tokens
# Usage of a goal: tokens against the budget. $used and $budget are compact counts.
chat-activity-tokens-of = { $used } of { $budget } tokens
# A count in thousands. $number is such as 1.2 or 10; keep the suffix short.
chat-activity-compact-thousands = { $number }k
# A count in millions. $number is such as 3.4; keep the suffix short.
chat-activity-compact-millions = { $number }M
# A duration of whole seconds; keep it short.
chat-activity-elapsed-seconds = { $seconds }s
# A duration of whole minutes; keep it short.
chat-activity-elapsed-minutes = { $minutes }m
# A duration of whole hours; keep it short.
chat-activity-elapsed-hours = { $hours }h
# A duration of hours and minutes; keep it short.
chat-activity-elapsed-hours-minutes = { $hours }h { $minutes }m
# A kind of background work, as a word.
chat-activity-kind-subagent = Subagent
chat-activity-kind-shell = Shell
chat-activity-kind-monitor = Monitor
chat-activity-kind-workflow = Workflow
chat-activity-kind-mcp-task = MCP task
# The tool a task ran last. $tool is the tool's name.
chat-activity-last-tool = Last tool: { $tool }
# The note that a task's output tail was cut. $shown and $total are sizes such as 8 KB.
chat-activity-cut = Showing the last { $shown } of { $total }.
# The same note when the harness didn't say how much output there was.
chat-activity-cut-unknown = Showing only the end of the output.
# A size in bytes.
chat-activity-bytes = { $count } B
# A size in kilobytes. $number is such as 8 or 2.4.
chat-activity-kilobytes = { $number } KB
# A size in megabytes. $number is such as 2.4.
chat-activity-megabytes = { $number } MB
# The Copy button's tooltip while earlier output was discarded. $kept is the note on the cut, such as "Showing the last 8 KB of 3 MB".
chat-activity-copy-tail-tip = Copy the output shown. { $kept }; earlier output is gone.
# A stale row's age: how long ago the task started. $elapsed is such as 4m.
chat-activity-started-ago = Started { $elapsed } ago
# The Stop button's tooltip for a task. $name is the task.
chat-activity-stop-tip = Stop “{ $name }”. The turn and the other tasks carry on.
# A failure of a request from the strip: the Harness can't do it.
chat-activity-failure-unsupported = This Harness doesn't support that.
# A failure of a request from the strip: no Session is running.
chat-activity-failure-not-running = The Session isn't running, so there is nothing to ask.
# The popover's key hints, joined with dots; keep each short.
chat-activity-key-select = ↑↓ select
chat-activity-key-show-output = ↵ show output
chat-activity-key-stop = ⌫ stop
chat-activity-key-close = Esc close
