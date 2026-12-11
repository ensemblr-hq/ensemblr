## What a review action says once it is done, in a quiet toast; a refusal.

# The Session was busy and the Workspace holds follow-ups back.
review-said-refused-while-busy = 代理程式正在作業。此工作區會暫存後續訊息，直到本輪結束。

# Nothing was unresolved to attach.
review-said-nothing-to-attach = 沒有可附加的未解決項目。

# Nothing conflicts, so there was nothing to resolve.
review-said-nothing-conflicts = 沒有衝突。

# A toast: the branch was pushed and its upstream set.
review-said-pushed-with-upstream = 已推送分支並設定上游。

# A toast: the branch was pushed.
review-said-pushed = 已推送分支。

# A toast: the agent was asked to commit and push.
review-said-asked-commit-and-push = 已請代理程式提交並推送。

# A toast: the agent was asked to open a draft pull request. $forge is github, gitlab or other.
review-said-asked-create-draft-pr = { $forge ->
    [gitlab] 已請代理程式建立合併請求草稿。
   *[other] 已請代理程式建立拉取請求草稿。
}

# A toast: the agent was asked to open the pull request. $forge is github, gitlab or other.
review-said-asked-create-pr = { $forge ->
    [gitlab] 已請代理程式建立合併請求。
   *[other] 已請代理程式建立拉取請求。
}

# A toast: the agent was asked to update the pull request. $forge is github, gitlab or other.
review-said-asked-update-pr = { $forge ->
    [gitlab] 已請代理程式更新合併請求。
   *[other] 已請代理程式更新拉取請求。
}

# A toast: the agent was asked to resolve the conflicts.
review-said-asked-resolve-conflicts = 已請代理程式解決衝突。

# A toast: the agent was asked to fix the failing checks.
review-said-asked-fix-errors = 已請代理程式修正失敗的檢查。

# A toast: a review of the changes was started.
review-said-asked-review = 已開始審查變更。

# A toast: Add all to chat took ten threads. $of is how many were unresolved.
review-said-capped = 已附加 { $of } 則未解決討論串中的前 10 則。

# A toast: a discard found nothing to discard.
review-said-discarded-nothing = 沒有可捨棄的變更。

# A toast: tracked files were reverted. $count is how many.
review-said-discarded-reverted = 已還原 { $count } 個檔案。

# A toast: untracked files were deleted. $count is how many.
review-said-discarded-deleted = 已刪除 { $count } 個檔案。

# A toast: some files were reverted and others deleted. $tracked and $untracked are the counts.
review-said-discarded-both = 已還原 { $tracked } 個檔案，並刪除 { $untracked } 個檔案。
