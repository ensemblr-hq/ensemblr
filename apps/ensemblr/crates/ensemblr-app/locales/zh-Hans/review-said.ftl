## What a review action says once it is done, in a quiet toast; a refusal.

# The Session was busy and the Workspace holds follow-ups back.
review-said-refused-while-busy = 智能体正忙。此工作区会等当前轮次结束后再发送后续消息。

# Nothing was unresolved to attach.
review-said-nothing-to-attach = 没有可附加的未解决评论。

# Nothing conflicts, so there was nothing to resolve.
review-said-nothing-conflicts = 没有冲突。

# A toast: the branch was pushed and its upstream set.
review-said-pushed-with-upstream = 已推送分支并设置其上游分支。

# A toast: the branch was pushed.
review-said-pushed = 已推送分支。

# A toast: the agent was asked to commit and push.
review-said-asked-commit-and-push = 已请智能体提交并推送。

# A toast: the agent was asked to open a draft pull request. $forge is github, gitlab or other.
review-said-asked-create-draft-pr = { $forge ->
    [gitlab] 已请智能体创建合并请求草稿。
   *[other] 已请智能体创建拉取请求草稿。
}

# A toast: the agent was asked to open the pull request. $forge is github, gitlab or other.
review-said-asked-create-pr = { $forge ->
    [gitlab] 已请智能体创建合并请求。
   *[other] 已请智能体创建拉取请求。
}

# A toast: the agent was asked to update the pull request. $forge is github, gitlab or other.
review-said-asked-update-pr = { $forge ->
    [gitlab] 已请智能体更新合并请求。
   *[other] 已请智能体更新拉取请求。
}

# A toast: the agent was asked to resolve the conflicts.
review-said-asked-resolve-conflicts = 已请智能体解决冲突。

# A toast: the agent was asked to fix the failing checks.
review-said-asked-fix-errors = 已请智能体修复失败的检查。

# A toast: a review of the changes was started.
review-said-asked-review = 已开始审查变更。

# A toast: Add all to chat took ten threads. $of is how many were unresolved.
review-said-capped = 已添加 { $of } 个未解决讨论中的前 10 个。

# A toast: a discard found nothing to discard.
review-said-discarded-nothing = 没有可丢弃的内容。

# A toast: tracked files were reverted. $count is how many.
review-said-discarded-reverted = 已还原 { $count } 个文件。

# A toast: untracked files were deleted. $count is how many.
review-said-discarded-deleted = 已删除 { $count } 个文件。

# A toast: some files were reverted and others deleted. $tracked and $untracked are the counts.
review-said-discarded-both = 已还原 { $tracked } 个文件并删除 { $untracked } 个文件。
