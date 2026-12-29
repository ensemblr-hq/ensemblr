## The right panel's words: its tabs, All files, Changes and Go to File.

# The source menu's first two items.
review-panel-all-changes = 所有變更

# The uncommitted changes, as the source menu names them.
review-panel-uncommitted = 未提交的變更

# The source menu's group of commits.
review-panel-commits = 提交

# The uncommitted changes, on the strip's chip that leaves them.
review-panel-uncommitted-short = 未提交

# The source menu's button.
review-panel-choose-source = 選擇要顯示的變更

# The chip that goes back to All changes.
review-panel-show-all = 顯示所有變更

# The grouping toggle, while the list is flat.
review-panel-group-by-folder = 依資料夾分組

# The grouping toggle, while the list is by folder.
review-panel-show-as-list = 以清單顯示

# The Agents tab's toggle, while closed agents are hidden.
review-panel-show-closed-agents = 顯示已關閉的代理程式

# The Agents tab's toggle, while closed agents show.
review-panel-hide-closed-agents = 隱藏已關閉的代理程式

# The same toggle beside the count of closed agents: hides them.
review-panel-hide = 隱藏

# The same toggle beside the count of closed agents: shows them.
review-panel-show = 顯示

# How many of the Workspace's agents are closed.
review-panel-closed-agents = { $count ->
    [0] 沒有已關閉的代理程式
   *[other] { $count } 個已關閉的代理程式
}

# What the banner offers.
review-panel-operation-next = 請自行解決衝突，或請代理程式處理，再繼續作業。

# The list is on its way.
review-panel-loading = 正在讀取變更…

# A large folder: it doesn't open by itself.
review-panel-large = 大型資料夾。展開後可查看內容。

# The worktree's first page is on its way.
review-panel-listing = 正在列出內容…

# An open folder that holds nothing.
review-panel-empty-folder = 此資料夾是空的。

# An empty worktree.
review-panel-empty-worktree = 此工作樹是空的。

# Go to File's field.
review-panel-search-placeholder = 前往檔案

# All files' tool, which opens Go to File.
review-panel-go-to-file = 前往檔案

# Nothing matched.
review-panel-no-match = 找不到符合的檔案。

# The index is still being built.
review-panel-indexing = 仍在為工作樹建立索引，稍後可能會有更多結果。

# The panel with nothing to show: no Workspace.
review-panel-no-workspace = 選擇要審查變更的工作區。

# A row's Viewed toggle on a file already viewed: what clicking it does.
review-panel-mark-not-viewed = 標記為未檢視

# A row's Viewed toggle on a file not yet viewed: what clicking it does.
review-panel-mark-viewed = 標記為已檢視

# The heading over the conflicted files.
review-panel-group-conflicts = 衝突

# The heading over the changed files.
review-panel-group-changes = 變更

# A file's status as one letter, which carries it without colour: added. Keep it to one character.
# Same as English.
review-panel-letter-added = A

# A file's status as one letter: untracked. Keep it to one character.
# Same as English.
review-panel-letter-untracked = U

# A file's status as one letter: modified. Keep it to one character.
# Same as English.
review-panel-letter-modified = M

# A file's status as one letter: deleted. Keep it to one character.
# Same as English.
review-panel-letter-deleted = D

# A file's status as one letter: renamed. Keep it to one character.
# Same as English.
review-panel-letter-renamed = R

# A file's status as one letter: conflicted. Keep it to one character.
# Same as English.
review-panel-letter-conflicted = !

# A file's status in words, the letter's tooltip and accessible name: added.
review-panel-status-added = 已新增

# A file's status in words: not tracked by git yet.
review-panel-status-untracked = 未追蹤

# A file's status in words: modified.
review-panel-status-modified = 已修改

# A file's status in words: deleted.
review-panel-status-deleted = 已刪除

# A file's status in words: renamed.
review-panel-status-renamed = 已重新命名

# A file's status in words: in conflict.
review-panel-status-conflicted = 有衝突

# A Changes row's accessible name. $name is the file, $status its status in words.
review-panel-file-label = { $name }，{ $status }

# The banner shown when a merge stopped on conflicts.
review-panel-operation-merge = 合併因衝突而停止。

# The banner shown when a rebase stopped on conflicts.
review-panel-operation-rebase = 重定基底因衝突而停止。

# The banner shown when a cherry-pick stopped on conflicts.
review-panel-operation-cherry-pick = 揀選提交因衝突而停止。

# The banner shown when a revert stopped on conflicts.
review-panel-operation-revert = 還原因衝突而停止。

# Why the Changes list isn't the whole of what was asked: there is no base branch.
review-panel-degraded-no-base = 目前沒有已知的基底分支，這裡顯示未提交的變更。

# Why the Changes list isn't the whole of what was asked: the repository couldn't be read.
review-panel-degraded-unreadable = Ensemblr 無法讀取儲存庫，目前顯示上次的清單。

# The title of the empty state when the source shown has no changes.
review-panel-no-changes-title = 尚無變更

# The line under that title.
review-panel-no-changes-line = 檔案變更後會顯示於此。

# The title of the empty state when there are no uncommitted changes.
review-panel-nothing-uncommitted-title = 沒有未提交的變更

# The line under that title.
review-panel-nothing-uncommitted-line = 所有變更均已提交。

# A folder's unlisted rest. $count is how many entries are not shown.
review-panel-more = 另有 { $count } 項

# What Go to File's keys do. $open and $attach are key chords such as ↵ and ⌘↵.
review-panel-search-hint = { $open } 開啟 · { $attach } 附加至聊天
