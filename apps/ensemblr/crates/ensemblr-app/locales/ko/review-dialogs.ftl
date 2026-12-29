## The merge and discard dialogs, and what a merge did.

# The summary's labels.
review-dialogs-checks = 검사

# Unresolved comments.
review-dialogs-comments = 댓글

# Open todos.
review-dialogs-todos = 할 일

# What follows.
review-dialogs-after = 병합 후

# The branches.
review-dialogs-branch = 브랜치

# Deleting a comment.
review-dialogs-delete-comment-title = 이 댓글을 삭제할까요?

# What goes with it.
review-dialogs-delete-comment-body = 답글도 함께 삭제돼요. 되돌릴 수 없어요.

# How.
review-dialogs-method = 방법

# The card's step.
review-dialogs-card-done = 카드가 완료 열로 이동해요.

# The override, with its warning.
review-dialogs-override = 그래도 병합(GitHub에서 거부할 수 있음)

# Merge.
review-dialogs-merge = 병합

# While it merges.
review-dialogs-merging = 병합 중…

# The discard confirm while the discard runs.
review-dialogs-discarding = 폐기 중…

# The summary is on its way. $forge is github, gitlab or other.
review-dialogs-preparing = 병합 결과를 { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] 포지
}에 확인하는 중…

# The discard dialog's title once it couldn't ask: the daemon is gone.
review-dialogs-discard-failed = 변경 사항을 폐기할 수 없음

# The discard dialog's button while it asks for the counts; keep it short.
review-dialogs-discard = 폐기

# The merge dialog's title once its summary couldn't be made.
review-dialogs-merge-failed = 병합 준비 실패

# The same, leading the reason under Merge… in Checks.
review-dialogs-merge-failed-line = 병합을 준비할 수 없어요.

# The files changed between the preview and the confirm.
review-dialogs-stale = 이 창을 연 뒤 파일이 바뀌었어요. 지금 폐기하면 다음과 같이 바뀌어요.

# The merge dialog's title. $number is the pull request's number, $forge is github, gitlab or other.
review-dialogs-merge-title = { $forge ->
    [gitlab] MR !{ $number } 병합
   *[other] 풀 리퀘스트 #{ $number } 병합
}

# A merge method in the dialog: squash the commits into one.
review-dialogs-method-squash = 스쿼시

# A merge method in the dialog: a merge commit.
review-dialogs-method-merge = 병합 커밋

# A merge method in the dialog: rebase.
review-dialogs-method-rebase = 리베이스

# The merge summary's Comments row when no comment is unresolved.
review-dialogs-comments-none = 미해결 항목 없음

# The merge summary's Comments row. $count is the number of unresolved comments.
review-dialogs-comments-count = { $count }개 미해결

# The merge summary's Todos row when every todo is done.
review-dialogs-todos-none = 모두 완료

# The merge summary's Todos row. $count is the number of open todos.
review-dialogs-todos-count = { $count }개 미완료

# Why a pull request can't merge: it is a draft.
review-dialogs-blocker-draft = 초안이에요. 먼저 검토 준비 완료로 표시하세요.

# Why a pull request can't merge: checks fail. $names is a comma-separated list of check names.
review-dialogs-blocker-checks-failing = 실패한 검사: { $names }

# Why a pull request can't merge: checks are still running. $count is how many.
review-dialogs-blocker-checks-pending = 검사 { $count }개가 아직 실행 중이에요.

# Why a pull request can't merge: it conflicts with its base. $forge is github, gitlab or other.
review-dialogs-blocker-conflicts = { $forge ->
    [gitlab] 대상 브랜치와 충돌해 GitLab에서 병합할 수 없어요.
    [github] 기준 브랜치와 충돌해 GitHub에서 병합할 수 없어요.
   *[other] 기준 브랜치와 충돌해 포지에서 병합할 수 없어요.
}

# Why a pull request can't merge: it isn't open.
review-dialogs-blocker-not-open = 열린 풀 리퀘스트가 아니에요.

# A line in the merge summary: the issue the pull request closes. $url is the issue's address.
review-dialogs-closes = { $url } 이슈를 닫아요.

# A line in the merge summary: further issues the merge also closes. $names is a comma-separated list of issue keys.
review-dialogs-closing-closes = { $names } 이슈도 닫아요.

# A sentence in the post-merge toast: the further issues that were closed. $names is a comma-separated list of issue keys.
review-dialogs-closing-closed = { $names } 이슈도 닫았어요.

# The merge summary and toast: further issues that were completed or canceled already. $names is a comma-separated list.
review-dialogs-closing-already-done = 이미 완료됨: { $names }.

# The merge summary and toast: further issues left open because the repository's Issue links don't take them. $names is a comma-separated list.
review-dialogs-closing-out-of-scope = 이 저장소의 { settings-pane-issues } 선택에 없어 열린 상태로 둬요: { $names }.

# The merge summary and toast: further issues past the limit. $limit is the limit, $names a comma-separated list.
review-dialogs-closing-over-limit = 한도 { $limit }개를 넘어 열린 상태로 둬요: { $names }.

# The merge summary and toast: keys more than one connected account knows. $names is a comma-separated list.
review-dialogs-closing-ambiguous = 연결된 계정 두 곳 이상에 있어 열린 상태로 둬요: { $names }.

# The merge summary and toast: keys or pages no connected account knows. $names is a comma-separated list.
review-dialogs-closing-not-found = 연결된 계정에서 찾지 못했어요: { $names }.

# The merge summary: further issues that couldn't be checked before the merge. $names is a comma-separated list, $reason says why.
review-dialogs-closing-unread = 확인하지 못해 열린 상태로 둬요: { $names }. { $reason ->
    [not-connected] 일치하는 연결된 계정이 하나가 아니에요.
    [sign-in] 트래커 계정에 다시 로그인하세요.
    [refused] 트래커가 접근을 거부했어요.
    [rate-limited] 트래커가 요청을 제한하고 있어요.
    [unreachable] 트래커에 연결할 수 없었어요.
    [rejected] 트래커가 변경을 받아들이지 않았어요.
    [no-done-state] 옮길 완료 상태가 없어요.
    [timed-out] 시간이 초과됐어요.
   *[other] Ensemblr 로그에서 원인을 확인하세요.
}

# A sentence in the post-merge toast: further issues that couldn't be closed. $names is a comma-separated list, $reason says why.
review-dialogs-closing-failed = 닫지 못한 이슈: { $names }. { $reason ->
    [not-connected] 일치하는 연결된 계정이 하나가 아니에요.
    [sign-in] 트래커 계정에 다시 로그인하세요.
    [refused] 트래커가 접근을 거부했어요.
    [rate-limited] 트래커가 요청을 제한하고 있어요.
    [unreachable] 트래커에 연결할 수 없었어요.
    [rejected] 트래커가 변경을 받아들이지 않았어요.
    [no-done-state] 옮길 완료 상태가 없어요.
    [timed-out] 시간이 초과됐어요.
   *[other] Ensemblr 로그에서 원인을 확인하세요.
}

# The merge summary and toast: how many further issues past the named ones stay open. $count is the number.
review-dialogs-closing-unnamed = { $count ->
   *[other] 이슈 { $count }개가 더 열린 상태로 남아요.
}

# The merge summary on the local base branch: it will be fast-forwarded. $base is the branch name.
review-dialogs-base-fast-forward = 로컬 { $base } 브랜치를 패스트포워드해요.

# The merge summary on the local base branch: already up to date. $base is the branch name.
review-dialogs-base-up-to-date = 로컬 { $base } 브랜치는 이미 최신 상태예요.

# The merge summary on the local base branch: it has its own commits. $base is the branch name.
review-dialogs-base-diverged = 로컬 { $base } 브랜치에 자체 커밋이 있어 그대로 두어요.

# The merge summary on the local base branch: checked out in another worktree. $base is the branch name.
review-dialogs-base-checked-out-elsewhere = 로컬 { $base } 브랜치가 다른 워크트리에 체크아웃되어 있어 그대로 두어요.

# The merge summary on the local base branch: the setting is off. $base is the branch name.
review-dialogs-base-disabled = 설정에 따라 로컬 { $base } 브랜치를 그대로 두어요.

# The merge summary on the local base branch: it has no upstream. $base is the branch name.
review-dialogs-base-no-upstream = 로컬 { $base } 브랜치에 업스트림이 없어요.

# The merge summary on the local base branch: not known until the merge. $base is the branch name.
review-dialogs-base-unknown = 병합이 끝나면 로컬 { $base } 브랜치를 업데이트할 수 있는지 표시돼요.

# The merge dialog's line, and a toast sentence: the Workspace is archived.
review-dialogs-archive-yes = 워크스페이스를 보관해요.

# The merge dialog's line: the Workspace stays open.
review-dialogs-archive-no = 워크스페이스를 열어 둬요.

# A toast: the pull request joined the merge queue. $number is its number, $forge is github, gitlab or other: GitLab calls it a merge train.
review-dialogs-merged-queued = { $forge ->
    [gitlab] !{ $number } 병합 요청이 병합 트레인에 들어갔어요. 병합되면 나머지 작업이 진행돼요.
   *[other] #{ $number } 풀 리퀘스트를 병합 대기열에 추가했어요. 병합되면 나머지 작업이 진행돼요.
}

# The first sentence of the toast after a merge. $number is the pull request's number, $forge is github, gitlab or other. Later sentences are appended after a space.
review-dialogs-merged = { $forge ->
    [gitlab] !{ $number }을(를) 병합했어요.
   *[other] #{ $number }을(를) 병합했어요.
}

# A sentence in the post-merge toast: the linked issue was closed.
review-dialogs-issue-closed = 연결된 이슈가 닫혔어요.

# A sentence in the post-merge toast: the linked issue was already done.
review-dialogs-issue-already-done = 연결된 이슈가 이미 완료됐어요.

# A sentence in the post-merge toast: the issue stayed open, with no reason on record (an old merge).
review-dialogs-issue-deferred = 연결된 이슈는 열린 상태로 남았어요.

# A sentence in the post-merge toast: the Linear issue stayed open because its account isn't connected.
review-dialogs-issue-unconnected-linear = 연결된 Linear 이슈는 열린 상태로 남았어요. 이 이슈에 연결된 Linear 계정이 없어요.

# A sentence in the post-merge toast: the Kaneo issue stayed open because no account, or more than one, matches it.
review-dialogs-issue-unconnected-kaneo = 연결된 Kaneo 이슈는 열린 상태로 남았어요. 일치하는 연결된 Kaneo 계정이 하나가 아니에요.

# A sentence in the post-merge toast: the issue couldn't be closed.
review-dialogs-issue-failed = 이슈를 닫지 못했어요. Ensemblr 로그에서 원인을 확인하세요.

# A sentence in the post-merge toast: the local base was fast-forwarded.
review-dialogs-local-base-fast-forwarded = 로컬 기준 브랜치를 패스트포워드했어요.

# A sentence in the post-merge toast: the local base has its own commits.
review-dialogs-local-base-diverged = 로컬 기준 브랜치에 자체 커밋이 있어 그대로 뒀어요.

# A sentence in the post-merge toast: the base's checkout has changes.
review-dialogs-local-base-blocked = 체크아웃에 변경 사항이 있어 로컬 기준 브랜치를 패스트포워드할 수 없었어요.

# A sentence in the post-merge toast: the base is checked out elsewhere.
review-dialogs-local-base-elsewhere = 로컬 기준 브랜치가 다른 위치에 체크아웃되어 있어 그대로 뒀어요.

# A sentence in the post-merge toast: the base couldn't be updated.
review-dialogs-local-base-unavailable = 로컬 기준 브랜치를 업데이트하지 못했어요. Ensemblr 로그에서 원인을 확인하세요.

# A sentence in the post-merge toast: the base has no upstream.
review-dialogs-local-base-no-upstream = 로컬 기준 브랜치에 업스트림이 없어요.

# The discard dialog's title for every uncommitted change.
review-dialogs-discard-title-all = 커밋하지 않은 변경 사항을 모두 폐기할까요?

# The discard dialog's title for one file. $file is its path.
review-dialogs-discard-title-file = { $file }의 변경 사항을 폐기할까요?

# The discard dialog's body when there is nothing to discard.
review-dialogs-discard-body-nothing = 폐기할 변경 사항이 없어요.

# The discard dialog's body: tracked files go back to the last commit. $count is how many.
review-dialogs-discard-body-tracked = 파일 { $count }개를 마지막 커밋 상태로 되돌려요. 이 작업은 되돌릴 수 없어요.

# The discard dialog's body: untracked files are deleted. $count is how many.
review-dialogs-discard-body-untracked = Git이 추적하지 않는 파일 { $count }개를 삭제해요. 되돌릴 수 없어요.

# The discard dialog's body: tracked files revert, untracked ones are deleted. $tracked and $untracked are the counts.
review-dialogs-discard-body-both = 파일 { $tracked }개를 마지막 커밋 상태로 되돌리고 Git이 추적하지 않는 파일 { $untracked }개를 삭제해요. 이 작업은 되돌릴 수 없어요.

# The agents that work in the Workspace while a discard is asked. $count is how many.
review-dialogs-running = 에이전트 { $count }개가 이 워크스페이스에서 작업 중이며 파일을 다시 쓸 수 있어요.

# The discard dialog's confirm button. $count is the number of files.
review-dialogs-discard-button = 파일 { $count }개 폐기

# The merge dialog's Method row on GitLab: the project's merge method, which no per-merge choice changes. $method is merge-commit, semi-linear (a merge commit, only after a rebase) or fast-forward.
review-dialogs-gitlab-method = { $method ->
    [merge-commit] 병합 커밋
    [semi-linear] 병합 커밋(먼저 리베이스)
   *[fast-forward] 빨리 감기
}

# The merge dialog's squash toggle (GitLab): squash the commits into one.
review-dialogs-squash = 커밋 스쿼시

# Beside the squash toggle when the project's settings make it always squash.
review-dialogs-squash-always = 이 저장소는 항상 스쿼시해요.

# Beside the squash toggle when the project's settings never allow a squash.
review-dialogs-squash-never = 이 저장소는 스쿼시하지 않아요.
