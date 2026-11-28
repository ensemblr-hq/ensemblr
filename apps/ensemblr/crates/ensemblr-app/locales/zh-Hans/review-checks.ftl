## The Checks tab's words: the pull request and its pill, the sections.

# The repository isn't on GitHub: the Checks tab's first line.
review-checks-not-github = 仓库不在 GitHub 上，无可跟踪的拉取请求

# The tab is on its way.
review-checks-loading = 正在查询 GitHub…

# The title field.
review-checks-title-placeholder = 标题

# The description field.
review-checks-body-placeholder = 描述

# The buttons.
review-checks-create-pr = 创建拉取请求

# The open pull request, with the editor's words.
review-checks-update-pr = 更新拉取请求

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

review-checks-edit-pr = 编辑标题和描述

# The pull request on GitHub, as a tooltip and as a menu row.
review-checks-open-on-github = 在 GitHub 上打开
# The pull request's tooltip: its state, then the way to GitHub. $state is the state in words.
review-checks-state-open-on-github = { $state } · 在 GitHub 上打开

# The status band's menu of the actions its button doesn't show.
review-checks-more-actions = 更多

# The band's button and its menu's row for Update pull request.
review-checks-short-update-pr = 更新拉取请求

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

# What an empty Checks section says: checks.
review-checks-empty-checks = GitHub 未报告此拉取请求的检查。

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

# A check row's accessible name. $name is the check, $state its state in words.
review-checks-check-label = { $name }：{ $state }

# The pull request's branches line. $number is the pull request number, $head and $base are branch names.
# Same as English.
review-checks-branches = #{ $number } · { $head } → { $base }

# The Checks tab when GitHub couldn't be asked: gh isn't installed. $since says since when, such as '4 min ago'.
review-checks-refresh-failed-unavailable = 无法查询 GitHub：GitHub CLI（gh）未安装或无法启动。首次失败于 { $since }，显示的信息可能已过时。

# The Checks tab when GitHub couldn't be asked: gh isn't signed in. $since says since when.
review-checks-refresh-failed-not-authenticated = 无法查询 GitHub：gh 尚未登录，请运行下方命令。首次失败于 { $since }，显示的信息可能已过时。

# The Checks tab when GitHub couldn't be asked: rate limited. $since says since when.
review-checks-refresh-failed-rate-limited = 无法查询 GitHub：GitHub 正在限制请求。首次失败于 { $since }，显示的信息可能已过时。

# The Checks tab when GitHub couldn't be asked: gh failed. $since says since when.
review-checks-refresh-failed-failed = 无法查询 GitHub：gh 执行失败，详情见 Ensemblr 日志。首次失败于 { $since }，显示的信息可能已过时。

# The preview chip's tooltip when the link is Vercel's.
review-checks-open-vercel-preview = 打开 Vercel 预览

# The preview chip's tooltip when the link is Netlify's.
review-checks-open-netlify-preview = 打开 Netlify 预览

# A row of the band's overflow menu: create a pull request. Keep it short.
review-checks-menu-create-pr = 创建拉取请求

# A row of the band's overflow menu: create a draft pull request. Keep it short.
review-checks-menu-create-draft-pr = 创建拉取请求草稿…

# A row of the band's overflow menu: create the pull request on GitHub's site. Keep it short.
review-checks-menu-create-pr-on-github = 在 GitHub 上创建拉取请求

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
