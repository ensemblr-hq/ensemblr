## A Task's timeline: its status words, tool lines, Subagents, outputs and the Task view's header and controls.

# What a Subagent's card says when Claude gave it no description.
timeline-subagent-undescribed = 子代理程式
# How many Subagents are running, in words.
timeline-subagents-running = { $count } 個子代理程式正在執行

# The line under a file's name: what the Task did to it.
timeline-file-created = 已建立
# The line under a file's name: what the Task did to it.
timeline-file-changed = 已變更
# The line under a file's name when the file isn't there any more.
timeline-file-missing = 找不到

# The heading of the Work files section. $count is how many files there are.
timeline-work-files-heading = 工作檔案（{ $count }）

## The screen of a deleted Task.

# What the screen of a deleted Task says.
timeline-task-deleted = 此任務已刪除
# The button on that screen, which closes the Task; keep it short.
timeline-deleted-back = 返回

## The Outputs panel and its toggle.

# The tooltip of the header icon that shows the Outputs panel.
timeline-outputs-show = 顯示輸出
# The tooltip of the header icon that hides the Outputs panel.
timeline-outputs-hide = 隱藏輸出
# The header icon's label while the panel is hidden. $count is how many Outputs there are.
timeline-outputs-toggle-count = 輸出 { $count }
# The tooltip of an Output that lives on another Machine. $machine is its name, $path the file's path there.
timeline-output-on-machine-path = 位於 { $machine }：{ $path }
# The line under the name of an Output that lives on another Machine. $machine is its name.
timeline-output-on-machine = 位於 { $machine }

## The Task view's timeline lines.

# The label of a printed command's output when the command has no name.
timeline-command-output = 指令輸出
# A notice's link; keep it short.
timeline-open-network-settings = 開啟網路設定
# A notice's link; keep it short.
timeline-open-connectors = 開啟連接器
# A notice's link that picks a stopped turn up again; keep it short.
timeline-continue = 繼續
# The heading when the user declined to answer questions. $agent is the agent's name, $count how many questions it asked.
timeline-declined-questions = 你拒絕回答 { $agent } 的 { $count } 個問題
# The word on an approval line the user allowed.
timeline-approval-allowed = 已允許
# The word on an approval line the user denied.
timeline-approval-denied = 已拒絕
# The word on an approval line that was withdrawn before the user answered.
timeline-approval-withdrawn = 已撤回

## A Subagent's card, and a message that waits or was refused.

# What a Subagent's card says when it was stopped before it reported.
timeline-subagent-stopped = 在回報前已停止。
# What a Subagent's card says while it has no result.
timeline-subagent-no-result = 尚無結果。
# What the card of a Subagent that Concierge started says until it writes or does anything.
timeline-subagent-starting = 正在啟動…
# What a held message says it waits for. $machine is the Machine's name.
timeline-held-for-machine = 等待 { $machine } 完成
# What a held message says when it waits for a Machine the Task didn't name.
timeline-held-other-machine = 等待另一部裝置完成
# What a message held for this Task's own turn says.
timeline-held-here = 等待此任務空閒
# What a refused message says. $reason is why the daemon refused it.
timeline-not-sent = 未傳送：{ $reason }
# A refused message's button; keep it short.
timeline-retry = 重試
# A refused message's button that sends it without the Folders this Machine hasn't mapped; keep it short.
timeline-send-without-it = 略過並傳送
# A refused message's button that puts it back in the message box; keep it short.
timeline-edit = 編輯
# The tooltip of that button.
timeline-edit-tip = 放回訊息輸入區

## A failed turn.

# Under a failed turn: what to do next. Case: signing in helps.
timeline-failure-next-sign-in = 請登入，再重新傳送訊息。
# Case: Pi, which is signed in from its own program. Keep pi and /login as they are.
timeline-failure-next-pi = 請在終端機執行 pi 並輸入 /login，再重新傳送訊息。
# Case: it failed on another Machine, where signing in has to happen. $agent is the agent's name.
timeline-failure-next-elsewhere = 請在執行這項工作的裝置上登入 { $agent }。
# Case: a rate limit or billing.
timeline-failure-next-plan = 請查看方案和帳務，再繼續。
# Case: the message itself was declined.
timeline-failure-next-change = 請修改訊息後重新傳送。
# Case: sending the message again may work.
timeline-failure-next-again = 請重新傳送訊息。
# Case: the provider blocked the account. Details is the toggle under this line.
timeline-failure-next-blocked = 請查看詳細資料中的供應商說明，待問題排除後重新傳送訊息。
# Case: the provider is down.
timeline-failure-next-wait = 請稍後重新傳送訊息。
# Case: the account may not use the model.
timeline-failure-next-model = 請選擇其他模型，再重新傳送訊息。
# Case: the conversation is too long.
timeline-failure-next-context = 請縮短訊息，或新增聊天。
# Case: a limit, or the agent cancelled. Continue is the button under this line.
timeline-failure-next-continue = 選擇「繼續」即可從中斷處接續。

## The permission card's buttons.

# The permission card's note while the Task is held back. $held is the reason without its final full stop.
timeline-permission-held = { $held }。請在這次工作階段結束後回答。
# The permission card's button that denies the call; keep it short.
timeline-permission-deny = 拒絕
# The permission card's button that allows this one call, beside a lasting allow; keep it short.
timeline-permission-allow-once = 允許一次
# The permission card's button that allows the call; keep it short.
timeline-permission-allow = 允許

## The Task view's menus, header and footer.

# A right-click menu's item that copies the selected text; keep it short.
timeline-menu-copy = 複製
# A right-click menu's item that selects all the text; keep it short.
timeline-menu-select-all = 全選
# The tooltip of the button in the Task header that opens its Access level, Approval mode and Grants.
timeline-reach-tip = 存取層級、核准模式和授權
# When an Approval mode stops to ask, in a few words; starts lowercase and follows the Access level's name.
timeline-approval-ask = 操作前先詢問
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-auto = 永久刪除前先詢問
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-never-ask = 只有使用連接器時才詢問
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-ask-line = 操作前先詢問
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-auto-line = 永久刪除前先詢問
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-never-ask-line = 只有使用連接器時才詢問
# The error above the composer when the agent stopped. $agent is its name, $reason says why without a final full stop.
timeline-agent-stopped = { $agent } 已停止：{ $reason }。傳送下一則訊息即可重新啟動。
# Who a Task was shared by when the name isn't known.
timeline-the-owner = 擁有者
# The empty Task's invitation. $agent is the agent's name.
timeline-say-what-you-need = 說說你需要什麼。傳送第一則訊息後，{ $agent } 就會啟動。
# The history's line when the Task's Approval mode changed. $mode is its name.
timeline-notice-approval-mode = 核准模式已改為{ $mode }。
# The history's line when the Task's model changed. $model is its name.
timeline-notice-model = 模型已改為 { $model }。
# The history's line when the Task's thinking level changed. $level is its name.
timeline-notice-thinking-level = 思考程度已改為{ $level }。
# The history's line when the Task's Access level changed. $access is its name.
timeline-notice-access-level = 存取層級已改為{ $access }。
# The history's line when a Folder was attached read and write. $path is the Folder's path.
timeline-notice-folder-attached = 已附加資料夾 { $path }。
# The history's line when a Folder was attached read only. $path is the Folder's path.
timeline-notice-folder-attached-read-only = 已附加資料夾 { $path }，唯讀。
# The history's line when a Folder was made read only. $path is the Folder's path.
timeline-notice-folder-made-read-only = 已將資料夾 { $path } 設為唯讀。
# The history's line when a Folder was made read and write. $path is the Folder's path.
timeline-notice-folder-made-read-write = 已將資料夾 { $path } 設為可讀寫。
# The history's line when a Folder was detached. $path is the Folder's path.
timeline-notice-folder-detached = 已分離資料夾 { $path }。
# The history's line when the Task was archived.
timeline-notice-archived = 已封存。
# The history's line when the Task came back from the archive.
timeline-notice-unarchived = 已從封存中還原。
# The history's line when the user stopped a turn.
timeline-notice-stopped = 已停止。
