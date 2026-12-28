## The merge and discard dialogs, and what a merge did.

# The summary's labels.
review-dialogs-checks = 檢查

# Unresolved comments.
review-dialogs-comments = 留言

# Open todos.
review-dialogs-todos = 待辦事項

# What follows.
review-dialogs-after = 合併後

# The branches.
review-dialogs-branch = 分支

# Deleting a comment.
review-dialogs-delete-comment-title = 要刪除此留言嗎？

# What goes with it.
review-dialogs-delete-comment-body = 回覆也會一併刪除。此動作無法復原。

# How.
review-dialogs-method = 方式
# The merge dialog's Method row on GitLab: the project's merge method, which no per-merge choice changes. $method is merge-commit, semi-linear (a merge commit, only after a rebase) or fast-forward.
review-dialogs-gitlab-method = { $method ->
    [merge-commit] 合併提交
    [semi-linear] 合併提交，先重定基底
   *[fast-forward] 快轉合併
}
# The merge dialog's squash toggle (GitLab): squash the commits into one.
review-dialogs-squash = 壓縮提交
# Beside the squash toggle when the project's settings make it always squash.
review-dialogs-squash-always = 此儲存庫一律壓縮提交。
# Beside the squash toggle when the project's settings never allow a squash.
review-dialogs-squash-never = 此儲存庫不壓縮提交。

# The card's step.
review-dialogs-card-done = 卡片會移至「已完成」。

# The override, with its warning.
review-dialogs-override = 仍要合併，GitHub 可能會拒絕

# Merge.
review-dialogs-merge = 合併

# While it merges.
review-dialogs-merging = 正在合併…

# The discard confirm while the discard runs.
review-dialogs-discarding = 正在捨棄…

# The summary is on its way. $forge is github, gitlab or other.
review-dialogs-preparing = 正在向 { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] 代管平台
} 確認合併結果…

# The discard dialog's title once it couldn't ask: the daemon is gone.
review-dialogs-discard-failed = 無法捨棄變更

# The discard dialog's button while it asks for the counts; keep it short.
review-dialogs-discard = 捨棄

# The merge dialog's title once its summary couldn't be made.
review-dialogs-merge-failed = 無法準備合併

# The same, leading the reason under Merge… in Checks.
review-dialogs-merge-failed-line = 無法準備合併。

# The files changed between the preview and the confirm.
review-dialogs-stale = 開啟後檔案有變動。以下是現在捨棄變更的結果。

# The merge dialog's title. $number is the pull request's number, $forge is github, gitlab or other.
review-dialogs-merge-title = { $forge ->
    [gitlab] 合併 MR !{ $number }
   *[other] 合併拉取請求 #{ $number }
}

# A merge method in the dialog: squash the commits into one.
review-dialogs-method-squash = 壓縮提交

# A merge method in the dialog: a merge commit.
review-dialogs-method-merge = 建立合併提交

# A merge method in the dialog: rebase.
review-dialogs-method-rebase = 重定基底

# The merge summary's Comments row when no comment is unresolved.
review-dialogs-comments-none = 沒有未解決的留言

# The merge summary's Comments row. $count is the number of unresolved comments.
review-dialogs-comments-count = { $count } 項未解決

# The merge summary's Todos row when every todo is done.
review-dialogs-todos-none = 全部完成

# The merge summary's Todos row. $count is the number of open todos.
review-dialogs-todos-count = { $count } 項未完成

# Why a pull request can't merge: it is a draft.
review-dialogs-blocker-draft = 這是草稿。請先標記為可供審查。

# Why a pull request can't merge: checks fail. $names is a comma-separated list of check names.
review-dialogs-blocker-checks-failing = 失敗：{ $names }。

# Why a pull request can't merge: checks are still running. $count is how many.
review-dialogs-blocker-checks-pending = 仍有 { $count } 項檢查在執行。

# Why a pull request can't merge: it conflicts with its base. $forge is github, gitlab or other.
review-dialogs-blocker-conflicts = { $forge ->
    [gitlab] 與目標分支衝突，GitLab 不會合併。
    [github] 與基底分支衝突，GitHub 不會合併。
   *[other] 與基底分支衝突，代管平台不會合併。
}

# Why a pull request can't merge: it isn't open.
review-dialogs-blocker-not-open = 拉取請求未開啟。

# A line in the merge summary: the issue the pull request closes. $url is the issue's address.
review-dialogs-closes = 會關閉 { $url }。

# A line in the merge summary: further issues the merge also closes. $names is a comma-separated list of issue keys.
review-dialogs-closing-closes = 也會關閉 { $names }。

# A sentence in the post-merge toast: the further issues that were closed. $names is a comma-separated list of issue keys.
review-dialogs-closing-closed = 同時關閉了 { $names }。

# The merge summary and toast: further issues that were completed or canceled already. $names is a comma-separated list.
review-dialogs-closing-already-done = 先前已完成：{ $names }。

# The merge summary and toast: further issues left open because the repository's Issue links don't take them. $names is a comma-separated list.
review-dialogs-closing-out-of-scope = 不在此儲存庫於「{ settings-pane-issues }」中選定的範圍內，維持開啟：{ $names }。

# The merge summary and toast: further issues past the limit. $limit is the limit, $names a comma-separated list.
review-dialogs-closing-over-limit = 超出 { $limit } 個議題的上限，維持開啟：{ $names }。

# The merge summary and toast: keys more than one connected account knows. $names is a comma-separated list.
review-dialogs-closing-ambiguous = 多個已連線帳號中都有，維持開啟：{ $names }。

# The merge summary and toast: keys or pages no connected account knows. $names is a comma-separated list.
review-dialogs-closing-not-found = 在已連線帳號中找不到：{ $names }。

# The merge summary: further issues that couldn't be checked before the merge. $names is a comma-separated list, $reason says why.
review-dialogs-closing-unread = 無法查核，維持開啟：{ $names }。{ $reason ->
    [not-connected] 沒有唯一符合的已連線帳號。
    [sign-in] 請重新登入追蹤工具帳戶。
    [refused] 追蹤工具拒絕存取。
    [rate-limited] 追蹤工具正在限制要求。
    [unreachable] 無法連線至追蹤工具。
    [rejected] 追蹤工具未接受變更。
    [no-done-state] 沒有可移入的完成狀態。
    [timed-out] 已逾時。
   *[other] 請查看 Ensemblr 的記錄。
}

# A sentence in the post-merge toast: further issues that couldn't be closed. $names is a comma-separated list, $reason says why.
review-dialogs-closing-failed = 無法關閉：{ $names }。{ $reason ->
    [not-connected] 沒有唯一符合的已連線帳號。
    [sign-in] 請重新登入追蹤工具帳戶。
    [refused] 追蹤工具拒絕存取。
    [rate-limited] 追蹤工具正在限制要求。
    [unreachable] 無法連線至追蹤工具。
    [rejected] 追蹤工具未接受變更。
    [no-done-state] 沒有可移入的完成狀態。
    [timed-out] 已逾時。
   *[other] 請查看 Ensemblr 的記錄。
}

# The merge summary and toast: how many further issues past the named ones stay open. $count is the number.
review-dialogs-closing-unnamed = { $count ->
   *[other] 另有 { $count } 個議題維持開啟。
}

# The merge summary on the local base branch: it will be fast-forwarded. $base is the branch name.
review-dialogs-base-fast-forward = 本機 { $base } 將快轉。

# The merge summary on the local base branch: already up to date. $base is the branch name.
review-dialogs-base-up-to-date = 本機 { $base } 已是最新版本。

# The merge summary on the local base branch: it has its own commits. $base is the branch name.
review-dialogs-base-diverged = 本機 { $base } 有獨立提交，會維持原狀。

# The merge summary on the local base branch: checked out in another worktree. $base is the branch name.
review-dialogs-base-checked-out-elsewhere = 本機 { $base } 已在其他工作樹取出，會維持原狀。

# The merge summary on the local base branch: the setting is off. $base is the branch name.
review-dialogs-base-disabled = 依設定維持本機 { $base } 原狀。

# The merge summary on the local base branch: it has no upstream. $base is the branch name.
review-dialogs-base-no-upstream = 本機 { $base } 沒有上游分支可追蹤。

# The merge summary on the local base branch: not known until the merge. $base is the branch name.
review-dialogs-base-unknown = 合併後將顯示本機 { $base } 能否跟進上游。

# The merge dialog's line, and a toast sentence: the Workspace is archived.
review-dialogs-archive-yes = 工作區會封存。

# The merge dialog's line: the Workspace stays open.
review-dialogs-archive-no = 工作區會保持開啟。

# A toast: the pull request joined the merge queue. $number is its number, $forge is github, gitlab or other: GitLab calls it a merge train.
review-dialogs-merged-queued = { $forge ->
    [gitlab] 合併請求 !{ $number } 已加入合併列車。其餘動作會在合併後進行。
   *[other] 拉取請求 #{ $number } 已加入合併佇列。其餘動作會在合併後進行。
}

# The first sentence of the toast after a merge. $number is the pull request's number, $forge is github, gitlab or other. Later sentences are appended after a space.
review-dialogs-merged = { $forge ->
    [gitlab] 已合併 !{ $number }。
   *[other] 已合併 #{ $number }。
}

# A sentence in the post-merge toast: the linked issue was closed.
review-dialogs-issue-closed = 相關議題已關閉。

# A sentence in the post-merge toast: the linked issue was already done.
review-dialogs-issue-already-done = 相關議題已完成。

# A sentence in the post-merge toast: the issue stayed open, with no reason on record (an old merge).
review-dialogs-issue-deferred = 相關議題仍維持開啟。

# A sentence in the post-merge toast: the Linear issue stayed open because its account isn't connected.
review-dialogs-issue-unconnected-linear = 相關的 Linear 議題仍維持開啟：沒有為它連線的 Linear 帳號。

# A sentence in the post-merge toast: the Kaneo issue stayed open because no account, or more than one, matches it.
review-dialogs-issue-unconnected-kaneo = 相關的 Kaneo 議題仍維持開啟：沒有唯一符合的已連線 Kaneo 帳號。

# A sentence in the post-merge toast: the issue couldn't be closed.
review-dialogs-issue-failed = 無法關閉相關議題。請查看 Ensemblr 的記錄。

# A sentence in the post-merge toast: the local base was fast-forwarded.
review-dialogs-local-base-fast-forwarded = 本機基底分支已快轉。

# A sentence in the post-merge toast: the local base has its own commits.
review-dialogs-local-base-diverged = 本機基底分支有獨立提交，因此維持原狀。

# A sentence in the post-merge toast: the base's checkout has changes.
review-dialogs-local-base-blocked = 本機基底分支的工作目錄有變更，無法快轉。

# A sentence in the post-merge toast: the base is checked out elsewhere.
review-dialogs-local-base-elsewhere = 本機基底分支已在其他位置取出，因此維持原狀。

# A sentence in the post-merge toast: the base couldn't be updated.
review-dialogs-local-base-unavailable = 無法更新本機基底分支。請查看 Ensemblr 的記錄。

# A sentence in the post-merge toast: the base has no upstream.
review-dialogs-local-base-no-upstream = 本機基底分支沒有上游可追蹤。

# The discard dialog's title for every uncommitted change.
review-dialogs-discard-title-all = 要捨棄所有未提交的變更嗎？

# The discard dialog's title for one file. $file is its path.
review-dialogs-discard-title-file = 要捨棄 { $file } 的變更嗎？

# The discard dialog's body when there is nothing to discard.
review-dialogs-discard-body-nothing = 沒有可捨棄的變更。

# The discard dialog's body: tracked files go back to the last commit. $count is how many.
review-dialogs-discard-body-tracked = 將 { $count } 個檔案還原到上次提交的版本。此動作無法復原。

# The discard dialog's body: untracked files are deleted. $count is how many.
review-dialogs-discard-body-untracked = 刪除 { $count } 個未受 git 追蹤的檔案。此動作無法復原。

# The discard dialog's body: tracked files revert, untracked ones are deleted. $tracked and $untracked are the counts.
review-dialogs-discard-body-both = 將 { $tracked } 個檔案還原到上次提交的版本，並刪除 { $untracked } 個未受 git 追蹤的檔案。此動作無法復原。

# The agents that work in the Workspace while a discard is asked. $count is how many.
review-dialogs-running = 有 { $count } 個代理程式正在此工作區作業，可能會再次寫入。

# The discard dialog's confirm button. $count is the number of files.
review-dialogs-discard-button = 捨棄 { $count } 個檔案
