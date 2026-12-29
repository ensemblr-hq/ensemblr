## The right panel's words: its tabs, All files, Changes and Go to File.

# The source menu's first two items.
review-panel-all-changes = 所有变更

# The uncommitted changes, as the source menu names them.
review-panel-uncommitted = 未提交的变更

# The source menu's group of commits.
review-panel-commits = 提交

# The uncommitted changes, on the strip's chip that leaves them.
review-panel-uncommitted-short = 未提交

# The source menu's button.
review-panel-choose-source = 选择要显示的变更

# The chip that goes back to All changes.
review-panel-show-all = 显示所有变更

# The grouping toggle, while the list is flat.
review-panel-group-by-folder = 按文件夹分组

# The grouping toggle, while the list is by folder.
review-panel-show-as-list = 以列表显示

# The Agents tab's toggle, while closed agents are hidden.
review-panel-show-closed-agents = 显示已关闭的智能体

# The Agents tab's toggle, while closed agents show.
review-panel-hide-closed-agents = 隐藏已关闭的智能体

# The same toggle beside the count of closed agents: hides them.
review-panel-hide = 隐藏

# The same toggle beside the count of closed agents: shows them.
review-panel-show = 显示

# How many of the Workspace's agents are closed.
review-panel-closed-agents = { $count ->
    [0] 没有已关闭的智能体
   *[other] { $count } 个已关闭的智能体
}

# What the banner offers.
review-panel-operation-next = 请解决冲突后继续，或让智能体处理。

# The list is on its way.
review-panel-loading = 正在读取变更…

# A large folder: it doesn't open by itself.
review-panel-large = 文件夹较大，打开后可查看内容。

# The worktree's first page is on its way.
review-panel-listing = 正在列出文件…

# An open folder that holds nothing.
review-panel-empty-folder = 此文件夹为空。

# An empty worktree.
review-panel-empty-worktree = 此工作树为空。

# Go to File's field.
review-panel-search-placeholder = 转到文件

# All files' tool, which opens Go to File.
review-panel-go-to-file = 转到文件

# Nothing matched.
review-panel-no-match = 没有匹配的文件。

# The index is still being built.
review-panel-indexing = 仍在为工作树建立索引，稍后可能会有更多匹配结果。

# The panel with nothing to show: no Workspace.
review-panel-no-workspace = 请选择一个工作区来审查其变更。

# A row's Viewed toggle on a file already viewed: what clicking it does.
review-panel-mark-not-viewed = 标为未查看

# A row's Viewed toggle on a file not yet viewed: what clicking it does.
review-panel-mark-viewed = 标为已查看

# The heading over the conflicted files.
review-panel-group-conflicts = 冲突

# The heading over the changed files.
review-panel-group-changes = 变更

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
review-panel-status-added = 已添加

# A file's status in words: not tracked by git yet.
review-panel-status-untracked = 未跟踪

# A file's status in words: modified.
review-panel-status-modified = 已修改

# A file's status in words: deleted.
review-panel-status-deleted = 已删除

# A file's status in words: renamed.
review-panel-status-renamed = 已重命名

# A file's status in words: in conflict.
review-panel-status-conflicted = 有冲突

# A Changes row's accessible name. $name is the file, $status its status in words.
review-panel-file-label = { $name }，{ $status }

# The banner shown when a merge stopped on conflicts.
review-panel-operation-merge = 合并因冲突而停止。

# The banner shown when a rebase stopped on conflicts.
review-panel-operation-rebase = 变基因冲突而停止。

# The banner shown when a cherry-pick stopped on conflicts.
review-panel-operation-cherry-pick = 拣选提交因冲突而停止。

# The banner shown when a revert stopped on conflicts.
review-panel-operation-revert = 还原因冲突而停止。

# Why the Changes list isn't the whole of what was asked: there is no base branch.
review-panel-degraded-no-base = 基准分支未知，当前仅显示未提交的变更。

# Why the Changes list isn't the whole of what was asked: the repository couldn't be read.
review-panel-degraded-unreadable = Ensemblr 无法读取仓库，当前显示上次读取的列表。

# The title of the empty state when the source shown has no changes.
review-panel-no-changes-title = 暂无变更

# The line under that title.
review-panel-no-changes-line = 修改后会在此显示。

# The title of the empty state when there are no uncommitted changes.
review-panel-nothing-uncommitted-title = 没有未提交的变更

# The line under that title.
review-panel-nothing-uncommitted-line = 所有变更均已提交。

# A folder's unlisted rest. $count is how many entries are not shown.
review-panel-more = 还有 { $count } 项

# What Go to File's keys do. $open and $attach are key chords such as ↵ and ⌘↵.
review-panel-search-hint = { $open } 打开 · { $attach } 添加到聊天
