## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = 从 Ensemblr 0.2 迁移

# Closes the review.
cutover-close = 暂不处理

# Copies the review as a text report.
cutover-copy-report = 复制报告

# Button that runs the reviewed plan.
cutover-run = 应用

# Leaves a review with nothing left to run.
cutover-done = 完成

# Shown while the old installation is scanned.
cutover-scanning = 正在检查现有安装…

# Shown while the plan runs.
cutover-applying = 正在迁移已审查的条目…

# Headline when the plan is ready.
cutover-ready = 可以迁移

# Explains the ready plan.
cutover-ready-detail = 请先核对下方的计划。如果有变化，请在应用前核对新计划。

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Ensemblr 0.2 仍在运行

# Explains the blocked state.
cutover-blocked-detail = 请退出 Ensemblr 0.2 并停止其守护进程，然后重新检查。

# Headline when there is nothing to move.
cutover-empty = 没有可迁移内容

# Explains the empty state.
cutover-empty-detail = 你仍可以应用此计划，完成对该文件夹的核对。

# Headline when the scan failed.
cutover-failed = Ensemblr 未能完成核对

# Headline after the plan ran.
cutover-applied = 迁移完成

# Headline when everything was already moved.
cutover-repeated = 没有接管新的项目、工作区或会话。

# Button that scans again.
cutover-try-again = 重新检查

# Why a ready plan can't run yet, beside its button.
cutover-only-release = 只有正式版可以执行迁移。

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = 正在等待 Ensemblr 守护进程。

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

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = 已迁移 { $projects } 个项目、{ $workspaces } 个工作区和 { $sessions } 个可恢复的会话。

# A kind of data cutover doesn't move.
cutover-not-migrated-board = 看板的列及排序
cutover-not-migrated-pins = 置顶的工作区
cutover-not-migrated-chat-tabs = 打开的聊天标签页及其顺序
cutover-not-migrated-ui-preferences = 窗口和界面偏好设置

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

cutover-root-title = 确认工作区文件夹

cutover-root-detail = 请确认 Ensemblr 0.2 使用的文件夹。若选择其他文件夹，0.2 仍会使用原来的位置。

cutover-environment-root = 此文件夹由环境变量指定。

cutover-before-apply = 点击「应用」后才会进行更改。Ensemblr 不会改动 0.2 的数据库或工作区文件。继续前请退出 0.2 并停止其守护进程。

cutover-linux-settings = 在 Linux 上，两个版本的 Ensemblr 共用同一个设置文件。

cutover-confirm-root = 确认文件夹

cutover-change-root = 选择其他文件夹

cutover-review-root = 更换文件夹

cutover-root-missing = Ensemblr 找不到此文件夹。请先恢复文件夹，再确认。

cutover-root-changed = 应用期间此文件夹被替换。请重新确认文件夹并核对新计划。

cutover-evidence = Ensemblr 未能检查 0.2 安装中的部分内容。请确认文件夹，查看可以接管的内容。

cutover-review-again = 部分更改可能已生效。你可以安全地重新检查并核对新计划。

cutover-decline = 不再提示

cutover-decline-title = 不再提示进行此核对？

cutover-decline-detail = 你仍可在应用菜单或命令面板中选择「从 Ensemblr 0.2 迁移…」来打开它。

cutover-decline-confirm = 不再提示

cutover-cancel = 取消

cutover-settings = 设置

cutover-settings-shared = 现有设置已生效。

cutover-settings-run-later = 导入的脚本、命令及可执行文件路径可能会在之后用于执行。请在应用前检查这些值。

cutover-settings-imported = 将导入的设置

cutover-settings-kept = 已设定的设置

cutover-settings-skipped = 将跳过的设置

cutover-settings-managed = 受管理的设置。请在此版本中单独设置。

cutover-settings-invalid = 此版本无法使用这个值。

cutover-settings-conflict = 与已在使用的设置冲突。

cutover-found-summary = { $projects } { $projects ->
        [one] 项目
       *[other] 项目
    } · { $workspaces } { $workspaces ->
        [one] 工作区
       *[other] 工作区
    } · { $sessions } { $sessions ->
        [one] 可恢复的会话
       *[other] 可恢复的会话
    }

cutover-outcome-summary = { $adopt } { $tense ->
        [applied] 已迁移
       *[review] 将迁移
    } · { $present } 已存在 · { $skipped } 保留在 0.2 · { $omitted } 未迁移{ $unknown ->
        [0] { "" }
        [one] { " · " }还有 { $unknown } 类未迁移，数量未知
       *[other] { " · " }还有 { $unknown } 类未迁移，数量未知
    }

cutover-settings-imported-done = 已导入的设置

cutover-settings-skipped-done = 已跳过的设置
