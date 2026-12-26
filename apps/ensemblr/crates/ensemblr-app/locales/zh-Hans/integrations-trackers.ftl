## Builder C's words (ADR 0115): the Backlog's and the Workspaces from issues' codes, the Board's issue cards and toolbar, and the new Workspace dialog's Issues tab.

# What `failure` says. Case: no-linked-issue.
integrations-trackers-failure-no-linked-issue = 此工作区并非从事项创建。
# What `failure` says. Case: issue-not-taken.
integrations-trackers-failure-issue-not-taken = 该事项不属于此仓库。请选择其他仓库，或在设置 › { settings-rows-repository } › { settings-pane-issues } 中添加该事项所属的团队或项目。
integrations-trackers-failure-issue-links-unreadable = 无法读取在设置 › { settings-rows-repository } › { settings-pane-issues } 中为此仓库所做的选择。它不会接收任何事项，也无法在此计算机上更改。
# A change under Repository → Issues was refused, because it would have copied a list the settings file has a mistake in. $key is where, such as linear.projects.
integrations-trackers-failure-issue-links-file-unread = 未做任何更改：无法读取 .ensemblr/settings.toml 中的 { $key }。请在文件中更正后重试。
# The same for a settings file that doesn't parse at all.
integrations-trackers-failure-issue-links-file-unparseable = 未做任何更改：无法读取 .ensemblr/settings.toml。请更正该文件后重试。
# What `notice` says.
integrations-trackers-notice-team-key-ambiguous = { $organizations } 均使用团队标识 { $key }。请在设置 › { settings-rows-repository } › { settings-pane-issues } 中选择你要的团队。
# The toast after a dismissal.
integrations-trackers-dismissed = 已在本机待办中隐藏此事项。
# The source facet's choices. Case: all.
integrations-trackers-source-all = 所有事项
# The source facet's choices. Case: linear.
# Same as English.
integrations-trackers-source-linear = Linear
# The source facet's choices. Case: github.
# Same as English.
integrations-trackers-source-github = GitHub
# The source facet's choices. Case: gitlab.
# Same as English.
integrations-trackers-source-gitlab = GitLab
# The sort's choices. Case: priority.
integrations-trackers-sort-priority = 优先级
# The sort's choices. Case: updated.
integrations-trackers-sort-updated = 最近更新
# The Assignee filter with nobody chosen.
integrations-trackers-anyone = 所有人
# The Assignee filter's signed-in user.
integrations-trackers-me = 我
# The Assignee filter's nobody.
integrations-trackers-unassigned = 未分配
# The Assignee menu's heading over the people.
integrations-trackers-assignee = 负责人
# The issue view menu's heading over its sources.
integrations-trackers-source = 来源
# The issue view menu's heading over its sorts.
integrations-trackers-sort-by = 排序依据
# Refresh, the toolbar's.
integrations-trackers-refresh = 刷新事项
# The toolbar's Refresh tooltip with when the issues were last refreshed. $stamp says it.
integrations-trackers-refresh-stamped = 刷新事项 · { $stamp }
# The stamp before the sources answered once.
integrations-trackers-never-updated = 尚未更新
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-stale = 上次获取于 { $ago }
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-fresh = 更新于 { $ago }
# One banner: the sources folded, and why they couldn't be read.
integrations-trackers-banner-sources = { $count } 个来源
# One banner: the sources folded, and why they couldn't be read. Case: forge-missing. $forge is github or gitlab; gh and glab are the forges' command-line tools and stay as written.
integrations-trackers-banner-forge-missing = { $forge ->
    [gitlab] 无法读取{ $what }：尚未安装 glab。当前显示上次获取的事项。
   *[other] 无法读取{ $what }：尚未安装 gh。当前显示上次获取的事项。
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-not-authenticated. $forge is github or gitlab.
integrations-trackers-banner-forge-not-authenticated = { $forge ->
    [gitlab] 无法读取{ $what }：glab 尚未登录。当前显示上次获取的事项。
   *[other] 无法读取{ $what }：gh 尚未登录。当前显示上次获取的事项。
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-rate-limited. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-banner-forge-rate-limited = { $forge ->
    [gitlab] 无法读取{ $what }：GitLab 正在限制请求，请稍后重试。当前显示上次获取的事项。
   *[other] 无法读取{ $what }：GitHub 正在限制请求，请稍后重试。当前显示上次获取的事项。
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-failed. $forge is github or gitlab.
integrations-trackers-banner-forge-failed = { $forge ->
    [gitlab] 无法读取{ $what }：glab 执行失败，详情见日志。当前显示上次获取的事项。
   *[other] 无法读取{ $what }：gh 执行失败，详情见日志。当前显示上次获取的事项。
}
# One banner: the sources folded, and why they couldn't be read. Case: linear.
integrations-trackers-banner-linear = 无法读取{ $what }：Linear 未响应。当前显示上次获取的事项。
# A priority's name, Linear's scale.
integrations-trackers-priority-urgent = 紧急
# A priority's name, Linear's scale.
integrations-trackers-priority-high = 高
# A priority's name, Linear's scale.
integrations-trackers-priority-medium = 中
# A priority's name, Linear's scale.
integrations-trackers-priority-low = 低
# A priority's name, Linear's scale.
integrations-trackers-priority-no-priority = 无优先级
# The empty Backlog when no tracker is connected.
integrations-trackers-no-trackers = 暂无事项。请在设置中连接 Linear 或 Kaneo 账号，或添加 GitHub 或 GitLab 仓库。
# Where a card's issue comes from: its tracker, then its Linear project, else its team's key, or its GitHub repository's name, short enough to stay whole on a narrow card.
# Same as English.
integrations-trackers-origin = { $tracker } · { $place }
# The card menu's.
integrations-trackers-open-in-linear = 在 Linear 中打开
# The card menu's. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-open-in-forge = { $forge ->
    [gitlab] 在 GitLab 中打开
   *[other] 在 GitHub 中打开
}
# The card menu's.
integrations-trackers-create-workspace = 从事项创建工作区…
# The card menu's.
integrations-trackers-dismiss = 从待办中隐藏
# How to start work on a Board issue.
integrations-trackers-issue-card-tip = 双击卡片，或将其拖到「{ board-column-in-progress }」，即可创建工作区。
# A card waiting for its Workspace.
integrations-trackers-creating = 正在创建工作区…
# The repository choice's title.
integrations-trackers-choose-repository = 要使用哪个仓库？
# The Issues dialog's title.
integrations-trackers-picker-title = 从事项新建工作区
# Its repository picker's label.
# Its button.
integrations-trackers-picker-create = 创建工作区
# Its cancel button.
integrations-trackers-picker-cancel = 取消
# Its list with nothing in it.
integrations-trackers-picker-empty = 此仓库没有待开始的事项。
# Its list when the search matches nothing.
integrations-trackers-picker-no-match = 此仓库没有符合条件的待开始事项。
# Its list with no Project yet.
integrations-trackers-picker-no-project = 请先打开一个项目。
# Why no Workspace was made on another Machine. $machine is its name.
integrations-trackers-issue-not-signed-in = “{ $machine }”未登录此议题所属的账户，因此未在那里创建 Workspace。请在那里登录后重试。
# How many issues the picker lists.
integrations-trackers-picker-count = { $count } 个事项

# The chip of a linked issue from a tracker the app has no name for; keep it short.
integrations-trackers-linked-issue-label = 事项

# Same as English.
integrations-trackers-source-kaneo = Kaneo
integrations-trackers-open-in-kaneo = 在 Kaneo 中打开
integrations-trackers-kaneo-column = 列
integrations-trackers-kaneo-labels = 标签

integrations-trackers-kaneo-due = 截止日期
integrations-trackers-kaneo-no-due = 无截止日期
