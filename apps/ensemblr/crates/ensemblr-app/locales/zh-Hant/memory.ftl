## Settings, Memory: what agents remember (ADR 0318).

# Label of the Shared memory switch.
memory-switch = 共用記憶

# Under that label: what the switch does.
memory-switch-line = Claude Code、Codex 與 Pi 在整個裝置群組中共用一份記憶。關閉後，各自改用自己的記憶。

# Under the switch while it is off.
memory-restart = 已在執行的對話會繼續使用它，直到重新啟動為止。

# On a repository’s page while the switch is off.
memory-off = 共用記憶已關閉。

# In place of an empty list under All repositories while the switch is off.
memory-nothing = 目前還沒有內容。

# Button that adds a memory.
memory-add = 新增

# Title of the dialog that adds a memory.
memory-add-title = 新增記憶

# Title of the dialog that edits a memory.
memory-edit-title = 編輯記憶

# Button that saves the dialog.
memory-save = 儲存

# Label of the field with one line that says what to remember.
memory-summary = 摘要

# What the empty Summary field shows.
memory-summary-hint = 代理程式應該記住什麼？

# Label of the field with the memory’s full text.
memory-details = 詳細資訊（選填）

# What the empty Details field shows.
memory-details-hint = 代理程式還應該知道什麼？

# Label of the picker of where a memory applies.
memory-place = 適用範圍

# A group title and a choice: memories that every repository gets.
memory-all = 所有儲存庫

# The choice and the timeline word for the repository at hand.
memory-this-repository = 這個儲存庫

# On a repository’s page while no repository is picked.
memory-no-repository = 尚未選擇儲存庫。

# Shown before the list arrives.
memory-loading = 載入中…

# Menu item that opens the edit dialog.
memory-edit = 編輯

# Menu item and button that moves memories elsewhere.
memory-move = 移至…

# Menu item and button that deletes a memory.
memory-delete = 刪除

# Title of the question before a memory is deleted.
memory-delete-title = 刪除這則記憶？

# What a screen reader calls a row’s menu button. $name is the memory’s summary.
memory-actions-for = { $name } 的操作

# Why a change failed.
memory-failure-gone = 這則記憶已遭刪除或移動。

# Why a save failed.
memory-failure-description = 摘要須為一行，最多 1000 個字元。

# Why a save failed.
memory-failure-text = 詳細資訊不能超過 16 KB。

# Why a save failed.
memory-failure-secret = 其中似乎包含密鑰或權杖。請移除後再儲存。

# Shown in place of the list when nothing is remembered there.
memory-empty = 目前還沒有內容。當你糾正代理程式或說明長期規則時，代理程式會儲存到這裡。

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = 未整理

# Under the Unsorted title: where these came from, and that sorting them is optional.
memory-unsorted-line = 來自對應不到任何儲存庫的舊 Claude Code 資料夾。代理程式搜尋時找得到，可以留在這裡。

# The same line while the Shared memory switch is off.
memory-unsorted-line-off = 來自對應不到任何儲存庫的舊 Claude Code 資料夾。

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = { $count } 則記憶

# Who saved a row and when: $who is a product name such as Claude Code, or memory-you; $when such as "2 days ago".
memory-by = { $who }，{ $when }

# The user, as the one who saved a memory.
memory-you = 你

# Who saved a row that was brought in from a Harness’s own memory files.
memory-imported = 匯入

# Shown when the daemon that keeps the memories doesn’t answer.
memory-unanswered = Ensemblr 常駐程式沒有回應，無法讀取或更改記憶。

# What a screen reader calls a group’s Move to… button. $folder is its name.
memory-move-folder = 移動 { $folder } 的全部記憶
