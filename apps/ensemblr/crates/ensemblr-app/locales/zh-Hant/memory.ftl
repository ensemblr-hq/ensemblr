## Settings, Memory: what agents remember (ADR 0318).

# Over the list in Settings, Memory, while the Shared memory switch is off.
memory-off = 共用記憶已關閉。代理程式使用自己的記憶，不會讀取或更改這裡列出的內容。

# Button that adds a memory.
memory-add = 新增

# Title of the dialog that adds a memory.
memory-add-title = 新增記憶

# Title of the dialog that edits a memory.
memory-edit-title = 編輯記憶

# Button that saves the dialog.
memory-save = 儲存

# Label of the field with a short name of the memory.
memory-name = 名稱

# Label of the picker of the kind of memory.
memory-type = 類型

# Label of the field with one line about the memory.
memory-description = 說明

# Label of the field with the memory’s full text.
memory-text = 內文

# Label of the picker of where a memory applies.
memory-place = 適用範圍

# A group title and a choice: memories that every repository gets.
memory-all = 所有儲存庫

# Shown before the list arrives.
memory-loading = 載入中…

# Group title when the repository’s Project was removed.
memory-removed-project = 已移除的專案

# Menu item that opens the edit dialog.
memory-edit = 編輯

# Menu item and button that moves memories elsewhere.
memory-move = 移至…

# Menu item and button that deletes a memory.
memory-delete = 刪除

# Title of the question before a memory is deleted.
memory-delete-title = 刪除這則記憶？

# Button that moves the memories.
memory-move-button = 移動

# What a picker shows before a place is chosen.
memory-choose = 選擇…

# A type of memory: about the user.
memory-kind-user = 關於你

# A type of memory: how to work, from a correction.
memory-kind-feedback = 回饋

# A type of memory: about the work in a repository.
memory-kind-project = 專案

# A type of memory: where to look something up.
memory-kind-reference = 參考

# A row’s second line: $kind is the type, $by who saved it.
memory-row-line = { $kind } · { $by }

# What a screen reader calls a row’s menu button. $name is the memory’s name.
memory-actions-for = { $name } 的操作

# Title of the Move dialog. $count is how many memories move.
memory-move-title = 移動 { $count } 則記憶

# Why a change failed.
memory-failure-gone = 這則記憶已遭刪除或移動。

# Why a save failed.
memory-failure-name = 名稱須為一行，最多 255 個字元。

# Why a save failed.
memory-failure-description = 說明須為一行，最多 1000 個字元。

# Why a save failed.
memory-failure-text = 內文不能是空的，也不能超過 16 KB。

# Why a save failed.
memory-failure-secret = 其中似乎包含密鑰或權杖。請移除後再儲存。

# Shown in place of the list when nothing is remembered for all repositories.
memory-empty-all = 目前還沒有適用於所有儲存庫的記憶。當你糾正代理程式或說明長期規則時，代理程式會儲存到這裡。

# Shown in place of the list when nothing is remembered about this repository.
memory-empty-repository = 目前還沒有關於此儲存庫的記憶。

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = 未整理

# Under the Unsorted title.
memory-unsorted-line = 代理程式搜尋時找得到，因此是否整理皆可。

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = { $count } 則記憶

# What follows deleting a memory.
memory-delete-line = 代理程式將不再讀取。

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
