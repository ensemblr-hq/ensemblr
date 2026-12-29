# The Project's remote is on neither GitHub nor GitLab: the Checks tab's first line.
review-checks-no-forge = 没有 GitHub 或 GitLab 远程仓库，无可跟踪的内容
## The Checks tab's words: the pull request and its pill, the sections.

# The tab is on its way. $forge is github, gitlab or other (the forge isn't known yet): the forge being asked.
review-checks-loading = 正在查询 { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] 代码托管平台
}…

# The title field.
review-checks-title-placeholder = 标题

# The description field.
review-checks-body-placeholder = 描述

# The buttons. $forge is github, gitlab or other: GitLab says merge request (MR).
review-checks-create-pr = { $forge ->
    [gitlab] 创建合并请求
   *[other] 创建拉取请求
}

# The open pull request, with the editor's words. $forge is github, gitlab or other.
review-checks-update-pr = { $forge ->
    [gitlab] 更新合并请求
   *[other] 更新拉取请求
}

# Out of draft.
review-checks-mark-ready = 标为可供审查

# The merge dialog.
review-checks-merge = 合并

# The failing checks, to the agent: the band says they fail beside it.
review-checks-fix = 修复

# The conflicts, to the agent.
review-checks-resolve = 解决冲突

# Ask GitHub now.
review-checks-refresh = 刷新

# When the forge last answered; $ago is a time such as "2 min ago".
review-checks-updated = { $ago }更新

# The same place while the forge is being asked.
review-checks-updating = 正在更新…

# The same place on neither GitHub nor GitLab, or when neither ever answered.
review-checks-nothing = 没有检查

review-checks-edit-pr = 编辑标题和描述
# The pull request on its forge, as a tooltip and as a menu row. $forge is github, gitlab or other.
review-checks-open-on-forge = 在 { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] 代码托管平台
} 上打开
# The pull request's tooltip: its state, then the way to its forge. $state is the state in words, $forge is github, gitlab or other.
review-checks-state-open-on-forge = { $state } · 在 { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] 代码托管平台
} 上打开

# The status band's menu of the actions its button doesn't show.
review-checks-more-actions = 更多

# The band's button and its menu's row for Update pull request. $forge is github, gitlab or other.
review-checks-short-update-pr = { $forge ->
    [gitlab] 更新合并请求
   *[other] 更新拉取请求
}

# The spinner in the action's place while the Workspace's agents work.
review-checks-agents-working = 智能体正在工作，完成后才能合并

# A merged PR's first action (ADR 0156).
review-checks-continue = 继续

# Continue, in its tooltip.
review-checks-continue-tip = 从更新后的基准分支创建新分支，在此继续工作

# The comments, to the chat.
review-checks-add-all = 全部添加到聊天

# Push.
review-checks-push = 推送

# Commit and push.
review-checks-commit-push = 提交并推送

# The deployment preview.
review-checks-preview = 预览

# The preview's link.
review-checks-open-preview = 打开预览

# The new todo's field.
review-checks-todo-placeholder = 添加待办项

# A todo's toggle, while it isn't done.
review-checks-todo-done = 标为已完成

# A todo's toggle, once it is done.
review-checks-todo-undone = 标为未完成

# A todo's remove button.
review-checks-remove-todo = 移除

# An outdated comment's pill.
review-checks-outdated = 已过时

# A resolved thread's pill.
review-checks-resolved = 已解决

# A pull request's pill: draft.
review-checks-pill-draft = 草稿

# A pull request's pill: open.
review-checks-pill-open = 已打开

# A pull request's pill: checking.
review-checks-pill-checking = 检查正在运行

# A pull request's pill: failing.
review-checks-pill-failing = 检查失败

# A pull request's pill: conflicting.
review-checks-pill-conflicting = 冲突

# A pull request's pill: ready.
review-checks-pill-ready = 可合并

# A pull request's pill: merged.
review-checks-pill-merged = 已合并

# A pull request's pill: closed.
review-checks-pill-closed = 已关闭

# The band's words over what is left: uncommitted.
review-checks-band-uncommitted = 未提交的变更

# The band's words over what is left: unpushed.
review-checks-band-unpushed = 未推送的变更

# The band's words over what is left: conflicts.
review-checks-band-conflicts = 冲突

# A Checks section's heading: checks.
review-checks-section-checks = 检查

# A Checks section's heading: comments.
review-checks-section-comments = 评论

# A Checks section's heading: todos.
review-checks-section-todos = 你的待办项

# A Checks section's heading: branch.
review-checks-section-branch = Git 状态

# A Checks section's heading: conflicts.
review-checks-section-conflicts = 冲突

# What an empty Checks section says: checks. $forge is github, gitlab or other.
review-checks-empty-checks = { $forge ->
    [github] GitHub 未报告此拉取请求的检查。
    [gitlab] GitLab 未报告此合并请求的流水线作业。
   *[other] 代码托管平台未报告此拉取请求的检查。
}

# What an empty Checks section says: comments.
review-checks-empty-comments = 暂无评论。点击差异中的行号即可添加评论。

# What an empty Checks section says: todos.
review-checks-empty-todos = 暂无待办项。

# What an empty Checks section says: conflicts.
review-checks-empty-conflicts = 没有冲突。

# A check's state in words: pass.
review-checks-state-pass = 已通过

# A check's state in words: fail.
review-checks-state-fail = 失败

# A check's state in words: pending.
review-checks-state-pending = 正在运行

# A check's state in words: skipped.
review-checks-state-skipped = 已跳过
# A check's state in words: it failed but is allowed to fail (a GitLab job with allow_failure).
review-checks-state-warning = 失败，但允许失败
# A check's state in words: it waits for someone to start it (a GitLab manual job).
review-checks-state-manual = 等待手动启动

# A check's state in words: cancelled.
review-checks-state-cancelled = 已取消

# The Checks tally, one part: how many checks fail. Parts are joined with ' · '.
review-checks-tally-failing = { $count } 项失败

# The Checks tally, one part: how many checks are running.
review-checks-tally-running = { $count } 项正在运行

# The Checks tally, one part: how many checks passed.
review-checks-tally-passed = { $count } 项通过

# The Checks tally, one part: how many checks were skipped.
review-checks-tally-skipped = { $count } 项已跳过
# The Checks tally, one part: how many checks failed but are allowed to (GitLab).
review-checks-tally-warning = { $count } 项允许失败
# The Checks tally, one part: how many checks wait for someone to start them (GitLab manual jobs).
review-checks-tally-manual = { $count } 项手动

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
    [gitlab] 无法查询 GitLab：GitLab CLI（glab）未安装或无法启动。首次失败于 { $since }，显示的信息可能已过时。
   *[other] 无法查询 GitHub：GitHub CLI（gh）未安装或无法启动。首次失败于 { $since }，显示的信息可能已过时。
}

# The Checks tab when the forge couldn't be asked: its CLI isn't signed in. $since says since when. $forge is github (gh) or gitlab (glab).
review-checks-refresh-failed-not-authenticated = { $forge ->
    [gitlab] 无法查询 GitLab：glab 尚未登录，请运行下方命令。首次失败于 { $since }，显示的信息可能已过时。
   *[other] 无法查询 GitHub：gh 尚未登录，请运行下方命令。首次失败于 { $since }，显示的信息可能已过时。
}

# The Checks tab when the forge couldn't be asked: rate limited. $since says since when. $forge is github or gitlab.
review-checks-refresh-failed-rate-limited = { $forge ->
    [gitlab] 无法查询 GitLab：GitLab 正在限制请求。首次失败于 { $since }，显示的信息可能已过时。
   *[other] 无法查询 GitHub：GitHub 正在限制请求。首次失败于 { $since }，显示的信息可能已过时。
}

# The Checks tab when the forge couldn't be asked: its CLI failed. $since says since when. $forge is github (gh) or gitlab (glab).
review-checks-refresh-failed-failed = { $forge ->
    [gitlab] 无法查询 GitLab：glab 执行失败，详情见 Ensemblr 日志。首次失败于 { $since }，显示的信息可能已过时。
   *[other] 无法查询 GitHub：gh 执行失败，详情见 Ensemblr 日志。首次失败于 { $since }，显示的信息可能已过时。
}

# The preview chip's tooltip when the link is Vercel's.
review-checks-open-vercel-preview = 打开 Vercel 预览

# The preview chip's tooltip when the link is Netlify's.
review-checks-open-netlify-preview = 打开 Netlify 预览

# A row of the band's overflow menu: create a pull request. Keep it short. $forge is github, gitlab or other.
review-checks-menu-create-pr = { $forge ->
    [gitlab] 创建合并请求
   *[other] 创建拉取请求
}

# A row of the band's overflow menu: create a draft pull request. Keep it short. $forge is github, gitlab or other.
review-checks-menu-create-draft-pr = { $forge ->
    [gitlab] 创建合并请求草稿…
   *[other] 创建拉取请求草稿…
}
# A row of the band's overflow menu: create the pull request on its forge's site. Keep it short. $forge is github, gitlab or other.
review-checks-menu-create-pr-on-forge = { $forge ->
    [github] 在 GitHub 上创建拉取请求
    [gitlab] 在 GitLab 上创建合并请求
   *[other] 在代码托管平台上创建拉取请求
}

# The branch facts: nothing is uncommitted.
review-checks-uncommitted-none = 没有未提交的变更

# The branch facts: how many files are uncommitted.
review-checks-uncommitted = { $count } 个文件未提交

# The merge summary when files conflict. $count is how many.
review-checks-merge-blocked-conflicts = { $count } 个文件有冲突，无法合并

# The merge summary when checks fail. $count is how many.
review-checks-merge-blocked-failing = { $count } 项检查失败，无法合并

# The merge summary while checks run. $count is how many.
review-checks-merge-waiting = 正在等待 { $count } 项检查完成

# The merge summary when nothing blocks. $count is the commits ahead, $base the base branch.
review-checks-merge-merges = 将 { $count } 个提交合并到 { $base }

# One item of the merge summary's second line: open todos. The items are joined with ' · ' and the first letter of the line is capitalised.
review-checks-merge-open-todos = { $count } 项待完成

# One item of the merge summary's second line: unresolved comments.
review-checks-merge-unresolved-comments = { $count } 条评论未解决

# The branch facts: the branch was never pushed.
review-checks-unpushed-never = 尚未推送

# The branch facts: nothing to push. $upstream is the upstream branch.
review-checks-unpushed-up-to-date = 已与 { $upstream } 同步

# The branch facts: commits not pushed. $count is how many, $upstream the upstream branch.
review-checks-unpushed = { $count } 个提交尚未推送到 { $upstream }

# The branch against its base. $ahead and $behind are commit counts, $base is the base branch.
review-checks-against = 相对 { $base } 领先 { $ahead } 个提交，落后 { $behind } 个提交

# A conflict's kind after its file: a merge or rebase is in progress.
review-checks-conflict-unmerged = 未合并

# A conflict's kind after its file: it conflicts with the base branch.
review-checks-conflict-with-base = 与基准分支冲突

# Who wrote a comment: the user.
review-checks-author-you = 你

# Who wrote a comment: an agent whose Session has no name.
review-checks-author-agent = 智能体

# The Comments heading's count of unresolved threads.
review-checks-unresolved = { $count } 项未解决

# A fold's count row for checks that passed or were skipped.
review-checks-fold-passed = { $count } 项通过或跳过

# A fold's count row for resolved threads.
review-checks-fold-resolved = { $count } 个讨论已解决
# A line under the Checks heading: the forge still shows the head from before a push, so these checks are the previous run's.
review-checks-previous-run = 来自上一次运行。新的运行尚未报告。
# The merge request's approvals: it has all it needs (GitLab).
review-checks-approvals-approved = 已批准
# The merge request's approvals: how many are missing (GitLab). $count is zero when GitLab says it isn't approved without counting.
review-checks-approvals-missing = { $count ->
    [0] 尚未批准
    [one] 缺少 1 个批准
   *[other] 缺少 { $count } 个批准
}
# The merge request's approvals: GitLab didn't say how many are missing, so it is not known.
review-checks-approvals-unknown = 批准情况：未知
# What GitLab says of a merge request's merge: the source branch has to be rebased.
review-checks-detail-needs-rebase = GitLab：分支需要变基
# What GitLab says of a merge request's merge: it is a draft.
review-checks-detail-draft = GitLab：它是草稿
# What GitLab says of a merge request's merge: its pipeline runs.
review-checks-detail-checks-running = GitLab：流水线正在运行
# What GitLab says of a merge request's merge: the pipeline has to pass first.
review-checks-detail-checks-must-pass = GitLab：流水线必须先通过
# What GitLab says of a merge request's merge: it needs approvals.
review-checks-detail-not-approved = GitLab：需要批准
# What GitLab says of a merge request's merge: a reviewer asked for changes.
review-checks-detail-changes-requested = GitLab：审查者要求修改
# What GitLab says of a merge request's merge: discussions are unresolved.
review-checks-detail-discussions-unresolved = GitLab：讨论尚未解决
# What GitLab says of a merge request's merge: a merge policy or an external check blocks it.
review-checks-detail-policy = GitLab：合并策略或外部检查阻止了合并
# What GitLab says of a merge request's merge: it conflicts with its target.
review-checks-detail-conflict = GitLab：与其目标分支冲突
# What GitLab says of a merge request's merge: it is still working it out.
review-checks-detail-checking = GitLab：仍在判断能否合并
# What GitLab says of a merge request's merge: it can merge.
review-checks-detail-mergeable = GitLab：可以合并
# What GitLab says of a merge request's merge, in a status this version doesn't know. $status is GitLab's own spelling.
review-checks-detail-other = GitLab 表示：{ $status }
