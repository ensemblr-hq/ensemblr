## Child worktrees' words (phase 21, ADR 0205, 0206, 0208): what the mark in.

# A button's label: throws the child away, keeping a snapshot.
child-worktrees-discard = 捨棄

# A row menu's item: merges the row's worktree back into the root.
child-worktrees-row-merge = 合併回根工作樹

# A row menu's item: throws the row's worktree away, after asking.
child-worktrees-row-discard = 捨棄工作樹…

# A row menu's item: a terminal in the row's worktree.
child-worktrees-row-terminal = 在此開啟終端機

# A row menu's item: shows the row's worktree folder.
child-worktrees-row-reveal = 顯示資料夾

# Why a row menu's terminal can't open: the daemon hasn't said where the
# worktree is.
child-worktrees-no-folder = 尚未得知此工作樹的資料夾位置

# Why a row menu's Reveal can't run: the folder is on another computer.
child-worktrees-folder-elsewhere = 此工作樹的資料夾位於另一部電腦

# A mark's tooltip, its state line: the child that is cut and idle.
child-worktrees-mark-idle = 沒有執行中的工作，也沒有超前根工作樹的提交

# A mark's state line: a Session works in the child.
child-worktrees-mark-working = 有代理程式在此工作

# A mark's state line: commits wait to merge, nothing runs.
child-worktrees-mark-ready = 可合併

# A mark's state line: the last merge back was refused for conflicts.
child-worktrees-mark-conflicts = 上次合併回根工作樹時發生衝突

# A mark's state line: merged back into the root.
child-worktrees-mark-merged = 已合併至根工作樹

# A mark's state line: discarded.
child-worktrees-mark-discarded = 已捨棄

# The confirm before a discard: what happens to the work.
child-worktrees-discard-body = 工作階段會關閉，工作樹會移除。工作成果會以快照參照保留在 Git 中。Git 忽略的檔案不在其中，會被刪除。

# The new chat's dialog: its title.
child-worktrees-new-chat-title = 在子工作樹中新增聊天

# The new chat's dialog: its name field's note.
child-worktrees-new-chat-note = 輸入工作樹名稱。分支會從根工作樹目前的提交建立。

# The new chat's dialog: its button.
child-worktrees-new-chat-ok = 建立並聊天

# The merge picker's title.
child-worktrees-merge-title = 合併工作樹

# The discard picker's title.
child-worktrees-discard-pick-title = 捨棄工作樹

# The terminal picker's title.
child-worktrees-terminal-pick-title = 在工作樹中開啟終端機

# The reveal picker's title.
child-worktrees-reveal-pick-title = 顯示工作樹的資料夾

# The pickers' note when the Workspace has no live child.
child-worktrees-no-children = 此工作區沒有子工作樹。

# The worktree picker's tooltip, on All files and Changes.
child-worktrees-picker-tip = 選擇要顯示其檔案和變更的工作樹

# The worktree picker's entry and label for the root worktree.
child-worktrees-picker-root = 根工作樹

# The confirm before a discard: its title. $name is the Child worktree's name.
child-worktrees-discard-title = 要捨棄 { $name } 嗎？

# The confirm before a Merge Back: its title. $name is the Child worktree's name.
child-worktrees-merge-confirm-title = 要將 { $name } 合併回根工作樹嗎？

# The confirm before a Merge Back: what is deleted and what stays.
child-worktrees-merge-confirm-body = 合併後，Ensemblr 會移除子工作樹。其中被 Git 忽略的檔案（例如 .env）會被刪除。.context 會保留在工作區中。

# A mark's drift, one part: commits the child is ahead of the root. Parts are joined with ' · '.
child-worktrees-drift-ahead = 超前 { $count } 筆

# A mark's drift, one part: commits the child is behind the root.
child-worktrees-drift-behind = 落後 { $count } 筆

# A mark's drift when the child and the root are level.
child-worktrees-drift-level = 與根工作樹一致

# A mark's uncommitted files. $count is how many.
child-worktrees-uncommitted = { $count } 個未提交的檔案

# The line after a refusal's file list when it was cut. $count is how many files the list leaves out.
child-worktrees-more-line = 以及另外 { $count } 個

# Why merging back was refused: git is too old.
child-worktrees-refusal-git-too-old = 合併回根工作樹需要 Git 2.38 或更新版本。此電腦上的 Git 版本太舊。

# Why merging back was refused: the root worktree has no branch checked out.
child-worktrees-refusal-root-detached = 根工作樹目前未切換至分支。請先切換至分支，再合併。

# Why merging back was refused: agents still work in the child. $count is how many.
child-worktrees-refusal-child-busy = 有 { $count } 個代理程式仍在此工作樹中工作。請先停止，再合併。

# Why merging back was refused: the child has uncommitted changes. A file list follows.
child-worktrees-refusal-child-dirty = 此工作樹有尚未提交的變更。請先提交或捨棄，再合併。

# Why merging back was refused: the child has no new commits.
child-worktrees-refusal-nothing-to-merge = 此工作樹的所有提交都已在根工作樹中，沒有可合併的提交。

# Why merging back was refused: it would conflict. A file list follows.
child-worktrees-refusal-conflicts = 合併會發生衝突，未變更任何內容。這些檔案在兩邊都有變更。

# Why merging back was refused: the root worktree has uncommitted changes. A file list follows.
child-worktrees-refusal-root-dirty = 根工作樹有尚未提交的變更。請先提交或捨棄，再合併。

# Why merging back was refused: the child is already merged or discarded.
child-worktrees-refusal-not-live = 此工作樹已合併或捨棄。

# What a cut says when the root's uncommitted files stayed behind. $count is how many.
child-worktrees-cut-without = 已從最新的提交建立。{ $count } 個未提交的檔案留在根工作樹。

# A toast: the worktree couldn't be cut. $message is the daemon's reason.
child-worktrees-failure-cut-refused = 無法建立工作樹：{ $message }

# A toast: the worktree no longer exists.
child-worktrees-failure-not-found = 找不到該工作樹。
