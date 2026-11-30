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
cutover-applying = 正在添加…

# Headline when the plan is ready.
cutover-ready = 可以添加

# Explains the ready plan.
cutover-ready-detail = 请先核对下方的计划。如果有变化，请在应用前核对新计划。

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Ensemblr 0.2 仍在运行

# Explains the blocked state.
cutover-blocked-detail = 请退出 Ensemblr 0.2，然后重新检查。

# Headline when there is nothing to move.
cutover-empty = 没有可添加的项目

# Explains the empty state.
cutover-empty-detail = 你仍可以应用此计划，完成对该文件夹的核对。

# Headline when the scan failed.
cutover-failed = Ensemblr 未能完成核对

# Headline after the plan ran.
cutover-applied = 核对完成

# Headline when everything was already moved.
cutover-repeated = 没有接管新的项目、工作区或会话。

# Button that scans again.
cutover-try-again = 重新检查

# Why a ready plan can't run yet, beside its button.
cutover-only-release = 只有已安装的 Ensemblr 才能执行此操作。

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = 正在等待 Ensemblr 守护进程。

# Summary row label.
cutover-projects = 项目

# Summary row label.
cutover-workspaces = 工作区

# Summary row label.
cutover-sessions = 可恢复的会话

# Summary row label: items left behind.
cutover-skipped = 保留在 Ensemblr 0.2

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = 不沿用

# A row's verdict before a run: the item will be moved.
cutover-adopt = 将添加

# A row's verdict once cutover ran.
cutover-adopted = 已添加

# A row's verdict: the item is already here.
cutover-already-present = 已存在

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = 已添加 { $projects } 个项目、{ $workspaces } 个工作区和 { $sessions } 个可恢复的会话。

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

# Heading for confirming the suggested root folder.
cutover-root-title = 确认根文件夹

# Why the folder needs confirmation.
cutover-root-detail = 请确认 Ensemblr 0.2 使用的文件夹。若选择其他文件夹，0.2 仍会使用原来的位置。

# Explains why the folder picker is unavailable.
cutover-environment-root = 此文件夹由环境变量指定。

# What Apply changes and what to close before continuing.
cutover-before-apply = 点击「应用」后才会进行更改。Ensemblr 不会改动 0.2 的数据库或工作区文件。继续前请退出 Ensemblr 0.2。

# Explains which root Ensemblr uses after Apply.
cutover-root-after-apply = 应用计划后，即使没有内容可导入，Ensemblr 也会将此文件夹用作根文件夹。
cutover-fixed-root-recovery = Ensemblr 无法使用此根文件夹。请更改指定该文件夹的环境变量，然后重启 Ensemblr 及其守护进程。

# Confirms the proposed folder and checks it.
cutover-confirm-root = 确认文件夹

# Opens the folder picker.
cutover-change-root = 选择其他文件夹

# Returns to the root selection step.
cutover-review-root = 更换文件夹

# The proposed folder does not exist.
cutover-root-missing = Ensemblr 找不到此文件夹。请先恢复文件夹，再确认。

# The confirmed folder was replaced during Apply.
cutover-root-changed = 应用期间此文件夹被替换。

# Some evidence about the old installation could not be read.
cutover-evidence = Ensemblr 未能检查 0.2 安装中的部分内容。请确认文件夹，查看可以接管的内容。

# Recovery when some of the requested changes may already be in place.
cutover-review-again = 部分更改可能已生效。你可以安全地重新检查并核对新计划。
cutover-root-interrupted = 部分更改可能已经生效。请确认文件夹并查看新计划。继续前请退出 Ensemblr 0.2。0.2 的数据库和工作区文件会保持原样。

# Opens the confirmation for turning off future offers.
cutover-decline = 不再提示

# Heading of the permanent decline confirmation.
cutover-decline-title = 不再提示进行此核对？

# Explains how to open the review manually after declining.
cutover-decline-detail = 你仍可在应用菜单或命令面板中选择「从 Ensemblr 0.2 迁移…」来打开它。

# Turns off future offers.
cutover-decline-confirm = 不再提示

# Closes the permanent decline confirmation.
cutover-cancel = 取消

# Heading of the settings section.
cutover-settings = 设置

# The same settings file is already in use.
cutover-settings-shared = 两个版本使用同一个设置文件。现有设置已生效。
cutover-settings-source = Ensemblr 0.2 的设置文件
cutover-settings-destination = 此版本的设置文件

# Explains why imported executable settings need review.
cutover-settings-run-later = 导入的脚本、命令及可执行文件路径可能会在之后用于执行。请在应用前检查这些值。

# Heading for settings that will be imported.
cutover-settings-imported = 将导入的设置

# Heading for settings already set in the destination.
cutover-settings-kept = 已设定的设置

# Heading for settings the plan will skip.
cutover-settings-skipped = 将跳过的设置

# A managed setting needs separate setup.
cutover-settings-managed = 受管理的设置。请在此版本中单独设置。

# This version cannot use the value.
cutover-settings-invalid = 此版本无法使用这个值。

# An existing setting conflicts with the proposed value.
cutover-settings-conflict = 与已在使用的设置冲突。

# Counts of Projects, Workspaces and resumable Sessions found.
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

# Counts by outcome before or after Apply.
cutover-outcome-summary = { $adopt } { $tense ->
        [applied] 已添加
       *[review] 将添加
    } · { $present } 已存在 · { $skipped } 保留在 0.2 · { $omitted } 不沿用{ $unknown ->
        [0] { "" }
        [one] { " · " }还有 { $unknown } 类不沿用，数量未知
       *[other] { " · " }还有 { $unknown } 类不沿用，数量未知
    }

# Heading for settings imported by Apply.
cutover-settings-imported-done = 已导入的设置

# Heading for settings skipped by Apply.
cutover-settings-skipped-done = 已跳过的设置
