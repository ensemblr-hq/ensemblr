## Words for moving a Workspace to another Environment (phase 19, part C4): the dialog, the progress on a row or card, History's moved-away row, the banner of a Move that waits, and what each refusal says.

# The menu's and palette's label.
moving-move-to = 移動到…
# The dialog's title.
moving-title = 移動 { $workspace }
# What a Move does, under the title.
moving-body = 檔案、尚未推送的提交和工作階段會一併移動。移動完成後，這份副本會在此封存。
# Above the list of Environments.
moving-move-target = 移動到
# A greyed row's second line.
moving-unreachable = 目前無法連線
# While the check runs.
moving-checking = 正在向 { $machine } 和此電腦確認可移動的內容…
# The check itself failed.
moving-check-failed = 無法檢查此工作區。
# What stays behind.
moving-stays = 開啟中的終端機會關閉。Git 忽略的檔案不會移動，並會從這部電腦刪除，但 .context 會一併移動，「要複製的檔案」涵蓋的檔案會保留在此處的封存中。
# The confirm button.
moving-confirm = 移動到 { $machine }
# The confirm button before a target is checked.
moving-confirm-plain = 移動
# Over a list of what is running.
moving-busy-title = 請先等候以下項目完成：
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-turn = { $session } 正在進行一輪對話。
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-queued = { $session } 有 { $count } 則訊息正在等候。
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-run-script = { $name } 指令碼正在執行。
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it. Case: setup.
moving-busy-setup = 設定指令碼正在執行。
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-job = { $label } 正在運算佇列中等候。
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-signed-in = { $name } 尚未在 { $machine } 上登入，相關工作階段目前無法在該裝置繼續。
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-installed = { $machine } 尚未安裝 { $name }，相關工作階段目前無法在該裝置繼續。
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-no-models = { $name } 在 { $machine } 上沒有可用的模型，相關工作階段目前無法在該裝置繼續。
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-unsupported = { $name } 無法在 { $machine } 上執行，相關工作階段目前無法在該裝置繼續。
# How much moves.
moving-size = 將移動約 { $size } 的資料。
# The Move is over what one carries, and what is largest.
# Same as English.
moving-too-large-part = { $name }（{ $size }）
# The Move is over what one carries, and what is largest.
moving-too-large = 此工作區大小為 { $size }，超過單次移動上限 { $limit }。
# The Move is over what one carries, and what is largest.
moving-too-large-parts = 此工作區大小為 { $size }，超過單次移動上限 { $limit }。最大的項目為 { $parts }。清理後再試一次。
# The Project has no remote.
moving-no-remote = 此專案沒有遠端儲存庫，無法在 { $machine } 上複製。
# A Move's step, on a row or card, after "Moving to {machine}".
moving-checking-step = 正在檢查
# Cloning the Project there.
moving-cloning-step = 正在複製專案
# Writing the package.
moving-packing-step = 正在打包
# Unpacking on the target.
moving-unpacking-step = 正在解包
# The commit point.
moving-finishing-step = 正在此處封存
# The last step.
moving-committing-step = 正在啟用
# Sending, with a percentage.
moving-sending-step = 正在傳送 { $percent }%
# A row's and card's progress line.
moving-moving-to = 正在移動到 { $machine } · { $step }
# A sidebar row's shorter line: the step is in its tooltip.
moving-moving-short = 正在移動到 { $machine }…
# The Cancel icon's tooltip.
moving-cancel-tip = 取消移動
# History's line on the copy a Move left.
moving-moved-to = 已移動到 { $machine }
# What Restore asks of a moved-away copy.
moving-restore-ask = { $workspace } 現在位於 { $machine }。也要還原這份副本嗎？
# The question's confirm button.
moving-restore-anyway = 還原這份副本
# A Move that archived here and waits for the target.
moving-waiting = 正在等候 { $machine } 完成移動
# The banner's button.
moving-retry = 重試
# History's short line for a Move that waits on its target; the machine is in its tip.
moving-waiting-short = 移動等候中
# A finished arrival's toast.
moving-finished = { $workspace } 已完成移動，現位於 { $machine }
# A Move that came through.
moving-moved = { $workspace } 已移動到 { $machine }
# A Move the user cancelled.
moving-cancelled = 已停止移動 { $workspace }。工作區原封不動留在此處。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-moving = { $workspace } 已在移動中。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-not-live = { $workspace } 未啟用，無法移動。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-same-environment = { $workspace } 已位於 { $machine }。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-disk-full = { $machine } 必須有 { $needed } 的可用空間才能移動，目前有 { $free }。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-already-here = { $workspace } 已在 { $machine } 上啟用。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-diverged = { $machine } 上的 { $branch } 有此工作區沒有的提交。未移動任何內容。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-checked-out = { $machine } 上的 { $display } 已切換至 { $branch }。未移動任何內容。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-base-missing = { $machine } 無法擷取此工作區所依據的提交。未移動任何內容。請確認 { $machine } 能連線至專案的遠端儲存庫，且該提交仍在遠端，再試一次。
# What a refusal says, for the dialog's alert and the failure toast. Case: expired.
moving-refused-expired = 移動逾時，已停止。未移動任何內容。
# What a refusal says, for the dialog's alert and the failure toast. Case: hash-mismatch.
moving-refused-hash-mismatch = 檔案在傳輸過程中有變動。未移動任何內容，請再試一次。
# What a refusal says, for the dialog's alert and the failure toast. Case: out-of-order-unknown-committed.
moving-refused-out-of-order-unknown-committed = 兩部電腦的移動狀態不一致。未移動任何內容，請再試一次。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-names-collide = { $machine } 無法區分 { $first } 與 { $second }。未移動任何內容。請重新命名其中一個檔案，再試一次。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-has-child-worktrees = { $workspace } 有子工作樹。請先將它們合併回根工作樹或捨棄，再移動。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-failed = 移動失敗：{ $reason }。未移動任何內容。

# What a busy Workspace names when the Session has no name: used in the lines that say where a turn runs or messages wait.
moving-busy-a-session = 某個工作階段

# What a Move's check says for a destination whose name isn't known yet, inside a sentence.
moving-the-target = 目標裝置
