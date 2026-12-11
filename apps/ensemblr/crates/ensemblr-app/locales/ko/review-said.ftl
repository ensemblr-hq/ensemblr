## What a review action says once it is done, in a quiet toast; a refusal.

# The Session was busy and the Workspace holds follow-ups back.
review-said-refused-while-busy = 에이전트가 작업 중이에요. 이 워크스페이스는 턴이 끝날 때까지 후속 메시지를 대기시켜요.

# Nothing was unresolved to attach.
review-said-nothing-to-attach = 첨부할 미해결 항목이 없어요.

# Nothing conflicts, so there was nothing to resolve.
review-said-nothing-conflicts = 충돌이 없어요.

# A toast: the branch was pushed and its upstream set.
review-said-pushed-with-upstream = 브랜치를 푸시하고 업스트림을 설정했어요.

# A toast: the branch was pushed.
review-said-pushed = 브랜치를 푸시했어요.

# A toast: the agent was asked to commit and push.
review-said-asked-commit-and-push = 에이전트에게 커밋하고 푸시하도록 요청했어요.

# A toast: the agent was asked to open a draft pull request. $forge is github, gitlab or other.
review-said-asked-create-draft-pr = { $forge ->
    [gitlab] 에이전트에게 병합 요청 초안을 만들도록 요청했어요.
   *[other] 에이전트에게 풀 리퀘스트 초안을 만들도록 요청했어요.
}

# A toast: the agent was asked to open the pull request. $forge is github, gitlab or other.
review-said-asked-create-pr = { $forge ->
    [gitlab] 에이전트에게 병합 요청을 열도록 요청했어요.
   *[other] 에이전트에게 풀 리퀘스트를 열도록 요청했어요.
}

# A toast: the agent was asked to update the pull request. $forge is github, gitlab or other.
review-said-asked-update-pr = { $forge ->
    [gitlab] 에이전트에게 병합 요청을 업데이트하도록 요청했어요.
   *[other] 에이전트에게 풀 리퀘스트를 업데이트하도록 요청했어요.
}

# A toast: the agent was asked to resolve the conflicts.
review-said-asked-resolve-conflicts = 에이전트에게 충돌을 해결하도록 요청했어요.

# A toast: the agent was asked to fix the failing checks.
review-said-asked-fix-errors = 에이전트에게 실패한 검사를 해결하도록 요청했어요.

# A toast: a review of the changes was started.
review-said-asked-review = 변경 사항 검토를 시작했어요.

# A toast: Add all to chat took ten threads. $of is how many were unresolved.
review-said-capped = 미해결 스레드 { $of }개 중 처음 10개를 첨부했어요.

# A toast: a discard found nothing to discard.
review-said-discarded-nothing = 폐기할 변경 사항이 없었어요.

# A toast: tracked files were reverted. $count is how many.
review-said-discarded-reverted = 파일 { $count }개를 되돌렸어요.

# A toast: untracked files were deleted. $count is how many.
review-said-discarded-deleted = 파일 { $count }개를 삭제했어요.

# A toast: some files were reverted and others deleted. $tracked and $untracked are the counts.
review-said-discarded-both = 파일 { $tracked }개를 되돌리고 { $untracked }개를 삭제했어요.
