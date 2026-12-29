## Linear's view, account and failure words.

# What `failure` says. Case: linear-client-id-missing.
integrations-linear-failure-linear-client-id-missing = 此构建版本尚未配置 Linear 应用。
# What `failure` says. Case: linear-not-connected.
integrations-linear-failure-linear-not-connected = 连接 Linear 以查看事项。
# What `failure` says. Case: linear-reconnect-required.
integrations-linear-failure-linear-reconnect-required = 请重新登录此 Linear 账户。
# What `failure` says. Case: linear-ambiguous-account.
integrations-linear-failure-linear-ambiguous-account = 多个组织中存在该事项。请选择一个组织。
# What `failure` says.
integrations-linear-failure-linear-not-found = Linear 中没有事项 { $issue }。
# What `failure` says. Case: linear-rate-limited.
integrations-linear-failure-linear-rate-limited = Linear 正在限制请求频率，请稍后重试。
# What `failure` says. Case: linear-permission-denied.
integrations-linear-failure-linear-permission-denied = Linear 拒绝了该更改。
# What `failure` says. Case: linear-unreachable.
integrations-linear-failure-linear-unreachable = 无法连接到 Linear。
# What `failure` says. Case: linear-sign-in-timed-out.
integrations-linear-failure-linear-sign-in-timed-out = 登录 Linear 超时。
# What `failure` says. Case: linear-sign-in-denied.
integrations-linear-failure-linear-sign-in-denied = Linear 登录遭拒。
# What `failure` says. Case: linear-sign-in-canceled.
integrations-linear-failure-linear-sign-in-canceled = 已取消登录 Linear。
# What `failure` says. Case: linear-sign-in-ports-busy.
integrations-linear-failure-linear-sign-in-ports-busy = 没有可供 Linear 登录使用的本地回调端口。
# What `failure` says. Case: linear-asset-host-refused.
integrations-linear-failure-linear-asset-host-refused = 该图片并非来自 Linear 的上传主机。
# Why an organization's issues didn't load, as the clause after its name. Case: reconnect-required.
integrations-linear-why-reconnect-required = 请在设置中重新登录
# Why an organization's issues didn't load, as the clause after its name. Case: rate-limited.
integrations-linear-why-rate-limited = Linear 正在限制请求频率
# Why an organization's issues didn't load, as the clause after its name. Case: permission-denied.
integrations-linear-why-permission-denied = Linear 拒绝了访问
# Why an organization's issues didn't load, as the clause after its name. Case: unreachable.
integrations-linear-why-unreachable = 无法连接到 Linear
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
integrations-linear-narrowed-account = { $organization }（{ $why }）
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
integrations-linear-narrowed = 无法从 { $who } 加载新事项。当前显示此前加载的事项。
# Loads the list again after some organizations failed.
integrations-linear-retry = 重试
# What `notice` says. Case: linear-narrowed.
integrations-linear-notice-linear-narrowed = 未能从所有组织加载新事项。当前显示此前加载的事项。
# What `notice` says. Case: linear-revoke-failed.
integrations-linear-notice-linear-revoke-failed = 此处的账户已移除，但 Linear 未确认撤销授权。
# What `notice` says. Case: linear-close-out-skipped.
integrations-linear-notice-linear-close-out-skipped = 此处尚未连接关联事项所属的组织，未移动该事项。
# Issues.
integrations-linear-issues = 事项
# Reset filters.
integrations-linear-reset-filters = 重置筛选条件
# Refresh's tooltip: what it reloads.
integrations-linear-refresh = 重新加载事项
# The search box's placeholder: what it searches.
integrations-linear-search = 搜索标题或编号
# While Linear's search answers and the loaded issues hold no match.
integrations-linear-searching = 正在搜索事项…
# The empty search's way out.
integrations-linear-clear-search = 清除搜索
# The list's words when `query` matches no issue.
integrations-linear-no-match = 没有与「{ $query }」匹配的事项。
# Connect.
integrations-linear-connect = 连接 Linear
# Disconnect.
integrations-linear-disconnect = 断开连接
# The question before a Linear organization is disconnected.
integrations-linear-disconnect-title = 断开与此 Linear 组织的连接？
# What disconnecting removes.
integrations-linear-disconnect-body = 本机将移除对应的令牌和缓存的事项。
# Reconnect.
integrations-linear-reconnect = 重新连接
# The open issue's Edit, beside its title.
integrations-linear-edit-issue = 编辑事项
# The open issue's way to its page on Linear, beside Edit.
integrations-linear-open-in-linear = 在 Linear 中打开
# Loading.
integrations-linear-loading = 正在加载事项…
# Empty.
integrations-linear-empty = 没有符合这些筛选条件的事项。
# Above the open issue when it replaces the list in a narrow window.
integrations-linear-back = 返回事项列表
# Pick.
integrations-linear-pick = 选择事项以查看详情。
# Comments.
integrations-linear-comments = 评论
# Description.
integrations-linear-description = 描述
# Priority.
integrations-linear-priority = 优先级
# Accounts.
# Same as English.
integrations-linear-accounts = Linear
# Accounts line.
integrations-linear-accounts-line = 已连接的组织。在 { settings-rows-repository } › { settings-pane-issues } 中选择哪些事项属于某个仓库。
# The connect row's name while no account is listed.
integrations-linear-not-connected = 尚未连接 Linear 账户
# All organizations.
integrations-linear-all-organizations = 所有组织
# Organization.
# All teams.
integrations-linear-all-teams = 所有团队
# Team.
integrations-linear-team = 团队
# Any assignee.
integrations-linear-any-assignee = 不限负责人
# Assigned to me.
integrations-linear-assigned-to-me = 分配给我
# Unassigned.
integrations-linear-unassigned = 未分配
# State.
integrations-linear-state = 状态
# The state filter with none chosen.
integrations-linear-all-states = 所有状态
# A workflow type's name, where Linear's own state name isn't known. Case: triage.
integrations-linear-state-triage = 待分流
# A workflow type's name, where Linear's own state name isn't known. Case: backlog.
integrations-linear-state-backlog = 待办
# A workflow type's name, where Linear's own state name isn't known. Case: unstarted.
integrations-linear-state-unstarted = 未开始
# A workflow type's name, where Linear's own state name isn't known. Case: started.
integrations-linear-state-started = 已开始
# A workflow type's name, where Linear's own state name isn't known. Case: completed.
integrations-linear-state-completed = 已完成
# A workflow type's name, where Linear's own state name isn't known. Case: canceled.
integrations-linear-state-canceled = 已取消
# A workflow type's name, where Linear's own state name isn't known. Case: open.
integrations-linear-state-open = 未关闭
# Assignee.
integrations-linear-assignee = 负责人
# No states.
integrations-linear-no-states = 尚无已知状态
# Title.
integrations-linear-title = 标题
# Writes the title and the description, then leaves editing.
integrations-linear-save = 保存
# Leaves editing, dropping what wasn't saved.
integrations-linear-cancel = 取消
# The issue window's label. Case: window.
integrations-linear-scope-window = 最近
# The issue window's label. Case: started.
integrations-linear-scope-started = 已开始
# The issue window's label. Case: unstarted.
integrations-linear-scope-unstarted = 未开始
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-urgent = 紧急
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-high = 高
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-medium = 中
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-low = 低
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-no-priority = 未设置优先级
# An issue with no description.
integrations-linear-no-description = 没有描述。
# No comments.
integrations-linear-no-comments = 还没有评论。
# An issue in no Linear project.
integrations-linear-no-project = 没有 Linear 项目
# Why Connect Linear is off with no OAuth app.
integrations-linear-no-client-id = 此构建版本未配置用于登录的 Linear 应用。请在 config.json 中将 app.linear.clientId 设为你的 Linear OAuth 应用客户端 ID。
# The Connect button while the sign-in starts.
integrations-linear-starting = 正在启动…
# Why Connect Linear is off with no secret store.
integrations-linear-store-first = 请先在上方选择机密存储方式。
# An organization whose token lapsed.
integrations-linear-reconnect-required = 需要重新连接
# An account that signs in fine.
integrations-linear-connected = 已连接
# Stops a sign-in under way.
integrations-linear-cancel-sign-in = 取消登录
# An organization's line: who is signed in, and its state.
integrations-linear-signed-in-as = 已登录为 { $viewer } · { $state }
# An account row's line: who signed in, its state, and why Reconnect is off when it is.
integrations-linear-account-line-blocked = 已登录为 { $viewer } · { $state }。{ $why }
# The Settings row's title: Linear's Work on issue → Custom script opening an issue here.
integrations-linear-script-title = 从 Linear 处理事项
# The row's words while Linear's coding tools file is read.
integrations-linear-script-checking = 正在读取 Linear 的编码工具文件…
# The row's words when Linear's file has no Work on issue command.
integrations-linear-script-missing = 设置 Linear 的 Work on issue → Custom script，即可在新的工作区中打开事项，并把事项放进草稿。
# The row's words when Linear's file runs this install.
integrations-linear-script-ensemblr = 脚本已安装。
# The row's words when Linear's file runs an Ensemblr at another path.
integrations-linear-script-other-ensemblr = Linear 的 Custom script 运行的是位于 { $path } 的 Ensemblr。请更新，让它运行当前这个。
# The row's words when Linear's file runs another program's command.
integrations-linear-script-other = Linear 的 Custom script 运行的是 { $path }。请替换它，以便在这里打开事项。
# The row's words when Linear's file can't be read as JSON.
integrations-linear-script-unreadable = 位于 { $path } 的 Linear 编码工具文件无法按 JSON 读取，因此 Ensemblr 不会改动它。请修复或删除该文件，然后重新打开设置。
# The note that Custom script is also a switch in Linear's settings.
integrations-linear-script-turn-on = 请在 Linear 设置中启用 Custom script。
# The link to Linear's coding tools settings.
integrations-linear-script-open-linear = 打开 Linear 设置
# The row's button when Linear's file has no entry.
integrations-linear-script-set-up = 设置
# The row's button when the entry runs an Ensemblr at another path.
integrations-linear-script-update = 更新
# The row's button when the entry runs another command, and the confirmation's button.
integrations-linear-script-replace = 替换
# The row's button while the file is written.
integrations-linear-script-working = 正在写入…
# The question before another command is replaced.
integrations-linear-script-replace-title = 替换 Linear 的 Custom script？
# What replacing copies first and what it keeps.
integrations-linear-script-replace-body = Linear 的 Custom script 运行的是 { $path }。Ensemblr 会先把 Linear 的文件复制为 coding-tools.json.bak，再只替换 Work on issue 命令，文件里的其他内容保持不变。
# A toast: no connected organization has the issue Linear passed.
integrations-linear-script-refused-not-found = 已连接的 Linear 组织中没有 { $identifier }。
# A toast: the issue is in more than one connected organization.
integrations-linear-script-refused-ambiguous = 已连接的多个 Linear 组织都有 { $identifier }。请在事项视图中选择事项所属的组织，然后点击「{ integrations-linear-new-workspace }」。
# A toast: no Project fits the issue.
integrations-linear-script-refused-no-project = 没有项目适用于 { $identifier }。请在 Linear 中选择接收该事项的项目文件夹，或在设置 › { settings-rows-repository } › { settings-pane-issues } 中添加该事项所属的团队或项目。
# A toast: several Projects fit the issue, named.
integrations-linear-script-refused-several-projects = { $identifier } 适用于多个项目：{ $projects }。请在 Linear 中选择其中一个项目里的文件夹。
# A toast: several Projects fit the issue.
integrations-linear-script-refused-several-projects-unnamed = { $identifier } 适用于多个项目。请在 Linear 中选择其中一个项目里的文件夹。
# A toast: Linear's coding tools file can't be read and was left alone.
integrations-linear-script-refused-unreadable = Ensemblr 无法读取位于 { $path } 的 Linear 编码工具文件，已保持原样。
# A toast: another program's command is in Linear's file and was left alone.
integrations-linear-script-refused-other-command = Linear 的 Custom script 运行的是 { $path }，因此 Ensemblr 保持原样。请在设置 › 集成 › Linear 中替换它。

integrations-linear-open-integrations = 打开集成设置
integrations-linear-new-workspace = 新建工作区
# The Issues view's button when a live Workspace already holds the issue.
integrations-linear-open-workspace = 打开工作区
integrations-linear-apply-immediately = 更改立即生效
integrations-linear-open-in-view = 在事项视图中打开
integrations-linear-open-in-browser = 在浏览器中打开
integrations-linear-another-organization = 其他组织
integrations-linear-waiting-for-organization = 请在浏览器中选择 { $organization } 以重新连接。
integrations-issues-view-refused-project = 请在接收 { $identifier } 的项目中选择一个工作区，然后在此重试。可在设置 › { settings-rows-repository } › { settings-pane-issues } 中选择项目接收哪些事项。
integrations-issues-view-refused-several-projects = { $identifier } 适用于多个项目：{ $projects }。请在其中一个项目中选择工作区，然后在此重试。

integrations-linear-waiting = 正在等待设备群

integrations-linear-waiting-line = Linear 拒绝了此登录，而设备群中可能持有更新登录的一台计算机尚未回应。

integrations-linear-connect-again = 重新连接

integrations-linear-why-waiting = 正在等待设备群

integrations-linear-disconnect-body-fleet = 设备群中的每台计算机都将移除对应的令牌和缓存的事项。
integrations-linear-state-closed = 已关闭
integrations-issues-all-repositories = 所有仓库
integrations-issues-all-containers = 所有团队和仓库
integrations-issues-capped-one = { $repository } 只显示最近更新的 100 个未关闭事项。其余的可通过搜索找到。
integrations-issues-capped-many = { $count ->
   *[other] 有 { $count } 个仓库只显示最近更新的 100 个未关闭事项。其余的可通过搜索找到。
}
integrations-issues-read-only = 你无法更改此事项。
integrations-issues-picture = 图片
integrations-issues-repositories = { $count ->
   *[other] { $count } 个仓库
}
integrations-issues-saving = 正在保存…
integrations-issues-stale = 连接已断开，重新读取此事项后才能更改。你输入的内容会保留。
integrations-issues-replaced = 这个地址现在是另一个事项，因此无法在此打开或更改原来的事项。
integrations-issues-switched = 打开此事项后，账户已切换。要更改它，请切换回原账户，或重新打开此事项。
integrations-issues-switched-editing = 打开此事项后，账户已切换。要保存草稿，请切换回原账户；要重新开始，请按“取消”。
integrations-issues-search-capped-one = { $repository } 的匹配结果多于所显示的数量。请增加词语以缩小搜索范围。
integrations-issues-search-capped-many = { $count ->
   *[other] 有 { $count } 个仓库的匹配结果多于所显示的数量。请增加词语以缩小搜索范围。
}
integrations-issues-conflict-title = 其他人修改了标题。你的草稿已保留，再次保存会覆盖对方的修改。
integrations-issues-conflict-description = 其他人修改了描述。你的草稿已保留，再次保存会覆盖对方的修改。
integrations-issues-conflict-both = 其他人修改了标题和描述。你的草稿已保留，再次保存会覆盖对方的修改。
integrations-issues-current-title = { $forge ->
    [gitlab] GitLab 上现在的标题
   *[other] GitHub 上现在的标题
}
integrations-issues-current-description = { $forge ->
    [gitlab] GitLab 上现在的描述
   *[other] GitHub 上现在的描述
}
integrations-issues-dropped = { $field ->
    [title] 新标题未被接受。
    [description] 新描述未被接受。
    [state] 状态更改未被接受。
   *[assignee] 负责人更改未被接受。
}
integrations-issues-failure-unknown-repository = 此事项不在这里任何项目的仓库中。
integrations-issues-failure-not-found = 此事项已不存在。
integrations-issues-failure-not-an-issue = 这不是事项。
integrations-issues-failure-denied = 你无权更改此事项。
integrations-issues-failure-sign-in-changed = 打开此事项后，账户已切换。
integrations-issues-failure-unread-missing = { $forge ->
    [gitlab] 尚未安装 glab。
   *[other] 尚未安装 gh。
}
integrations-issues-failure-unread-signed-out = { $forge ->
    [gitlab] glab 尚未登录。
   *[other] gh 尚未登录。
}
integrations-issues-failure-unread-limited = { $forge ->
    [gitlab] GitLab 正在限制请求。请稍后再试。
   *[other] GitHub 正在限制请求。请稍后再试。
}
integrations-issues-failure-unread-failed = { $forge ->
    [gitlab] glab 运行失败，原因见其日志。
   *[other] gh 运行失败，原因见其日志。
}
