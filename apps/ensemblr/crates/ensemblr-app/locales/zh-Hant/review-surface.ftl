## The code surface's words: its toolbar, its notices, a gap's buttons.

# The toolbar's toggles.
review-surface-unified = 統一顯示

# Side by side.
review-surface-split = 並排顯示

# Why split is off.
review-surface-split-narrow = 並排顯示需要 900 px 寬度。請加寬視窗或關閉一個面板。

# The wrap toggle's tooltip: long lines wrap.
review-surface-wrap = 長行自動換行

# The hidden characters toggle's tooltip.
review-surface-hidden = 顯示隱藏字元

# The whole file toggle's tooltip: the whole file around the changes.
review-surface-whole = 顯示完整檔案

# The file is viewed.
review-surface-viewed = 已檢視

# The menu that holds wrap, hidden characters and whole file on a narrow
# surface.
review-surface-view = 檢視

# Its items, in Title Case as menu items are.
review-surface-menu-wrap = 自動換行

# Hidden characters, in the View menu.
review-surface-menu-hidden = 顯示隱藏字元

# The whole file, in the View menu.
review-surface-menu-whole = 顯示完整檔案

# A Markdown file's source.
review-surface-source = 原始碼

# A Markdown file's preview.
review-surface-preview = 預覽

# A file outside the worktree: read-only.
review-surface-outside = 工作區外

# A gap's buttons.
# Same as English.
review-surface-gap-up = ↑ 20

# From its bottom.
# Same as English.
review-surface-gap-down = ↓ 20

# The document is on its way.
review-surface-loading = 正在開啟…

# Nothing changed in it.
review-surface-no-diff = 此檔案沒有變更。

# A picture whose file couldn't be read from its Machine.
review-surface-picture-unfetched = 無法載入這張圖片。

# An empty file.
review-surface-empty-file = 此檔案是空的。

# The composer.
review-surface-composer-placeholder = 撰寫留言

# Its send button.
review-surface-post = 留言

# Its cancel button.
review-surface-cancel = 取消

# While it sends.
review-surface-posting = 正在發表…

# A comment on the whole file.
review-surface-on-file = 此檔案的留言

# A thread's actions.
review-surface-resolve = 解決

# Open it again.
review-surface-reopen = 重新開啟

# Answer it.
review-surface-reply = 回覆

# The reply field, empty.
review-surface-reply-placeholder = 撰寫回覆…

# To the chat.
review-surface-to-chat = 加入聊天

# The file's diff, from a thread.
review-surface-open-diff = 開啟差異

# Gone.
review-surface-delete = 刪除
# A thread's action: open it on its forge. $forge is github, gitlab or other.
review-surface-on-forge = 在 { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] 代管平台
} 開啟

# The row menu's copy items.
review-surface-copy-line = 複製這一行

# The whole hunk.
review-surface-copy-hunk = 複製差異區塊

# A comment on the line.
review-surface-comment-here = 在這一行留言

# Its one action.
review-surface-ask-agent = 請代理程式解決

# A dialog that couldn't load: asks again.
review-surface-try-again = 再試一次

# A notice: a side is over the display limit. $lines is the side's line count, already formatted with separators.
review-surface-truncated = 目前顯示 { $lines } 行中的前 20,000 行，其餘內容過大，無法在此顯示。

# A binary file's line. $old and $new are the sizes before and after, such as 14.2 KB.
review-surface-binary-changed = 二進位檔案：變更前 { $old }，變更後 { $new }。

# A binary file's line when it is new. $size is its size.
review-surface-binary-added = 二進位檔案，{ $size }。

# A binary file's line when it was deleted. $size is its former size.
review-surface-binary-deleted = 已刪除的二進位檔案，{ $size }。

# A binary file's line with no sizes.
review-surface-binary = 二進位檔案。

# A gap's button when one line is hidden.
review-surface-gap-all-one = 顯示 1 行隱藏的內容

# A gap's button for all of its hidden lines. $lines is the count, formatted with separators.
review-surface-gap-all = 顯示 { $lines } 行隱藏的內容

# The reply dialog's title when the user answers their own comment.
review-surface-reply-to-you = 回覆你的留言

# The reply dialog's title. $author is whoever wrote the comment, such as @mkovacs.
review-surface-reply-to = 回覆 { $author }

# A resolved thread, collapsed. $by is who resolved it.
review-surface-resolved-by = 由 { $by } 解決

# The conflict view's line during a merge or rebase, with the sides next to each other.
review-surface-conflict-in-progress-split = 尚未合併：左側是我方版本，右側是對方版本。

# The conflict view's line during a merge or rebase, with one side above the other.
review-surface-conflict-in-progress = 尚未合併：我方版本在前，對方版本在後。

# The conflict view's line for a branch that would conflict with its base, sides next to each other.
review-surface-conflict-against-base-split = 會與基底分支衝突：左側是此分支，右側是基底分支。

# The conflict view's line for a branch that would conflict with its base, one side above the other.
review-surface-conflict-against-base = 會與基底分支衝突：此分支在前，基底分支在後。
