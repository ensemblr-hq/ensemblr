## Child worktrees' words (phase 21, ADR 0205, 0206, 0208): what the mark in.

# A button's label: throws the child away, keeping a snapshot.
child-worktrees-discard = 丢弃

# A row menu's item: merges the row's worktree back into the root.
child-worktrees-row-merge = 合并回根工作树

# A row menu's item: throws the row's worktree away, after asking.
child-worktrees-row-discard = 丢弃工作树…

# A row menu's item: a terminal in the row's worktree.
child-worktrees-row-terminal = 在此打开终端

# A row menu's item: shows the row's worktree folder.
child-worktrees-row-reveal = 显示文件夹

# Why a row menu's terminal can't open: the daemon hasn't said where the
# worktree is.
child-worktrees-no-folder = 此工作树的文件夹尚未确定

# Why a row menu's Reveal can't run: the folder is on another computer.
child-worktrees-folder-elsewhere = 此工作树的文件夹在另一台计算机上

# A mark's tooltip, its state line: the child that is cut and idle.
child-worktrees-mark-idle = 这里没有运行中的会话，也没有领先于根工作树的提交

# A mark's state line: a Session works in the child.
child-worktrees-mark-working = 有智能体在此工作

# A mark's state line: commits wait to merge, nothing runs.
child-worktrees-mark-ready = 可以合并

# A mark's state line: the last merge back was refused for conflicts.
child-worktrees-mark-conflicts = 上次合并回根工作树时发生冲突

# A mark's state line: merged back into the root.
child-worktrees-mark-merged = 已合并回根工作树

# A mark's state line: discarded.
child-worktrees-mark-discarded = 已丢弃

# The confirm before a discard: what happens to the work.
child-worktrees-discard-body = 此操作会关闭其中的会话并移除工作树。工作内容会以快照引用保留在 Git 中。Git 忽略的文件不在其中，会被删除。

# The new chat's dialog: its title.
child-worktrees-new-chat-title = 在子工作树中开始新聊天

# The new chat's dialog: its name field's note.
child-worktrees-new-chat-note = 工作树的名称。其分支从根工作树的当前提交创建。

# The new chat's dialog: its button.
child-worktrees-new-chat-ok = 创建并聊天

# The merge picker's title.
child-worktrees-merge-title = 合并工作树

# The discard picker's title.
child-worktrees-discard-pick-title = 丢弃工作树

# The terminal picker's title.
child-worktrees-terminal-pick-title = 在工作树中打开终端

# The reveal picker's title.
child-worktrees-reveal-pick-title = 显示工作树文件夹

# The pickers' note when the Workspace has no live child.
child-worktrees-no-children = 此工作区没有子工作树。

# The worktree picker's tooltip, on All files and Changes.
child-worktrees-picker-tip = 选择要显示其文件和更改的工作树

# The worktree picker's entry and label for the root worktree.
child-worktrees-picker-root = 根工作树

# The confirm before a discard: its title. $name is the Child worktree's name.
child-worktrees-discard-title = 丢弃 { $name }？

# The confirm before a Merge Back: its title. $name is the Child worktree's name.
child-worktrees-merge-confirm-title = 将 { $name } 合并回根工作树？

# The confirm before a Merge Back: what is deleted and what stays.
child-worktrees-merge-confirm-body = 合并后，Ensemblr 会移除子工作树。其中被 Git 忽略的文件（例如 .env）会被删除。.context 会保留在工作区中。

# A mark's drift, one part: commits the child is ahead of the root. Parts are joined with ' · '.
child-worktrees-drift-ahead = 领先 { $count } 个提交

# A mark's drift, one part: commits the child is behind the root.
child-worktrees-drift-behind = 落后 { $count } 个提交

# A mark's drift when the child and the root are level.
child-worktrees-drift-level = 与根工作树一致

# A mark's uncommitted files. $count is how many.
child-worktrees-uncommitted = { $count } 个未提交的文件

# The line after a refusal's file list when it was cut. $count is how many files the list leaves out.
child-worktrees-more-line = 另有 { $count } 项

# Why merging back was refused: git is too old.
child-worktrees-refusal-git-too-old = 合并回根工作树需要 Git 2.38 或更新版本。本机的 Git 版本过旧。

# Why merging back was refused: the root worktree has no branch checked out.
child-worktrees-refusal-root-detached = 根工作树未检出任何分支。请先在其中检出一个分支，再合并。

# Why merging back was refused: agents still work in the child. $count is how many.
child-worktrees-refusal-child-busy = 此工作树仍有 { $count } 个智能体正在工作。请先停止它们，再合并。

# Why merging back was refused: the child has uncommitted changes. A file list follows.
child-worktrees-refusal-child-dirty = 此工作树有未提交的变更。请先提交或丢弃这些变更，再合并。

# Why merging back was refused: the child has no new commits.
child-worktrees-refusal-nothing-to-merge = 没有可合并的内容：此工作树没有根工作树尚未包含的提交。

# Why merging back was refused: it would conflict. A file list follows.
child-worktrees-refusal-conflicts = 合并会发生冲突，未进行更改。双方均修改了以下文件。

# Why merging back was refused: the root worktree has uncommitted changes. A file list follows.
child-worktrees-refusal-root-dirty = 根工作树有未提交的变更。请先提交或丢弃这些变更，再合并。

# Why merging back was refused: the child is already merged or discarded.
child-worktrees-refusal-not-live = 此工作树已合并或丢弃。

# What a cut says when the root's uncommitted files stayed behind. $count is how many.
child-worktrees-cut-without = 工作树从最新提交创建。{ $count } 个未提交的文件仍在根工作树中。

# A toast: the worktree couldn't be cut. $message is the daemon's reason.
child-worktrees-failure-cut-refused = 无法创建工作树：{ $message }

# A toast: the worktree no longer exists.
child-worktrees-failure-not-found = 该工作树已不存在。
