## The merge and discard dialogs, and what a merge did.

# The summary's labels.
review-dialogs-checks = 检查

# Unresolved comments.
review-dialogs-comments = 评论

# Open todos.
review-dialogs-todos = 待办项

# What follows.
review-dialogs-after = 合并后

# The branches.
review-dialogs-branch = 分支

# Deleting a comment.
review-dialogs-delete-comment-title = 删除这条评论？

# What goes with it.
review-dialogs-delete-comment-body = 回复也会一并删除。此操作无法撤销。

# How.
review-dialogs-method = 合并方式
# The merge dialog's Method row on GitLab: the project's merge method, which no per-merge choice changes. $method is merge-commit, semi-linear (a merge commit, only after a rebase) or fast-forward.
review-dialogs-gitlab-method = { $method ->
    [merge-commit] 合并提交
    [semi-linear] 合并提交，先变基
   *[fast-forward] 快进合并
}
# The merge dialog's squash toggle (GitLab): squash the commits into one.
review-dialogs-squash = 压缩提交
# Beside the squash toggle when the project's settings make it always squash.
review-dialogs-squash-always = 此仓库始终压缩提交。
# Beside the squash toggle when the project's settings never allow a squash.
review-dialogs-squash-never = 此仓库不压缩提交。

# The card's step.
review-dialogs-card-done = 卡片将移到「已完成」。

# The override, with its warning.
review-dialogs-override = 仍然合并（GitHub 可能仍会拒绝）

# Merge.
review-dialogs-merge = 合并

# While it merges.
review-dialogs-merging = 正在合并…

# The discard confirm while the discard runs.
review-dialogs-discarding = 正在丢弃…

# The summary is on its way. $forge is github, gitlab or other.
review-dialogs-preparing = 正在向 { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] 代码托管平台
} 查询合并结果…

# The discard dialog's title once it couldn't ask: the daemon is gone.
review-dialogs-discard-failed = 无法丢弃变更

# The discard dialog's button while it asks for the counts; keep it short.
review-dialogs-discard = 丢弃

# The merge dialog's title once its summary couldn't be made.
review-dialogs-merge-failed = 无法准备合并

# The same, leading the reason under Merge… in Checks.
review-dialogs-merge-failed-line = 无法准备合并。

# The files changed between the preview and the confirm.
review-dialogs-stale = 文件在此窗口打开后发生了变化。请查看现在会丢弃哪些内容。

# The merge dialog's title. $number is the pull request's number, $forge is github, gitlab or other.
review-dialogs-merge-title = { $forge ->
    [gitlab] 合并 MR !{ $number }
   *[other] 合并拉取请求 #{ $number }
}

# A merge method in the dialog: squash the commits into one.
review-dialogs-method-squash = 压缩提交

# A merge method in the dialog: a merge commit.
review-dialogs-method-merge = 合并提交

# A merge method in the dialog: rebase.
review-dialogs-method-rebase = 变基

# The merge summary's Comments row when no comment is unresolved.
review-dialogs-comments-none = 全部已解决

# The merge summary's Comments row. $count is the number of unresolved comments.
review-dialogs-comments-count = { $count } 项未解决

# The merge summary's Todos row when every todo is done.
review-dialogs-todos-none = 全部已完成

# The merge summary's Todos row. $count is the number of open todos.
review-dialogs-todos-count = { $count } 项未完成

# Why a pull request can't merge: it is a draft.
review-dialogs-blocker-draft = 当前为草稿，请先标为可供审查。

# Why a pull request can't merge: checks fail. $names is a comma-separated list of check names.
review-dialogs-blocker-checks-failing = 失败的检查：{ $names }。

# Why a pull request can't merge: checks are still running. $count is how many.
review-dialogs-blocker-checks-pending = { $count } 项检查仍在运行。

# Why a pull request can't merge: it conflicts with its base. $forge is github, gitlab or other.
review-dialogs-blocker-conflicts = { $forge ->
    [gitlab] 与目标分支冲突，GitLab 无法合并。
    [github] 与基准分支冲突，GitHub 无法合并。
   *[other] 与基准分支冲突，代码托管平台无法合并。
}

# Why a pull request can't merge: it isn't open.
review-dialogs-blocker-not-open = 拉取请求未处于打开状态。

# A line in the merge summary: the issue the pull request closes. $url is the issue's address.
review-dialogs-closes = 将关闭 { $url }。

# A line in the merge summary: further issues the merge also closes. $names is a comma-separated list of issue keys.
review-dialogs-closing-closes = 还将关闭 { $names }。

# A sentence in the post-merge toast: the further issues that were closed. $names is a comma-separated list of issue keys.
review-dialogs-closing-closed = 同时关闭了 { $names }。

# The merge summary and toast: further issues that were completed or canceled already. $names is a comma-separated list.
review-dialogs-closing-already-done = 此前已完成：{ $names }。

# The merge summary and toast: further issues left open because the repository's Issue links don't take them. $names is a comma-separated list.
review-dialogs-closing-out-of-scope = 不在此仓库在“{ settings-pane-issues }”中选定的范围内，保持打开：{ $names }。

# The merge summary and toast: further issues past the limit. $limit is the limit, $names a comma-separated list.
review-dialogs-closing-over-limit = 超出 { $limit } 个事项的上限，保持打开：{ $names }。

# The merge summary and toast: keys more than one connected account knows. $names is a comma-separated list.
review-dialogs-closing-ambiguous = 多个已连接账户中都有，保持打开：{ $names }。

# The merge summary and toast: keys or pages no connected account knows. $names is a comma-separated list.
review-dialogs-closing-not-found = 在已连接账户中找不到：{ $names }。

# The merge summary: further issues that couldn't be checked before the merge. $names is a comma-separated list, $reason says why.
review-dialogs-closing-unread = 无法核查，保持打开：{ $names }。{ $reason ->
    [not-connected] 没有唯一匹配的已连接账户。
    [sign-in] 请重新登录跟踪工具账户。
    [refused] 跟踪工具拒绝了访问。
    [rate-limited] 跟踪工具正在限制请求。
    [unreachable] 无法连接到跟踪工具。
    [rejected] 跟踪工具未接受更改。
    [no-done-state] 没有可移入的完成状态。
    [timed-out] 已超时。
   *[other] 详情见 Ensemblr 日志。
}

# A sentence in the post-merge toast: further issues that couldn't be closed. $names is a comma-separated list, $reason says why.
review-dialogs-closing-failed = 无法关闭：{ $names }。{ $reason ->
    [not-connected] 没有唯一匹配的已连接账户。
    [sign-in] 请重新登录跟踪工具账户。
    [refused] 跟踪工具拒绝了访问。
    [rate-limited] 跟踪工具正在限制请求。
    [unreachable] 无法连接到跟踪工具。
    [rejected] 跟踪工具未接受更改。
    [no-done-state] 没有可移入的完成状态。
    [timed-out] 已超时。
   *[other] 详情见 Ensemblr 日志。
}

# The merge summary and toast: how many further issues past the named ones stay open. $count is the number.
review-dialogs-closing-unnamed = { $count ->
   *[other] 另有 { $count } 个事项保持打开。
}

# The merge summary on the local base branch: it will be fast-forwarded. $base is the branch name.
review-dialogs-base-fast-forward = 本地 { $base } 将快进。

# The merge summary on the local base branch: already up to date. $base is the branch name.
review-dialogs-base-up-to-date = 本地 { $base } 已是最新状态。

# The merge summary on the local base branch: it has its own commits. $base is the branch name.
review-dialogs-base-diverged = 本地 { $base } 有独立提交，将保留原样。

# The merge summary on the local base branch: checked out in another worktree. $base is the branch name.
review-dialogs-base-checked-out-elsewhere = 本地 { $base } 已在另一工作树中检出，将保留原样。

# The merge summary on the local base branch: the setting is off. $base is the branch name.
review-dialogs-base-disabled = 按当前设置保留本地 { $base }。

# The merge summary on the local base branch: it has no upstream. $base is the branch name.
review-dialogs-base-no-upstream = 本地 { $base } 没有可跟踪的上游分支。

# The merge summary on the local base branch: not known until the merge. $base is the branch name.
review-dialogs-base-unknown = 合并后才能确定本地 { $base } 是否可更新。

# The merge dialog's line, and a toast sentence: the Workspace is archived.
review-dialogs-archive-yes = 工作区将归档。

# The merge dialog's line: the Workspace stays open.
review-dialogs-archive-no = 工作区保持打开。

# A toast: the pull request joined the merge queue. $number is its number, $forge is github, gitlab or other: GitLab calls it a merge train.
review-dialogs-merged-queued = { $forge ->
    [gitlab] 合并请求 !{ $number } 已加入合并列车。其余操作将在合并后执行。
   *[other] 拉取请求 #{ $number } 已加入合并队列。其余操作将在合并后执行。
}

# The first sentence of the toast after a merge. $number is the pull request's number, $forge is github, gitlab or other. Later sentences are appended after a space.
review-dialogs-merged = { $forge ->
    [gitlab] 已合并 !{ $number }。
   *[other] 已合并 #{ $number }。
}

# A sentence in the post-merge toast: the linked issue was closed.
review-dialogs-issue-closed = 关联事项已关闭。

# A sentence in the post-merge toast: the linked issue was already done.
review-dialogs-issue-already-done = 关联事项此前已完成。

# A sentence in the post-merge toast: the issue stayed open, with no reason on record (an old merge).
review-dialogs-issue-deferred = 关联事项仍处于打开状态。

# A sentence in the post-merge toast: the Linear issue stayed open because its account isn't connected.
review-dialogs-issue-unconnected-linear = 关联的 Linear 事项仍处于打开状态：没有为它连接 Linear 账户。

# A sentence in the post-merge toast: the Kaneo issue stayed open because no account, or more than one, matches it.
review-dialogs-issue-unconnected-kaneo = 关联的 Kaneo 事项仍处于打开状态：没有唯一匹配的已连接 Kaneo 账户。

# A sentence in the post-merge toast: the issue couldn't be closed.
review-dialogs-issue-failed = 无法关闭关联事项，详情见 Ensemblr 日志。

# A sentence in the post-merge toast: the local base was fast-forwarded.
review-dialogs-local-base-fast-forwarded = 本地基准分支已快进。

# A sentence in the post-merge toast: the local base has its own commits.
review-dialogs-local-base-diverged = 本地基准分支有独立提交，已保留原样。

# A sentence in the post-merge toast: the base's checkout has changes.
review-dialogs-local-base-blocked = 本地基准分支无法快进，因为检出的工作树中有变更。

# A sentence in the post-merge toast: the base is checked out elsewhere.
review-dialogs-local-base-elsewhere = 本地基准分支已在其他工作树中检出，已保留原样。

# A sentence in the post-merge toast: the base couldn't be updated.
review-dialogs-local-base-unavailable = 无法更新本地基准分支，详情见 Ensemblr 日志。

# A sentence in the post-merge toast: the base has no upstream.
review-dialogs-local-base-no-upstream = 本地基准分支没有可跟踪的上游分支。

# The discard dialog's title for every uncommitted change.
review-dialogs-discard-title-all = 丢弃所有未提交的变更？

# The discard dialog's title for one file. $file is its path.
review-dialogs-discard-title-file = 丢弃对 { $file } 的变更？

# The discard dialog's body when there is nothing to discard.
review-dialogs-discard-body-nothing = 没有可丢弃的内容。

# The discard dialog's body: tracked files go back to the last commit. $count is how many.
review-dialogs-discard-body-tracked = 将 { $count } 个文件恢复到上次提交的版本。此操作无法撤销。

# The discard dialog's body: untracked files are deleted. $count is how many.
review-dialogs-discard-body-untracked = 将删除 { $count } 个 Git 未跟踪的文件。此操作无法撤销。

# The discard dialog's body: tracked files revert, untracked ones are deleted. $tracked and $untracked are the counts.
review-dialogs-discard-body-both = 将 { $tracked } 个文件恢复到上次提交的版本，并删除 { $untracked } 个 Git 未跟踪的文件。此操作无法撤销。

# The agents that work in the Workspace while a discard is asked. $count is how many.
review-dialogs-running = 有 { $count } 个智能体正在此工作区中工作，可能再次写入文件。

# The discard dialog's confirm button. $count is the number of files.
review-dialogs-discard-button = 丢弃 { $count } 个文件的变更
