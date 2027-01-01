## The activity strip above the composer: the goal, the background work and the two popovers they open.

# The background trigger when the Harness lost contact and its tasks are unknown.
chat-activity-status-unknown = 状態不明

# Why the trigger says [`STATUS_UNKNOWN`].
chat-activity-stale-tip = Ensemblr はハーネスとの接続を失いました。表示は最後に報告された内容で、次の報告で置き換わります。

# The lost-contact banner over the popover's list.
chat-activity-stale-banner = 最後に報告された内容です。Ensemblr はハーネスとの接続を失いました。次の報告でこの行は置き換わります。

# The lost-contact banner at one line; [`STALE_BANNER`] is its tooltip.
chat-activity-stale-banner-short = 最後に報告された内容です。ハーネスとの接続が切れました。

# The goal trigger's tooltip.
chat-activity-goal-tip = ゴールを表示

# The goal trigger's tooltip while the status is the last one reported.
chat-activity-goal-stale-tip = ゴールを表示します。接続が切れて以降、ハーネスはこの状態を確認していません。

# The goal popover's title.
chat-activity-goal = ゴール

# The trigger's line while a goal is set. $objective is the goal, on one line.
chat-activity-goal-line = ゴール：{ $objective }

# The background popover's title.
chat-activity-background = バックグラウンド作業

# The trigger's line while background work runs. $count is how many.
chat-activity-background-count = バックグラウンド作業：{ $count }件

# The background trigger's label when nothing runs but its popover is still open for the last output.
chat-activity-none-running = 実行中なし

# The goal trigger's label where no goal shows: the Harness may or may not have one, so it names no state.
chat-activity-goal-trigger = ゴール

# The popover when no task runs and none is on show.
chat-activity-no-tasks = バックグラウンドで実行中のものはありません。

# The detail of a sub-agent: where its work is. A Claude Code Subagent has no chat of its own; its messages sit in this conversation under the call that launched it.
chat-activity-subagent-output = 作業内容は、この会話の呼び出しの下に表示されます。

# The detail of a sub-agent beside its Show in conversation button, which already says where.
chat-activity-subagent-output-shown = 作業内容は呼び出しの下に表示されます。

# Scrolls the conversation to the call that launched a sub-agent.
chat-activity-show-in-conversation = 会話で表示

# [`SHOW_IN_CONVERSATION`]'s tooltip.
chat-activity-show-in-conversation-tip = これを閉じて、サブエージェントを起動した呼び出しまで会話をスクロールします

# The expanded output's collapser.
chat-activity-show-fewer-lines = 表示行を減らす

# What a goal status means, for its tooltip. Case: GoalStatus::Active
chat-activity-goal-status-tip-the-harness-works-toward = ハーネスはゴールに向けて作業しています。

# What a goal status means, for its tooltip. Case: GoalStatus::Paused
chat-activity-goal-status-tip-the-goal-is-paused = ゴールは一時停止中です。再開すると続行します。

# What a goal status means, for its tooltip. Case: GoalStatus::Blocked
chat-activity-goal-status-tip-the-harness-can-t = ハーネスはゴールに向けて進められません。

# What a goal status means, for its tooltip. Case: GoalStatus::UsageLimited
chat-activity-goal-status-tip-the-goal-stopped-on = ハーネスの使用上限に達したため、ゴールは停止しました。

# What a goal status means, for its tooltip. Case: GoalStatus::BudgetLimited
chat-activity-goal-status-tip-the-goal-stopped-on-2 = トークン予算に達したため、ゴールは停止しました。

# What a goal status means, for its tooltip. Case: GoalStatus::Complete
chat-activity-goal-status-tip-the-harness-reports-the = ハーネスはゴールを達成したと報告しています。

# What a goal status means, for its tooltip. Case: GoalStatus::Other(_)
chat-activity-goal-status-tip-the-status-the-harness = ハーネスが報告した状態です。

# The goal's labels in its popover.
chat-activity-objective = 目標

# The status row's label.
chat-activity-status = 状態

# The usage row's label.
chat-activity-usage = 使用量

# The last reason's label.
chat-activity-last-reason = 直前の理由

# The goal's actions.
chat-activity-edit = 編集

# Clear the goal.
chat-activity-clear = クリア

# Pause the goal.
chat-activity-pause = 一時停止

# Resume the goal.
chat-activity-resume = 再開

# Open the editor with no goal set.
chat-activity-set-goal = ゴールを設定

# The Edit button's tooltip.
chat-activity-edit-tip = 目標を変更

# The Clear button's tooltip.
chat-activity-clear-tip = ゴールを削除します。ハーネスはそれに向けた作業を止めます。

# The Pause button's tooltip.
chat-activity-pause-tip = 再開するまでゴールを一時停止

# The Resume button's tooltip.
chat-activity-resume-tip = ゴールに向けた作業を再開

# Why a goal action is off: the Harness has no goal of its own.
chat-activity-no-goal-support = このハーネスには、ここから変更できるゴールがありません。

# Why a goal action is off: a change is on its way.
chat-activity-goal-pending = ゴールの変更を処理中です。

# The goal popover with no goal.
chat-activity-no-goal = ゴールなし

# The goal popover on a Harness that never reports a goal.
chat-activity-no-goal-unknown = ゴールが設定されているか、Ensemblr には判断できません。「ゴールをクリア」で、このチャットのゴールをすべて削除します。

# The label of Clear where the goal can't be seen: it names what it clears.
chat-activity-clear-goal = ゴールをクリア

# Clear's tooltip where the goal can't be seen: it still sends the clear.
chat-activity-clear-unknown-tip = ゴールが設定されているか、Ensemblr には判断できません。クリアはそのまま送信されます。

# The Set goal button's tooltip.
chat-activity-set-goal-tip = エージェントに取り組むゴールを与えます

# The editor's title over a goal that exists.
chat-activity-edit-title = ゴールを編集

# The Save button's tooltip.
chat-activity-save-tip = これをゴールに設定

# The goal editor.
chat-activity-editor-objective-placeholder = エージェントは何を目指して作業しますか？

# The budget field's label.
chat-activity-budget = トークン予算

# The budget field's placeholder.
chat-activity-budget-placeholder = 上限なし

# The budget field's unit, after its digits.
chat-activity-tokens-unit = トークン

# Save the goal.
chat-activity-save = ゴールを保存

# Back out of the editor.
chat-activity-cancel = キャンセル

# The empty-objective message.
chat-activity-objective-required = 目標を入力してください。

# The not-a-number message.
chat-activity-budget-invalid = トークン数は整数で入力するか、空のままにしてください。

# A task's state, as a word. Case: BackgroundStatus::Running
chat-activity-state-running = 実行中

# A task's state, as a word. Case: BackgroundStatus::Paused
chat-activity-state-paused = 一時停止中

# A task's state, as a word. Case: BackgroundStatus::Stopping
chat-activity-state-stopping = 停止中…

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Running
chat-activity-state-stale-last-seen-running = 最後に確認：実行中

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Paused
chat-activity-state-stale-last-seen-paused = 最後に確認：一時停止中

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Stopping
chat-activity-state-stale-last-seen-stopping = 最後に確認：停止中

# No output has arrived.
chat-activity-no-output = まだ出力はありません。

# The task has no output to read.
chat-activity-no-output-kind = この種類のタスクには、表示できる出力がありません。

# The tail is loading for the first time.
chat-activity-loading-output = 出力を読み込み中…

# The Harness can't read output.
chat-activity-no-read = このハーネスはタスクの出力を表示できません。

# Nothing is selected.
chat-activity-select-a-task = タスクを選ぶと、その出力が表示されます。

# Opens a task's output tail.
chat-activity-show-output = 出力を表示

# The Copy button.
chat-activity-copy = コピー

# The Copy button's tooltip.
chat-activity-copy-tip = 表示中の出力をコピー

# The Copy button while earlier output was discarded: it copies the retained tail only.
chat-activity-copy-tail = 末尾をコピー

# Why Copy is off.
chat-activity-copy-off = コピーできる出力はまだありません。

# Why a stop or a goal change is off: Ensemblr lost contact with the Harness.
chat-activity-stale-off = ハーネスとの接続が切れているため、復旧するまで何も送信できません。

# The footer's short reason while contact is lost: Stop is off.
chat-activity-stale-stop-note = 停止にはハーネスとの接続が必要です

# Why Stop is off: the task already ended.
chat-activity-task-ended = このタスクはすでに終了しています。

# The Stop button.
chat-activity-stop = 停止

# The Stop button, while the stop is on its way.
chat-activity-stopping = 停止中…

# Why Stop is off: the Harness stops no single task.
chat-activity-no-stop-support = このハーネスは個別のタスクを停止できません。

# Why Stop is off: the task has no stop of its own.
chat-activity-no-stop-task = このタスクには個別の停止機能がありません。作業の完了かセッションの終了とともに終わります。

# Why Stop is off: a sub-agent ends with its turn.
chat-activity-no-stop-subagent = サブエージェントには個別の停止機能がありません。ターンの終了とともに終わります。

# Why Stop is off: it already runs.
chat-activity-stop-pending = 停止を処理中です。

# The Harness declined the stop.
chat-activity-stop-refused = ハーネスがこのタスクの停止を拒否しました。

# The stop's reply never came.
chat-activity-stop-unknown = 停止を送信しましたが、結果は不明です。次の更新で判明します。

# A running task's name in a counted list; the trigger joins these with a dot. $count is how many.
chat-activity-count-running = 実行中 { $count }
chat-activity-count-stopping = 停止中 { $count }
chat-activity-count-paused = 一時停止 { $count }
# The background trigger's label after contact was lost. $what is what the strip last counted.
chat-activity-last-seen = 最後に確認：{ $what }
# The compact goal trigger's tooltip. $status is the goal's status, $objective its objective.
chat-activity-goal-compact-tip = ゴールを表示。{ $status }：{ $objective }
# The compact background trigger's label. $count is how many tasks.
chat-activity-tasks = { $count ->
   *[other] タスク { $count }件
}
# The background trigger's tooltip when nothing runs.
chat-activity-background-tip-none = 直近のバックグラウンド作業を表示
# The background trigger's tooltip. $count is how many tasks.
chat-activity-background-tip = { $count ->
   *[other] バックグラウンドのタスク { $count }件を表示
}
# The accessible name of the Stop button of a task. $name is the task.
chat-activity-stop-name = { $name } を停止
# A long command output's expander. $count is how many lines it adds.
chat-activity-show-more-lines = { $count ->
   *[other] さらに { $count }行を表示
}
# A goal's status as the Harness reports it.
chat-activity-goal-active = 有効
chat-activity-goal-paused = 一時停止中
chat-activity-goal-blocked = ブロック中
chat-activity-goal-usage-limited = 使用上限に到達
chat-activity-goal-budget-limited = 予算に到達
chat-activity-goal-complete = 完了
# Usage of a goal: Claude's iterations.
chat-activity-iterations = { $count ->
   *[other] { $count } 回の反復
}
# Usage of a goal: Codex's tokens. $used is a compact count such as 1.2k.
chat-activity-tokens = { $used } トークン
# Usage of a goal: tokens against the budget. $used and $budget are compact counts.
chat-activity-tokens-of = { $used } / { $budget } トークン
# A count in thousands. $number is such as 1.2 or 10; keep the suffix short.
# Same as English.
chat-activity-compact-thousands = { $number }k
# A count in millions. $number is such as 3.4; keep the suffix short.
# Same as English.
chat-activity-compact-millions = { $number }M
# A duration of whole seconds; keep it short.
chat-activity-elapsed-seconds = { $seconds } 秒
# A duration of whole minutes; keep it short.
chat-activity-elapsed-minutes = { $minutes } 分
# A duration of whole hours; keep it short.
chat-activity-elapsed-hours = { $hours } 時間
# A duration of hours and minutes; keep it short.
chat-activity-elapsed-hours-minutes = { $hours } 時間 { $minutes } 分
# A kind of background work, as a word.
chat-activity-kind-subagent = サブエージェント
chat-activity-kind-shell = シェル
chat-activity-kind-monitor = モニター
chat-activity-kind-workflow = ワークフロー
chat-activity-kind-mcp-task = MCP タスク
# The tool a task ran last. $tool is the tool's name.
chat-activity-last-tool = 直近のツール：{ $tool }
# The note that a task's output tail was cut. $shown and $total are sizes such as 8 KB.
chat-activity-cut = { $total } のうち末尾 { $shown } を表示しています。
# The same note when the harness didn't say how much output there was.
chat-activity-cut-unknown = 出力の末尾だけを表示しています。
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
chat-activity-copy-tail-tip = 表示中の出力をコピーします。{ $kept } それ以前の出力は失われています。
# A stale row's age: how long ago the task started. $elapsed is such as 4m.
chat-activity-started-ago = { $elapsed }前に開始
# The Stop button's tooltip for a task. $name is the task.
chat-activity-stop-tip = 「{ $name }」を停止します。ターンと他のタスクは続行します。
# A failure of a request from the strip: the Harness can't do it.
chat-activity-failure-unsupported = このハーネスはこの操作に対応していません。
# A failure of a request from the strip: no Session is running.
chat-activity-failure-not-running = セッションが実行されていないため、問い合わせできません。
# The popover's key hints, joined with dots; keep each short.
chat-activity-key-select = ↑↓ 選択
chat-activity-key-show-output = ↵ 出力を表示
chat-activity-key-stop = ⌫ 停止
chat-activity-key-close = Esc 閉じる
