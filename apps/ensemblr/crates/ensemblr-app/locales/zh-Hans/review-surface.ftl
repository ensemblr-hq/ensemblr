## The code surface's words: its toolbar, its notices, a gap's buttons.

# The toolbar's toggles.
review-surface-unified = 统一

# Side by side.
review-surface-split = 并排

# Why split is off.
review-surface-split-narrow = 并排显示至少需要 900 px 宽度。请加宽窗口或关闭一个面板。

# The wrap toggle's tooltip: long lines wrap.
review-surface-wrap = 自动换行

# The hidden characters toggle's tooltip.
review-surface-hidden = 显示隐藏字符

# The whole file toggle's tooltip: the whole file around the changes.
review-surface-whole = 显示整个文件

# The file is viewed.
review-surface-viewed = 已查看

# The menu that holds wrap, hidden characters and whole file on a narrow
# surface.
review-surface-view = 视图

# Its items, in Title Case as menu items are.
review-surface-menu-wrap = 自动换行

# Hidden characters, in the View menu.
review-surface-menu-hidden = 显示隐藏字符

# The whole file, in the View menu.
review-surface-menu-whole = 显示整个文件

# A Markdown file's source.
review-surface-source = 源码

# A Markdown file's preview.
review-surface-preview = 预览

# A file outside the worktree: read-only.
review-surface-outside = 工作区外

# A gap's buttons.
# Same as English.
review-surface-gap-up = ↑ 20

# From its bottom.
# Same as English.
review-surface-gap-down = ↓ 20

# The document is on its way.
review-surface-loading = 正在打开…

# Nothing changed in it.
review-surface-no-diff = 此文件没有变更。

# A picture whose file couldn't be read from its Machine.
review-surface-picture-unfetched = 无法载入这张图片。

# An empty file.
review-surface-empty-file = 此文件为空。

# The composer.
review-surface-composer-placeholder = 输入评论

# Its send button.
review-surface-post = 发表评论

# Its cancel button.
review-surface-cancel = 取消

# While it sends.
review-surface-posting = 正在发布…

# A comment on the whole file.
review-surface-on-file = 针对整个文件

# A thread's actions.
review-surface-resolve = 解决

# Open it again.
review-surface-reopen = 重新打开

# Answer it.
review-surface-reply = 回复

# The reply field, empty.
review-surface-reply-placeholder = 输入回复…

# To the chat.
review-surface-to-chat = 添加到聊天

# The file's diff, from a thread.
review-surface-open-diff = 打开差异

# Gone.
review-surface-delete = 删除
# A thread's action: open it on its forge. $forge is github, gitlab or other.
review-surface-on-forge = 在 { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] 代码托管平台
} 上打开

# The row menu's copy items.
review-surface-copy-line = 复制此行

# The whole hunk.
review-surface-copy-hunk = 复制变更块

# A comment on the line.
review-surface-comment-here = 评论此行

# Its one action.
review-surface-ask-agent = 请智能体解决

# A dialog that couldn't load: asks again.
review-surface-try-again = 重试

# A notice: a side is over the display limit. $lines is the side's line count, already formatted with separators.
review-surface-truncated = 仅显示 { $lines } 行中的前 20,000 行，其余内容过大，无法在此显示。

# A binary file's line. $old and $new are the sizes before and after, such as 14.2 KB.
review-surface-binary-changed = 二进制文件：变更前 { $old }，变更后 { $new }。

# A binary file's line when it is new. $size is its size.
review-surface-binary-added = 二进制文件，大小为 { $size }。

# A binary file's line when it was deleted. $size is its former size.
review-surface-binary-deleted = 二进制文件已删除，原大小为 { $size }。

# A binary file's line with no sizes.
review-surface-binary = 二进制文件。

# A gap's button when one line is hidden.
review-surface-gap-all-one = 显示 1 行隐藏内容

# A gap's button for all of its hidden lines. $lines is the count, formatted with separators.
review-surface-gap-all = 显示 { $lines } 行隐藏内容

# The reply dialog's title when the user answers their own comment.
review-surface-reply-to-you = 回复你的评论

# The reply dialog's title. $author is whoever wrote the comment, such as @mkovacs.
review-surface-reply-to = 回复 { $author }

# A resolved thread, collapsed. $by is who resolved it.
review-surface-resolved-by = 由 { $by } 解决

# The conflict view's line during a merge or rebase, with the sides next to each other.
review-surface-conflict-in-progress-split = 尚未合并：左侧为我方，右侧为对方。

# The conflict view's line during a merge or rebase, with one side above the other.
review-surface-conflict-in-progress = 尚未合并：先显示我方，再显示对方。

# The conflict view's line for a branch that would conflict with its base, sides next to each other.
review-surface-conflict-against-base-split = 将与基准分支冲突：左侧为此分支，右侧为基准分支。

# The conflict view's line for a branch that would conflict with its base, one side above the other.
review-surface-conflict-against-base = 将与基准分支冲突：先显示此分支，再显示基准分支。
