## Builder C's words (phase 11): the attach-and-link button and its menu, the linked row, the offer to link a folder outside the Workspace, the prompt's Restore item, the checkpoint picker, and the restore dialog.

# The attach-and-link button's tooltip.
agent-files-menu = 附加資料夾或摘要，或連結目錄
# The attach-and-link button's label while no directory is linked.
agent-files-add = 加入資料夾
# The menu's heading over the directories linked lately.
agent-files-recent = 最近使用
# The menu's heading over the Workspace's saved Session summaries, shown only when there is one to attach.
agent-files-summaries = 摘要
# A summary's row: its title and when it was saved.
# Same as English.
agent-files-summary-row = { $title } · { $ago }
# The menu's Recent heading with nothing under it.
agent-files-no-recent = 尚未連結任何目錄
# The folder picker's accept button for Attach Folder….
agent-files-pick-attach = 附加
# The folder picker's accept button for Link Directory….
agent-files-pick-link = 連結
# The linked row's label.
agent-files-linked = 已連結的目錄
# The linked row's tooltip: what a link lets the agent do, and what it doesn't hold back (ADR 0109).
agent-files-linked-tooltip = 代理程式可以讀取這些資料夾。檔案工具無法寫入，Shell 指令仍可寫入，除非權限模式要求先詢問。
# The linked row while a turn runs and the change waits.
agent-files-pending = 下次傳送時生效
# A linked directory's remove button.
agent-files-unlink = 取消連結
# The offer's button.
agent-files-link-it = 連結目錄
# The offer's dismiss button.
agent-files-dismiss = 關閉
# The offer beside a folder the Workspace doesn't hold.
agent-files-outside = { $path } 位於這個工作區之外。
# A prompt's menu item.
agent-files-restore-item = 將檔案還原至本輪之前…
# Why a prompt's Restore item is off. Case: turns-running.
agent-files-blocked-turns-running = 請等待這個工作區的代理程式完成。
# Why a prompt's Restore item is off. Case: disconnected.
agent-files-blocked-disconnected = Ensemblr 未連線至背景服務程式。
# Why a prompt's Restore item is off. Case: pruned.
agent-files-blocked-pruned = 該檢查點已被清除，只保留最新的 200 個。
# The restore dialog's title once the restore failed.
agent-files-restore-failed = 無法還原檔案
# The picker's title.
agent-files-picker-title = 還原檢查點
# The picker's line under its title.
agent-files-picker-note = 每輪開始時會儲存工作區的檔案。請選擇要還原至哪一輪開始前。
# The picker with nothing to list.
agent-files-picker-empty = 尚無檢查點。每輪開始時會儲存一個。
# A backup's line in the picker: the files as they were before a restore.
agent-files-backup = 還原前的檔案
# A checkpoint whose chat is gone.
agent-files-no-chat = 已關閉的聊天
# How long ago, in the picker's words.
agent-files-ago-just-now = 剛剛
# How long ago, in the picker's words.
agent-files-ago-minutes = { $minutes } 分鐘前
# How long ago, in the picker's words.
agent-files-ago-hours = { $hours } 小時前
# How long ago, in the picker's words.
agent-files-ago-yesterday = 昨天
# How long ago, in the picker's words.
agent-files-ago-days = { $days } 天前
# `files` files.
agent-files-count-files = { $files } 個檔案
# The restore dialog's title.
agent-files-restore-title-some = 將檔案還原至「{ $prompt }」之前？
# The restore dialog's title. Case: none.
agent-files-restore-title-none = 將檔案還原至本輪之前？
# The dialog's heading over the files.
agent-files-files-change-none = 檔案與原先相同，無須變更。
# The dialog's heading over the files.
agent-files-files-change = 會變更 { $files } 個檔案
# The dialog's promise.
agent-files-backup-note = 目前的檔案會先儲存成檢查點，因此你可以復原這次操作。
# The commits since the checkpoint, which stay.
agent-files-commits-since = 之後的 { $commits } 筆提交會保留，其中的變更會顯示為未暫存。
# What a restore does to one file. Case: remove.
agent-files-undo-remove = 移除
# What a restore does to one file. Case: revert.
agent-files-undo-revert = 還原
# What a restore does to one file. Case: bring-back.
agent-files-undo-bring-back = 恢復
# The checkbox under the files.
agent-files-branch = 同時在這裡建立對話分支
# Asks the daemon again after a load failed.
agent-files-retry = 重試
# The dialog's Cancel.
agent-files-cancel = 取消
# The dialog's confirm.
agent-files-restore = 還原檔案
# The confirm while the restore runs.
agent-files-restoring = 正在還原…
# The toast once it's done.
agent-files-restored = 已還原 { $files } 個檔案。還原前的檔案已儲存於檢查點。
