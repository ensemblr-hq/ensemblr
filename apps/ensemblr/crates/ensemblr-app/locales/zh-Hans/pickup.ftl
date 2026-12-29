## Issue pickup in Repository → Automations (ADR 0275): its rows, its Add and Edit dialog, the ready marker's menu and a run's record. Tracker names, branches, Workspace names, spans and file names stay as written.

# The section's title.
# What the section is for.
# Button that opens the dialog for a new pickup.
# Menu item of a row.
pickup-remove = 移除…
# Menu item on a pickup the Workspace removes: puts the block back.
pickup-keep = 保留
# Button that opens the menu of statuses and labels.
pickup-choose = 选择
# Tooltip of a row's ⋯ button.
pickup-more = 更多
# A refused write: somebody else changed settings.toml meanwhile.
pickup-file-changed = 文件在读取后发生了变化，未保存任何内容。请重新修改。
pickup-file-unwritable = 未保存任何内容。写入会丢失 settings.toml 中的部分内容，请直接在文件中修改。

# The card of teams and projects whose issues are picked up.
pickup-scope-title = 事项来源
# A list of teams or projects with nothing in it. $tracker is Linear or Kaneo.
pickup-scope-none = 无：不自动接手 { $tracker } 事项
# Tooltip of a chip's × button. $name is the team or project.
# Under a list that the Workspace changes. $entries is the list on the base branch.
# Under a list of the file that isn't used, because the user picked links for the tracker in Repository → Issues. $tracker is Linear or Kaneo.
# Tooltip of a chip no connected account knows.

# Before the ready status or label of a row, which follows it.
# $active is how many picked-up Sessions are at work, $limit how many are allowed.
pickup-row-at-work = { $active } / { $limit } 个正在处理
# $limit is the most Sessions at once, 1 to 10.
pickup-row-at-most = 同时最多 { $limit } 个
pickup-row-batched = 所有已就绪的事项共用一个会话
pickup-row-unbatched = 每个事项一个会话
# $ago is a span such as 4m. $started and $left are counts of issues.
# $ago is a span such as 4m.
# Under a pickup that is off because what is picked under Repository → Issues is no longer what it was when the user turned it on.
pickup-repository-changed = 开启时事项来自 { $approved }，现在来自 { $now }。如需使用，请重新开启。
pickup-repository-gone = 开启时事项来自 { $approved }，现在不读取任何仓库。请重新开启。
pickup-repository-new = 开启时未读取任何仓库，现在事项来自 { $now }。如需使用，请重新开启。
# Over the keys the Workspace changes. $branch is the Workspace's branch.
pickup-row-after-merge = { $branch } 合并后：
# A pickup the Workspace removes. $branch is its branch.
pickup-row-removed = { $branch } 会移除此项。合并前仍会运行。
# Tooltip of the switch of a pickup that isn't merged.

pickup-skip-linear = 不自动接手 Linear 事项：请至少指定一个团队或项目。
pickup-skip-kaneo = 不自动接手 Kaneo 事项：请至少指定一个项目。
# $tracker is Linear or Kaneo. The pick made in Repository → Issues is damaged on that Machine.
pickup-skip-links-unreadable = 不自动接手 { $tracker } 事项：无法读取在“{ settings-pane-issues }”中所做的选择。
# $key is a Linear team's key.
pickup-skip-team-ambiguous = { $key } 在多个 Linear 组织中代表团队，因此已跳过。请从列表中选择正确的团队。
# $key is a Kaneo project's key.
pickup-skip-project-ambiguous = { $key } 在多个 Kaneo 组织中代表项目，因此已跳过。请从列表中选择正确的项目。
pickup-forge-unknown = 无法识别该仓库的代码托管平台。如果只使用 Linear 或 Kaneo，请设置 git.forge = "none"。
pickup-skip-unknown-link = 已连接的 { $tracker } 账户中没有 { $name }，因此不会从中接手事项。
pickup-skip-unknown-marker = 不存在名为 { $marker } 的标签或未关闭状态（{ $trackers }），因此没有就绪的事项。

pickup-form-add-title = 添加事项自动接手
# $name is the pickup.
pickup-form-edit-title = 编辑 { $name }
pickup-form-name = 名称
pickup-form-status = 接手处于此状态的事项
pickup-form-label = 接手带有此标签的事项
pickup-form-status-or-label = 接手具有此状态或标签的事项
pickup-form-prompt = 提示词
pickup-form-prompt-hint = 事项链接会添加在其后。
# Field label: how often it looks for issues.
pickup-form-every = 运行间隔
# Field label: the most Sessions at once.
pickup-form-at-most = 最多
# After the At most field.
pickup-form-at-most-unit = 个事项同时处理
pickup-form-at-most-unit-batched = 个会话同时运行
pickup-form-batch-help = 每次最多 { $count } 个。
# $workspace is the Workspace whose settings.toml is written.
pickup-form-saved-in = 将保存到 { $workspace }。该分支合并后生效。
pickup-form-add = 添加
pickup-form-save = 保存
pickup-form-saving = 正在保存…

pickup-problem-name = 请使用字母、数字和连字符，最多 64 个字符。
pickup-problem-name-taken = 其他自动化已使用此名称。
pickup-problem-marker = 请输入状态或标签。
pickup-problem-prompt = 请输入提示词。
pickup-problem-goal = 提示词不能是 /goal 命令。只有你能设置目标。
pickup-problem-every = 请输入整数并附上 s、m 或 h，例如 15m。
pickup-problem-every-short = 最短间隔为 1m。
pickup-problem-at-most = 请输入 1 到 10 之间的数字。

# A group of the ready marker's menu. $forge is GitHub or GitLab.
pickup-choices-labels = { $forge } 标签
pickup-choices-reading = 正在读取状态…
pickup-choices-reading-labels = 正在读取标签…
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-choices-failed = 现在无法读取 { $tracker }。仍可手动输入名称。
pickup-choices-no-team = 请先指定团队。
pickup-choices-no-project = 请先指定项目。
# $tracker is Linear or Kaneo. Every link was removed under Repository → Issues, which counts instead of the file.
pickup-choices-none-picked = 不自动接手 { $tracker } 事项：在“{ settings-pane-issues }”中未选择任何内容。
pickup-choices-no-status = { $tracker } 中没有此名称的未关闭状态。
pickup-choices-no-label = { $tracker } 中没有此名称的标签。
# $teams is a list of team or project keys.
pickup-choices-partly = 并非所有团队都有：{ $teams } 中缺少此项。
pickup-choices-partly-projects = 并非所有项目都有：{ $projects } 中缺少。

pickup-remove-title = 移除 { $name }？
# $workspace is the Workspace whose settings.toml is written.
pickup-remove-body = 将从 { $workspace } 的 settings.toml 中移除。该分支合并前，自动接手仍会运行。
pickup-remove-body-unmerged = 这会将它从 { $workspace } 的 settings.toml 中移除。
pickup-remove-ok = 移除

# A reason issues were left out; their identifiers follow it.
pickup-run-taken = 已有工作区
pickup-run-over-limit = 超出上限
# $reason says why.
pickup-run-not-created = 未创建其工作区：{ $reason }
pickup-run-interrupted = 启动前已停止
# After the first identifiers of a long list.
pickup-run-more = 以及另外 { $count } 个
pickup-run-more-left-out = { $count ->
       *[other] 另有 { $count } 个事项被跳过。
    }
pickup-run-none-ready = 没有已就绪的事项。
pickup-run-archive-check = 已检查完成的工作区能否归档。新事项等到下一个间隔。
pickup-run-looking = 正在查找已就绪的事项…
# After an issue whose agent never started. $reason says why.
pickup-run-not-started = 其智能体未启动：{ $reason }
pickup-run-starting = 正在启动其智能体…
# Where an issue's Workspace name would be once it is gone.
pickup-run-gone = 工作区已移除
pickup-run-archived = { $workspace }（已归档）
pickup-run-not-connected = 尚未在那里登录 { $tracker }。
pickup-run-truncated = { $tracker } 的事项数量超过单次运行的读取上限。
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-run-unread = 无法读取 { $tracker }。
# $tool is gh or glab.
pickup-run-unread-missing = 无法读取 { $tracker }：未安装 { $tool }。
pickup-run-unread-signed-out = 无法读取 { $tracker }：{ $tool } 尚未登录。
pickup-run-unread-limited = 无法读取 { $tracker }：正在限制请求。
# Same as English.
pickup-form-marker-example = Ready for agent
pickup-form-saved-new = 将保存到新工作区。其分支合并后生效。
