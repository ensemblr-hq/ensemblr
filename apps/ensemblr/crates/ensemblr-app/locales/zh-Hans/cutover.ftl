## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = 从 Ensemblr 0.2 迁移

# Closes the review.
cutover-close = 关闭

# Copies the review as a text report.
cutover-copy-report = 复制报告

# Button that runs the reviewed plan.
cutover-run = 执行迁移

# Leaves a review with nothing left to run.
cutover-done = 完成

# Shown while the old installation is scanned.
cutover-scanning = 正在检查现有安装…

# Shown while the plan runs.
cutover-applying = 正在迁移已审查的条目…

# Headline when the plan is ready.
cutover-ready = 可以迁移

# Explains the ready plan.
cutover-ready-detail = 请核对以下每个条目。「执行迁移」会按此方案操作。源数据如有变更，Ensemblr 会在写入前停止。

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = 请退出 Ensemblr 0.2 再继续。

# Explains the blocked state.
cutover-blocked-detail = 旧版应用及其守护进程退出后，Ensemblr 会重新检查。

# Headline when there is nothing to move.
cutover-empty = 没有可迁移内容

# Explains the empty state.
cutover-empty-detail = 在 Ensemblr 0.2 的文件夹中未找到项目、工作区或可恢复的会话。

# Headline when the scan failed.
cutover-failed = Ensemblr 无法检查现有安装。

# Headline after the plan ran.
cutover-applied = 迁移完成

# Headline when everything was already moved.
cutover-repeated = 所有条目均已存在

# Button that scans again.
cutover-try-again = 重新检查

# Why a ready plan can't run yet, beside its button.
cutover-only-release = 只有正式版可以执行迁移。

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = 正在等待 Ensemblr 守护进程。

# How to go back to Ensemblr 0.2 after cutover.
cutover-rollback = Ensemblr 0.2 的文件仍在原处。如需返回旧版，请退出当前的 Ensemblr，再打开 0.2 版。

# The place items move from; a product name.
# Same as English.
cutover-source = Ensemblr 0.2

# The place items move to: this Release build; a channel name.
cutover-destination = 正式版

# Summary row label.
cutover-projects = 项目

# Summary row label.
cutover-workspaces = 工作区

# Summary row label.
cutover-sessions = 可恢复的会话

# Summary row label: items left behind.
cutover-skipped = 保留在 Ensemblr 0.2

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = 未迁移

# A row's verdict before a run: the item will be moved.
cutover-adopt = 将迁移

# A row's verdict once cutover ran.
cutover-adopted = 已迁移

# A row's verdict: the item is already here.
cutover-already-present = 已存在

# The summary's labels, read after their number: "3 will move".
cutover-already-present-count = 已存在

cutover-skipped-count = 保留在 0.2

# The summary's two rows: what the scan found, and what happens to it.
cutover-found = 已找到

cutover-outcome = 结果

cutover-not-migrated-count = 未迁移

# The summary's label for moved items, after a run: "3 moved".
cutover-adopt-count-moved = 已迁移

# The summary's label for items that will move, before a run: "3 will move".
cutover-adopt-count-will = 将迁移

# The noun after a number of Projects in the summary; singular.
cutover-project-one = 项目

# The noun after a number of Projects in the summary; plural.
cutover-project-other = 项目

# The noun after a number of Workspaces in the summary; singular.
cutover-workspace-one = 工作区

# The noun after a number of Workspaces in the summary; plural.
cutover-workspace-other = 工作区

# The noun after a number of resumable Sessions in the summary; singular.
cutover-session-one = 可恢复的会话

# The noun after a number of resumable Sessions in the summary; plural.
cutover-session-other = 可恢复的会话

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = 已迁移 { $projects } 个项目、{ $workspaces } 个工作区和 { $sessions } 个可恢复的会话。

# A kind of data cutover doesn't move.
cutover-not-migrated-board = 看板的列及排序
cutover-not-migrated-pins = 置顶的工作区
cutover-not-migrated-chat-tabs = 打开的聊天标签页及其顺序
cutover-not-migrated-ui-preferences = 窗口和界面偏好设置

# One kind of data not moved, whose count Ensemblr 0.2 never kept; singular. Shown after a number of kinds.
cutover-not-counted-one = 另有一类未迁移，数量未知

# The same, plural.
cutover-not-counted-other = 另有多类未迁移，数量未知

# A row's count when Ensemblr 0.2 kept none.
cutover-observed-unknown = Ensemblr 0.2 未统计

# A row's count in Ensemblr 0.2. { $count } is a number.
cutover-observed-count = 在 Ensemblr 0.2 中找到 { $count } 项

# Why an item is left in Ensemblr 0.2.
cutover-skip-unsafe-path = 路径不安全
cutover-skip-missing = 路径已不存在
cutover-skip-not-directory = 需要文件夹
cutover-skip-not-repository = 没有受支持的 Git 仓库
cutover-skip-broken-worktree = Git 工作树已损坏
cutover-skip-branch-collision = 其他工作区已使用该分支
cutover-skip-session-collision = 会话已属于其他工作区
cutover-skip-malformed-config = 无法安全读取配置

# A Harness's name; product names, keep as is.
# Same as English.
cutover-harness-claude-code = Claude Code
# Same as English.
cutover-harness-codex = Codex
# Same as English.
cutover-harness-pi = Pi
cutover-harness-fake = 测试智能体

# A skipped item 0.2's files don't name.
cutover-unreadable-item = 无法读取的条目
