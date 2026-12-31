## The sidebar's words: the nav, the rows' accessible names, the footer's health phrases, and the dialogs its rows open (phase 7, Builder B).

# The raised button at the top, and its menu's other two ways to add a Project (Open project… is [`OPEN_PROJECT`]).
sidebar-new-project = 新建项目
# Open repository: clones from GitHub, GitLab or any git address.
sidebar-open-hosted-project = 打开仓库…
# Quick start.
sidebar-quick-start = 快速开始…
# The search button's tooltip.
sidebar-search = 搜索项目和工作区
# The filter field's placeholder.
sidebar-filter-placeholder = 筛选项目和工作区
# The nav's rows.
sidebar-board = 看板
# History.
sidebar-history = 历史记录
# The Issues view, while a tracker account is connected.
# Same as English.
sidebar-issues = 事项
# Needs you.
sidebar-needs-you = 需要你处理
# The pinned group's header.
sidebar-pinned = 已置顶
# The Projects' header, below the pinned group.
sidebar-projects = 项目
# A Project header's + button's tooltip, naming the Project it adds to.
sidebar-new-in = 在 { $project } 中新建工作区
# A row's menu button.
sidebar-row-menu = 更多
# The empty sidebar.
sidebar-no-projects = 暂无项目。
# Its action.
sidebar-open-project = 打开项目
# New project's menu item that opens a folder.
sidebar-open-project-item = 打开项目…
# The folder picker's button.
sidebar-open-project-prompt = 打开
# A filter that matches nothing.
sidebar-no-matches = 没有匹配的项目或工作区。
# The footer's help button.
sidebar-shortcuts = 键盘快捷键
# The rename dialog.
sidebar-rename-title = 重命名工作区
# Its button.
sidebar-rename = 重命名
# Its note: what follows the name.
sidebar-rename-note = 此工作区创建的分支也会改用新名称。
# The archive dialog's title.
sidebar-archive-title = 归档 { $name }？
# Its body.
sidebar-archive-body = 工作树将被移除。历史记录会保留工作内容，供日后恢复。Git 忽略的文件会被删除，但 .context 和“要复制的文件”涵盖的文件除外。
# Its button.
sidebar-archive = 归档
# The delete dialog's title.
sidebar-delete-title = 删除 { $name }？
# Its body.
sidebar-delete-body = 归档的工作内容、工作树及其创建的分支都将永久删除。
# Its button.
sidebar-delete = 删除
# A Harness's name. Case: claude-code.
# Same as English.
sidebar-harness-claude-code = Claude Code
# A Harness's name. Case: codex.
# Same as English.
sidebar-harness-codex = Codex
# A Harness's name. Case: pi.
# Same as English.
sidebar-harness-pi = Pi
# Muse Code's name.
# Same as English.
sidebar-harness-muse = Muse Code
# A Harness's name. Case: fake.
sidebar-harness-fake = 测试智能体
# What a mark says to a screen reader and in its tooltip. Case: idle.
sidebar-mark-name-idle = 空闲
# What a mark says to a screen reader and in its tooltip. Case: working.
sidebar-mark-name-working = 工作中
# What a mark says to a screen reader and in its tooltip. Case: needs-approval.
sidebar-mark-name-needs-approval = 需要你批准
# What a mark says to a screen reader and in its tooltip. Case: needs-answer.
sidebar-mark-name-needs-answer = 有问题需要你回答
# What a mark says to a screen reader and in its tooltip. Case: needs-password.
sidebar-mark-name-needs-password = 需要你输入密码
# What a mark says to a screen reader and in its tooltip. Case: needs-review.
sidebar-mark-name-needs-review = 需要你审查计划
# What a mark says to a screen reader and in its tooltip. Case: needs-notification.
sidebar-mark-name-needs-notification = 需要你查看代理留下的消息
# What a mark says to a screen reader and in its tooltip. Case: finished.
sidebar-mark-name-finished = 已完成，未读
# A Workspace mark's tooltip for a failed Session: its `session`'s name ahead of what `said` says.
sidebar-session-failed = { $session }：{ $said }
# Where a Workspace's branch and pull request stand, in words. $forge is `github`, `gitlab` or `other`: a merge request on GitLab, a pull request elsewhere. $number is its number.
sidebar-git-name-number = { $forge ->
    [gitlab] 合并请求 !{ $number }
   *[other] 拉取请求 #{ $number }
}
# What a Workspace's pull request is called before its number is known. $forge is `github`, `gitlab` or `other`.
sidebar-git-name-pull-request = { $forge ->
    [gitlab] 合并请求
   *[other] 拉取请求
}
# Where a Workspace's branch and pull request stand, in words. Case: branch. $forge is `github`, `gitlab` or `other`.
sidebar-git-name-branch = { $forge ->
    [gitlab] 尚无合并请求
   *[other] 尚无拉取请求
}
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-draft = { $pr } · 草稿
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-open = { $pr } 已打开
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-checking = { $pr } 已打开 · 检查正在运行
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-failing = { $pr } 已打开 · 检查失败
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-conflicting = { $pr } 已打开 · 与基准分支冲突
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-ready = { $pr } 已打开 · 可合并
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-merged = { $pr } 已合并
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-closed = { $pr } 已关闭
# Where a Workspace's branch and pull request stand, in words. Case: done.
sidebar-git-name-done = 已归档
# The footer's phrase and each popover line's. Case: ready.
sidebar-health-ready = 就绪
# The footer's phrase and each popover line's. Case: checking.
sidebar-health-checking = 正在检查智能体
# The footer's phrase and each popover line's. Case: connecting.
sidebar-health-connecting = 正在连接
# The footer's phrase and each popover line's. Case: unreachable.
sidebar-health-unreachable = 守护进程未运行
# The footer's phrase and each popover line's. Case: incompatible.
sidebar-health-incompatible = 需要重启守护进程
# The footer's phrase and each popover line's. Case: no-agent.
sidebar-health-no-agent = 未安装智能体程序
# The footer's phrase and each popover line's.
sidebar-health-setup = { $setup } 需要修复
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-installed = 未安装 { $harness }
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-executable = 无法运行 { $harness }
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-version-unreadable = { $harness } 未报告版本
# The footer's phrase: the Harness is older than Ensemblr can run. harness: its name.
sidebar-health-harness-too-old = { $harness } 版本过旧
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-signed-in = { $harness } 尚未登录
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-no-models = { $harness } 未提供模型
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-timed-out = { $harness } 未响应
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-models-unreadable = 无法读取 { $harness } 的模型
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-installed = 未安装
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-executable = 无法运行
# A popover line's state for a Harness with a problem.
sidebar-line-state-version-unreadable = 未报告版本
# A Harness's state beside its name: older than Ensemblr can run.
sidebar-line-state-too-old = 版本过旧
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-signed-in = 未登录
# A popover line's state for a Harness with a problem.
sidebar-line-state-no-models = 未提供模型
# A popover line's state for a Harness with a problem.
sidebar-line-state-timed-out = 未响应
# A popover line's state for a Harness with a problem.
sidebar-line-state-models-unreadable = 无法读取模型
# What a popover line is about. Case: daemon.
sidebar-line-daemon = 守护进程
# A popover line's state, after its subject. Case: ready.
sidebar-line-state-ready = 就绪
# A popover line's state, after its subject. Case: checking.
sidebar-line-state-checking = 正在检查
# A popover line's state, after its subject. Case: connecting.
sidebar-line-state-connecting = 正在连接
# A popover line's state, after its subject. Case: unreachable.
sidebar-line-state-unreachable = 未运行
# A popover line's state, after its subject. Case: incompatible.
sidebar-line-state-incompatible = 版本不匹配
# A popover line's state, after its subject. Case: no-agent.
sidebar-line-state-no-agent = 均未安装
# A popover line's state, after its subject. Case: setup.
sidebar-line-state-setup = 需要修复
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script-port = { $script } 正在端口 { $port } 上运行
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script = { $script } 正在运行
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-shell = { $command } 正在 { $shell } 中运行
