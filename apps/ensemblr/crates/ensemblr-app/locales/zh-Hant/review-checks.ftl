# The Project's remote is on neither GitHub nor GitLab: the Checks tab's first line.
review-checks-no-forge = 沒有 GitHub 或 GitLab 遠端儲存庫，沒有可追蹤的內容
## The Checks tab's words: the pull request and its pill, the sections.

# The tab is on its way. $forge is github, gitlab or other (the forge isn't known yet): the forge being asked.
review-checks-loading = 正在查詢 { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] 代管平台
}…

# The title field.
review-checks-title-placeholder = 標題

# The description field.
review-checks-body-placeholder = 說明

# The buttons. $forge is github, gitlab or other: GitLab says merge request (MR).
review-checks-create-pr = { $forge ->
    [gitlab] 建立 MR
   *[other] 建立 PR
}

# The open pull request, with the editor's words. $forge is github, gitlab or other.
review-checks-update-pr = { $forge ->
    [gitlab] 更新合併請求
   *[other] 更新拉取請求
}

# Out of draft.
review-checks-mark-ready = 標記為可供審查

# The merge dialog.
review-checks-merge = 合併

# The failing checks, to the agent: the band says they fail beside it.
review-checks-fix = 修正

# The conflicts, to the agent.
review-checks-resolve = 解決衝突

# Ask GitHub now.
review-checks-refresh = 重新整理

# When the forge last answered; $ago is a time such as "2 min ago".
review-checks-updated = { $ago }更新

# The same place while the forge is being asked.
review-checks-updating = 正在更新…

# The same place on neither GitHub nor GitLab, or when neither ever answered.
review-checks-nothing = 沒有檢查

review-checks-edit-pr = 編輯標題和說明
# The pull request on its forge, as a tooltip and as a menu row. $forge is github, gitlab or other.
review-checks-open-on-forge = 在 { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] 代管平台
} 開啟
# The pull request's tooltip: its state, then the way to its forge. $state is the state in words, $forge is github, gitlab or other.
review-checks-state-open-on-forge = { $state } · 在 { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] 代管平台
} 開啟

# The status band's menu of the actions its button doesn't show.
review-checks-more-actions = 更多

# The band's button and its menu's row for Update pull request. $forge is github, gitlab or other.
review-checks-short-update-pr = { $forge ->
    [gitlab] 更新 MR
   *[other] 更新 PR
}

# The spinner in the action's place while the Workspace's agents work.
review-checks-agents-working = 代理程式仍在作業，完成後才能合併

# A merged PR's first action (ADR 0156).
review-checks-continue = 繼續

# Continue, in its tooltip.
review-checks-continue-tip = 從更新後的基底建立新分支，並在這裡繼續作業

# The comments, to the chat.
review-checks-add-all = 全部加入聊天

# Push.
review-checks-push = 推送

# Commit and push.
review-checks-commit-push = 提交並推送

# The deployment preview.
review-checks-preview = 預覽

# The preview's link.
review-checks-open-preview = 開啟預覽

# The new todo's field.
review-checks-todo-placeholder = 新增待辦事項

# A todo's toggle, while it isn't done.
review-checks-todo-done = 標記為已完成

# A todo's toggle, once it is done.
review-checks-todo-undone = 標記為未完成

# A todo's remove button.
review-checks-remove-todo = 移除

# An outdated comment's pill.
review-checks-outdated = 已過時

# A resolved thread's pill.
review-checks-resolved = 已解決

# A pull request's pill: draft.
review-checks-pill-draft = 草稿

# A pull request's pill: open.
review-checks-pill-open = 開啟中

# A pull request's pill: checking.
review-checks-pill-checking = 檢查執行中

# A pull request's pill: failing.
review-checks-pill-failing = 檢查失敗

# A pull request's pill: conflicting.
review-checks-pill-conflicting = 衝突

# A pull request's pill: ready.
review-checks-pill-ready = 可合併

# A pull request's pill: merged.
review-checks-pill-merged = 已合併

# A pull request's pill: closed.
review-checks-pill-closed = 已關閉

# The band's words over what is left: uncommitted.
review-checks-band-uncommitted = 未提交的變更

# The band's words over what is left: unpushed.
review-checks-band-unpushed = 未推送的變更

# The band's words over what is left: conflicts.
review-checks-band-conflicts = 衝突

# A Checks section's heading: checks.
review-checks-section-checks = 檢查

# A Checks section's heading: comments.
review-checks-section-comments = 留言

# A Checks section's heading: todos.
review-checks-section-todos = 你的待辦事項

# A Checks section's heading: branch.
review-checks-section-branch = Git 狀態

# A Checks section's heading: conflicts.
review-checks-section-conflicts = 衝突

# What an empty Checks section says: checks. $forge is github, gitlab or other.
review-checks-empty-checks = { $forge ->
    [github] GitHub 未回報此拉取請求的檢查結果。
    [gitlab] GitLab 未回報此合併請求的管線作業。
   *[other] 代管平台未回報此拉取請求的檢查結果。
}

# What an empty Checks section says: comments.
review-checks-empty-comments = 尚無留言。點選差異中的行號即可留言。

# What an empty Checks section says: todos.
review-checks-empty-todos = 沒有待辦事項。

# What an empty Checks section says: conflicts.
review-checks-empty-conflicts = 沒有衝突。

# A check's state in words: pass.
review-checks-state-pass = 已通過

# A check's state in words: fail.
review-checks-state-fail = 失敗

# A check's state in words: pending.
review-checks-state-pending = 執行中

# A check's state in words: skipped.
review-checks-state-skipped = 已略過
# A check's state in words: it failed but is allowed to fail (a GitLab job with allow_failure).
review-checks-state-warning = 失敗，但允許失敗
# A check's state in words: it waits for someone to start it (a GitLab manual job).
review-checks-state-manual = 等待手動啟動

# A check's state in words: cancelled.
review-checks-state-cancelled = 已取消

# The Checks tally, one part: how many checks fail. Parts are joined with ' · '.
review-checks-tally-failing = { $count } 項失敗

# The Checks tally, one part: how many checks are running.
review-checks-tally-running = { $count } 項執行中

# The Checks tally, one part: how many checks passed.
review-checks-tally-passed = { $count } 項通過

# The Checks tally, one part: how many checks were skipped.
review-checks-tally-skipped = { $count } 項已略過
# The Checks tally, one part: how many checks failed but are allowed to (GitLab).
review-checks-tally-warning = { $count } 項允許失敗
# The Checks tally, one part: how many checks wait for someone to start them (GitLab manual jobs).
review-checks-tally-manual = { $count } 項手動

# A check row's accessible name. $name is the check, $state its state in words.
review-checks-check-label = { $name }：{ $state }

# The pull request's branches line. $number is the pull request number, $head and $base are branch names, $forge is github, gitlab or other: GitLab numbers merge requests with !.
# Same as English.
review-checks-branches = { $forge ->
    [gitlab] !{ $number } · { $head } → { $base }
   *[other] #{ $number } · { $head } → { $base }
}

# The Checks tab when the forge couldn't be asked: its CLI isn't installed. $since says since when, such as '4 min ago'. $forge is github (gh) or gitlab (glab).
review-checks-refresh-failed-unavailable = { $forge ->
    [gitlab] 無法查詢 GitLab：尚未安裝 glab，或無法啟動。首次失敗於 { $since }，顯示的內容可能已過時。
   *[other] 無法查詢 GitHub：尚未安裝 gh，或無法啟動。首次失敗於 { $since }，顯示的內容可能已過時。
}

# The Checks tab when the forge couldn't be asked: its CLI isn't signed in. $since says since when. $forge is github (gh) or gitlab (glab).
review-checks-refresh-failed-not-authenticated = { $forge ->
    [gitlab] 無法查詢 GitLab：glab 尚未登入，請執行下方指令。首次失敗於 { $since }，顯示的內容可能已過時。
   *[other] 無法查詢 GitHub：gh 尚未登入，請執行下方指令。首次失敗於 { $since }，顯示的內容可能已過時。
}

# The Checks tab when the forge couldn't be asked: rate limited. $since says since when. $forge is github or gitlab.
review-checks-refresh-failed-rate-limited = { $forge ->
    [gitlab] 無法查詢 GitLab：GitLab 正在限制請求。首次失敗於 { $since }，顯示的內容可能已過時。
   *[other] 無法查詢 GitHub：GitHub 正在限制請求。首次失敗於 { $since }，顯示的內容可能已過時。
}

# The Checks tab when the forge couldn't be asked: its CLI failed. $since says since when. $forge is github (gh) or gitlab (glab).
review-checks-refresh-failed-failed = { $forge ->
    [gitlab] 無法查詢 GitLab：glab 執行失敗，詳情請見 Ensemblr 記錄。首次失敗於 { $since }，顯示的內容可能已過時。
   *[other] 無法查詢 GitHub：gh 執行失敗，詳情請見 Ensemblr 記錄。首次失敗於 { $since }，顯示的內容可能已過時。
}

# The preview chip's tooltip when the link is Vercel's.
review-checks-open-vercel-preview = 開啟 Vercel 預覽

# The preview chip's tooltip when the link is Netlify's.
review-checks-open-netlify-preview = 開啟 Netlify 預覽

# A row of the band's overflow menu: create a pull request. Keep it short. $forge is github, gitlab or other.
review-checks-menu-create-pr = { $forge ->
    [gitlab] 建立 MR
   *[other] 建立 PR
}

# A row of the band's overflow menu: create a draft pull request. Keep it short. $forge is github, gitlab or other.
review-checks-menu-create-draft-pr = { $forge ->
    [gitlab] 建立草稿 MR…
   *[other] 建立草稿 PR…
}
# A row of the band's overflow menu: create the pull request on its forge's site. Keep it short. $forge is github, gitlab or other.
review-checks-menu-create-pr-on-forge = { $forge ->
    [github] 在 GitHub 建立 PR
    [gitlab] 在 GitLab 建立 MR
   *[other] 在代管平台建立 PR
}

# The branch facts: nothing is uncommitted.
review-checks-uncommitted-none = 沒有未提交的變更

# The branch facts: how many files are uncommitted.
review-checks-uncommitted = { $count } 個檔案尚未提交

# The merge summary when files conflict. $count is how many.
review-checks-merge-blocked-conflicts = 有 { $count } 個檔案衝突，無法合併

# The merge summary when checks fail. $count is how many.
review-checks-merge-blocked-failing = 有 { $count } 項檢查失敗，無法合併

# The merge summary while checks run. $count is how many.
review-checks-merge-waiting = 正在等候 { $count } 項檢查完成

# The merge summary when nothing blocks. $count is the commits ahead, $base the base branch.
review-checks-merge-merges = 將 { $count } 筆提交合併至 { $base }

# One item of the merge summary's second line: open todos. The items are joined with ' · ' and the first letter of the line is capitalised.
review-checks-merge-open-todos = { $count } 項待辦事項未完成

# One item of the merge summary's second line: unresolved comments.
review-checks-merge-unresolved-comments = { $count } 則留言未解決

# The branch facts: the branch was never pushed.
review-checks-unpushed-never = 尚未推送

# The branch facts: nothing to push. $upstream is the upstream branch.
review-checks-unpushed-up-to-date = 已與 { $upstream } 同步

# The branch facts: commits not pushed. $count is how many, $upstream the upstream branch.
review-checks-unpushed = 有 { $count } 筆提交尚未推送至 { $upstream }

# The branch against its base. $ahead and $behind are commit counts, $base is the base branch.
review-checks-against = 領先 { $ahead } 筆，落後 { $base } { $behind } 筆

# A conflict's kind after its file: a merge or rebase is in progress.
review-checks-conflict-unmerged = 未合併

# A conflict's kind after its file: it conflicts with the base branch.
review-checks-conflict-with-base = 與基底分支衝突

# Who wrote a comment: the user.
review-checks-author-you = 你

# Who wrote a comment: an agent whose Session has no name.
review-checks-author-agent = 代理程式

# The Comments heading's count of unresolved threads.
review-checks-unresolved = { $count } 項未解決

# A fold's count row for checks that passed or were skipped.
review-checks-fold-passed = { $count } 項通過或略過

# A fold's count row for resolved threads.
review-checks-fold-resolved = { $count } 則討論串已解決
# A line under the Checks heading: the forge still shows the head from before a push, so these checks are the previous run's.
review-checks-previous-run = 來自上一次執行。新的執行尚未回報。
# The merge request's approvals: it has all it needs (GitLab).
review-checks-approvals-approved = 已核准
# The merge request's approvals: how many are missing (GitLab). $count is zero when GitLab says it isn't approved without counting.
review-checks-approvals-missing = { $count ->
    [0] 尚未核准
    [one] 缺少 1 個核准
   *[other] 缺少 { $count } 個核准
}
# The merge request's approvals: GitLab didn't say how many are missing, so it is not known.
review-checks-approvals-unknown = 核准狀況：未知
# What GitLab says of a merge request's merge: the source branch has to be rebased.
review-checks-detail-needs-rebase = GitLab：分支需要重定基底
# What GitLab says of a merge request's merge: it is a draft.
review-checks-detail-draft = GitLab：它是草稿
# What GitLab says of a merge request's merge: its pipeline runs.
review-checks-detail-checks-running = GitLab：管線正在執行
# What GitLab says of a merge request's merge: the pipeline has to pass first.
review-checks-detail-checks-must-pass = GitLab：管線必須先通過
# What GitLab says of a merge request's merge: it needs approvals.
review-checks-detail-not-approved = GitLab：需要核准
# What GitLab says of a merge request's merge: a reviewer asked for changes.
review-checks-detail-changes-requested = GitLab：審查者要求修改
# What GitLab says of a merge request's merge: discussions are unresolved.
review-checks-detail-discussions-unresolved = GitLab：討論尚未解決
# What GitLab says of a merge request's merge: a merge policy or an external check blocks it.
review-checks-detail-policy = GitLab：合併政策或外部檢查阻擋了合併
# What GitLab says of a merge request's merge: it conflicts with its target.
review-checks-detail-conflict = GitLab：與其目標分支衝突
# What GitLab says of a merge request's merge: it is still working it out.
review-checks-detail-checking = GitLab：仍在判斷能否合併
# What GitLab says of a merge request's merge: it can merge.
review-checks-detail-mergeable = GitLab：可以合併
# What GitLab says of a merge request's merge, in a status this version doesn't know. $status is GitLab's own spelling.
review-checks-detail-other = GitLab 表示：{ $status }
