## Builder A's words (phase 11): the Plan and AFK toggles and their tooltips, the review bar, the Plan card, and the compute queue's panel.

# The Plan Mode toggle.
agent-modes-plan = プランモード
# The AFK toggle.
agent-modes-afk = 離席モード
# What Plan Mode does, in the toggle's tooltip (Ensemblr 0.2 ADR 0060: name the behaviour).
agent-modes-plan-does = 読み取りと計画だけを行います。承認するまで何も書き込みません。
# What AFK does.
agent-modes-afk-does = 確認なしで作業します。プルリクエストまたはマージリクエストは開きますが、マージはしません。
# The review bar while a plan waits.
agent-modes-plan-ready-titled = プランのレビュー待ち · { $title }
# Why the draft can't be sent while a plan waits, and what happens to it.
agent-modes-locked = 送信はあなたの判断待ちです。入力した内容は「承認」と一緒に送信されます。
# The review bar while the user refines the plan.
agent-modes-refining = プランを修正中です。変更内容を送信してください
# Opens the plan.
agent-modes-open-plan = プランを開く
# Open plan's tooltip.
agent-modes-open-plan-does = プラン全体を表示
# Approves the plan.
agent-modes-approve = 承認
# Approve's tooltip.
agent-modes-approve-does = プランモードがオフになり、エージェントがプランを実装します
# Asks for changes.
agent-modes-refine = 修正
# Refine's tooltip.
agent-modes-refine-does = 変更点を書くと、エージェントがプラン全体を改訂します
# Hands the plan to a new chat.
agent-modes-hand-off = 引き継ぐ
# Hand off's tooltip.
agent-modes-hand-off-does = このワークスペースの新しいチャットがプランを実装します
# Hand off on this chat's model.
agent-modes-same-model = 同じモデル
# The Plan card's revision.
agent-modes-revision = 改訂 { $revision }
# Under a cut plan.
agent-modes-show-more = もっと見る
# Under an opened plan.
agent-modes-show-less = 閉じる
# The timeline's line for a decision on the plan. Case: approved.
agent-modes-decided-approved = プランを承認しました
# The timeline's line for a decision on the plan. Case: refining.
agent-modes-decided-refining = プランの変更を依頼しました
# The timeline's line for a decision on the plan. Case: handed-off.
agent-modes-decided-handed-off = プランを新しいチャットに引き継ぎました
# The timeline's line for a decision on the plan. Case: dismissed.
agent-modes-decided-dismissed = プランモードがオフになり、プランは保留になりました
# The compute queue's panel.
agent-modes-queue = 計算キュー
# The panel's count badge, as the screen reader says it.
agent-modes-jobs = { $count ->
   *[other] ジョブ { $count }件
    }
# A job that waits for a slot.
agent-modes-queued = 待機中 #{ $position }
# Runs a queued job now, past the slots.
agent-modes-start-now = 今すぐ開始
# Cancels a job.
agent-modes-cancel = キャンセル
# Opens a job's log.
agent-modes-open-log = ログを開く
# A job's Workspace, `place`, on the Machine `machine` whose queue it is in, while the app has several Environments.
agent-modes-on-machine = { $place } · { $machine }
# Show Compute Queue with nothing in it.
agent-modes-queue-empty = 計算キューは空です。
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-workspace = ワークスペース内の { $path } です。
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-place = { $place } 内の { $path } です。

# A mode toggle's tooltip while the mode is on: its name, then what it does.
agent-modes-toggle-tip-on = { $name }：オン。{ $does }
# A mode toggle's tooltip while the mode is off: its name, then what it does.
agent-modes-toggle-tip-off = { $name }：オフ。{ $does }

# The review bar while a plan waits and has no title.
agent-modes-plan-ready-untitled = プランのレビュー待ち

# The job card the compute queue's rows open on hover.
# The job card's label for who queued the job.
agent-modes-card-queued-by = 追加元
# Who queued a job the user put in the queue themselves.
agent-modes-card-you = あなた
# The job card's label for when the job was queued.
agent-modes-card-queued = 追加時刻
# The job card's label for the job's Workspace.
agent-modes-card-workspace = ワークスペース
# Who queued a job an automation started, in the job card's Queued by row.
agent-modes-card-automation = オートメーション
# The job card's label for what an automation's job belongs to, which is no Workspace.
agent-modes-card-belongs-to = 所属
# The job card's label for where the job runs: a Child worktree and a folder in it.
agent-modes-card-runs-in = 実行場所
# The job card's label for the job's log file.
agent-modes-card-log = ログ
# The job card's label for the latest earlier run of the command.
agent-modes-card-last-run = 前回の実行
# The job card's label for what the job's processes use.
agent-modes-card-usage = 使用状況
# When a job that runs was queued, `time`, and how long it waited for a slot, `waited`.
agent-modes-card-queued-waited = { $time } · { $waited } 待機
# The folder `folder` a job runs in, inside the Child worktree `worktree`.
agent-modes-card-runs-in-both = { $worktree } › { $folder }
# The latest earlier run exited with 0 after `duration`, `ago` ago.
agent-modes-card-last-passed = 成功（{ $duration }）· { $ago }
# The latest earlier run exited with the code `code` after `duration`, `ago` ago.
agent-modes-card-last-failed = 失敗（{ $duration }、終了コード { $code }）· { $ago }
# The latest earlier run was ended by a signal after `duration`, `ago` ago.
agent-modes-card-last-signal = シグナルで停止（{ $duration }）· { $ago }
# The latest earlier run was cancelled after `duration`, `ago` ago.
agent-modes-card-last-cancelled = キャンセル（{ $duration }）· { $ago }
# What a job's processes use: CPU, `cpu`, resident memory, `memory`, and how many processes there are.
agent-modes-card-usage-cpu = CPU { $cpu } · { $memory } · { $processes } プロセス
# What a job's processes use before a CPU reading exists: resident memory, `memory`, and how many processes there are.
agent-modes-card-usage-idle = { $memory } · { $processes } プロセス
# A CPU share in whole percent of one core.
agent-modes-card-percent = { $percent }%
# The job card's status line for a running job: how long it has run, `elapsed`, of the typical duration, `typical`.
agent-modes-card-status-progress = { $elapsed } / 通常 { $typical }
# The job card's status line for a running job past the typical duration: how long it has run, `elapsed`, and by how much it is over, `over`.
agent-modes-card-status-over = { $elapsed } / 通常 { $typical } · { $over } 超過
# The job card's status line for a queued job: its place in line, `position`, from 1, and how long it has waited, `waited`.
agent-modes-card-status-queued = { $position } 番目 · { $waited } 待機中
# The job card's status line for a running job with no earlier run to measure against: how long it has run, `elapsed`.
agent-modes-card-status-running = { $elapsed } 実行中
# The job card's status line for a queued job whose command ran before: place in line `position`, wait `waited`, and the typical duration `typical`.
agent-modes-card-status-queued-usually = { $position } 番目 · { $waited } 待機中 · 通常 { $typical }
# The job card's history line when the command never ran before.
agent-modes-card-no-history = 過去の実行なし
