## Every word of a Project's automations (ADR 0250): the section's rows, their refusals and the lines that name an automation elsewhere.

# The Automations section's title.
automations-title = 自動化

# What the section is for, under its title.
automations-intro = 此專案的 .ensemblr/settings.toml 所宣告的指令。開啟後，每條指令依其間隔執行。

# The Project declares no automation.
automations-empty = 此專案沒有宣告自動化。

# The automations are on their way.
automations-loading = 正在讀取自動化…

# An automation that has no run to show yet.
automations-never-ran = 尚未執行

# An automation's command changed while the section was open. $name is the automation.
automations-notice-changed = 檢視期間，{ $name } 發生了變化。現顯示它目前執行的內容；開啟前請先檢查。

# The Project's automation checkout couldn't be updated. $reason is the daemon's reason.
automations-fetch-error = 無法更新專案的自動化簽出：{ $reason }

# How often an automation fires. $every is a span such as 15m.
automations-every = 每 { $every }

# How long a run may take before it is stopped. $timeout is a span such as 1h.
automations-timeout = { $timeout } 後停止

# State chip: the automation is off.
automations-state-off = 已關閉

# State chip: the automation is on.
automations-state-on = 已開啟

# State chip: the declared command is not the one that was turned on.
automations-state-changed = 已變更

# State chip: the latest run failed.
automations-state-failing = 失敗中

# Why a changed automation does not run.
automations-changed-reason = 指令在你開啟後發生了變化。請再次開啟才能執行。

# When the next run is due. $span is the time from now, such as 12m.
automations-next-due = 下次執行：{ $span } 後

# A run's outcome: waiting in the Compute queue.
automations-outcome-queued = 排隊中

# A run's outcome: running now.
automations-outcome-running = 執行中

# A run's outcome: it succeeded.
automations-outcome-succeeded = 成功

# A run's outcome: it failed.
automations-outcome-failed = 失敗

# A run's outcome: it ran out of time.
automations-outcome-timed-out = 已逾時

# A run's outcome: it was cancelled.
automations-outcome-cancelled = 已取消

# A run's outcome: the checkout couldn't be fetched, so nothing ran.
automations-outcome-fetch-failed = 擷取失敗

# The latest run. $outcome is its outcome, $span how long ago, such as 3h.
automations-last-run = { $outcome } · { $span }前

# The latest run, with the code its command exited with. $outcome, $span, $code.
automations-last-run-exit = { $outcome } · { $span }前 · 結束碼 { $code }

# The switch's label and tooltip. $name is the automation.
automations-switch = 依間隔執行 { $name }

# Opens the latest run's log.
automations-show-log = 檢視記錄檔

# Runs an automation now.
automations-run-now = 立即執行

# Run now's tooltip while it can run.
automations-run-now-go = 立即執行它

# Run now's tooltip while the automation is off.
automations-run-now-off = 請先開啟。

# Run now's tooltip while the command changed.
automations-run-now-changed = 它執行的內容已變化。請先再次開啟。

# Run now's tooltip while a run holds the Project.
automations-run-now-busy = 有執行佔用著此專案。請等它結束。

# The log panel's title. $name is the automation.
automations-log-title = { $name } 的最近一次執行

# The log is on its way.
automations-log-loading = 正在讀取記錄檔…

# The run wrote nothing.
automations-log-empty = 這次執行沒有寫入任何內容。

# Only the end of the log is shown.
automations-log-truncated = 記錄檔已截斷：僅顯示末尾部分。

# Closes the log panel.
automations-log-close = 關閉

# What a Session an automation's run started says of its start. $name is the automation.
automations-started-by = 由自動化 { $name } 啟動

# What a compute-queue job of an automation is for, in place of a Workspace's name.
automations-job-place = 自動化 { $project }/{ $automation }

# The title of a compute-queue job of an automation, in place of the label a Workspace job carries.
automations-job-title = 自動化 { $automation }

# The daemon refused: no such automation. $name.
automations-failure-unknown = 未宣告自動化 { $name }。

# The daemon refused: the automation checkout isn't ready. $reason.
automations-failure-no-checkout = 專案的自動化簽出尚未就緒：{ $reason }

# The daemon refused: the command changed since it was shown. $name.
automations-failure-command-changed = { $name } 在顯示之後發生了變化。
automations-failure-repository-unknown = 無法確定 { $name } 要讀取的儲存庫，因此未開啟。{ $reason }

# The daemon refused: the automation is off. $name.
automations-failure-off = { $name } 已關閉。請先開啟。

# The daemon refused: the command changed since it was turned on. $name.
automations-failure-changed = { $name } 執行的內容在開啟之後發生了變化。請再次開啟。

# The daemon refused: a run holds the Project. $running is the automation that runs.
automations-failure-busy = { $running } 的執行佔用著此專案。請等它結束。

# The daemon refused: no such run.
automations-failure-unknown-run = 該執行已不存在。

# The daemon refused: its store of automations failed.
automations-failure-store-failed = Ensemblr 無法讀取或寫入自動化的狀態。

# Run now's tooltip and refusal: another Machine runs automations. $machine is it.
automations-held-elsewhere = 僅在 { $machine } 上執行。

# The same, and a switch's tooltip: no Machine is chosen.
automations-held-none = 請先選擇執行自動化的裝置。

# Run now's tooltip and refusal: the selected Machine waits. $stopping are the names.
automations-held-waiting = 正在等待 { $stopping } 停止。

# Run now's tooltip and refusal: the Machine hasn't asked its Fleet yet.
automations-held-asking = 它會先詢問裝置群組。請稍後再試。

# Run now's tooltip and refusal: the Machine is leaving its Fleet.
automations-held-leaving = 此裝置正在退出它的裝置群組。

# Run now's tooltip and refusal, the selected Machine's row and the Fleet's card: members don't admit it. $machine is the selected one, $machines the members.
automations-held-turned-away = { $machines } 不接受 { $machine } 的連線，因此 { $machine } 不會啟動任何自動化。請在 { $machines } 上檢查 { $machine } 是否已從裝置群組移除。不會再回來的裝置可以從裝置群組移除。

# The daemon refused: the selection changed while the question was open.
automations-failure-selection-changed = 選擇在此期間已改變，因此未做任何操作。

# The daemon refused: the key names no member.
automations-failure-not-a-member = 那部裝置已不在你的裝置群組中。
