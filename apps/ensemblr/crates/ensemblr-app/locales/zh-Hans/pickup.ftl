## Issue pickup in Repository → Scripts (ADR 0275): its rows, its Add and Edit dialog, the ready marker's menu and a run's record. Tracker names, branches, Workspace names, spans and file names stay as written.

# The section's title.
pickup-title = 事项自动接手
# What the section is for.
pickup-intro = 启动智能体处理已就绪的事项。
pickup-empty = 此项目不自动接手事项。
pickup-loading = 正在读取自动接手设置…
# Button that opens the dialog for a new pickup.
pickup-add = 添加自动接手
pickup-edit = 编辑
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
pickup-scope-linear-teams = Linear 团队
pickup-scope-linear-teams-hint = 也决定此处待办列表显示哪些 Linear 事项。
pickup-scope-linear-teams-all = 这些项目的所有团队
pickup-scope-linear-projects = Linear 项目
pickup-scope-linear-projects-all = 这些团队的所有项目
pickup-scope-kaneo-projects = Kaneo 项目
# A list of teams or projects with nothing in it. $tracker is Linear or Kaneo.
pickup-scope-none = 无：不自动接手 { $tracker } 事项
pickup-scope-add-team = 添加团队
pickup-scope-add-linear-project = 添加 Linear 项目
pickup-scope-add-kaneo-project = 添加 Kaneo 项目
# Tooltip of a chip's × button. $name is the team or project.
pickup-scope-remove-tip = 移除 { $name }
# Under a list that the Workspace changes. $entries is the list on the base branch.
pickup-scope-merged = 基准分支上：{ $entries }
pickup-scope-merged-none = 基准分支上：无
# Under a list of the file that isn't used, because the user picked links for the tracker in Repository → Issues. $tracker is Linear or Kaneo.
pickup-scope-picked = 未使用：改用在“{ settings-pane-issues }”中为 { $tracker } 所做的选择。
pickup-scope-from-app = 在“{ settings-pane-issues }”中选择。
# Tooltip of a chip no connected account knows.
pickup-scope-unknown = 没有已连接的账号包含此项。
pickup-scope-repository = 仓库

# Before the ready status or label of a row, which follows it.
pickup-row-marked = 带有以下标记的事项
# $active is how many picked-up Sessions are at work, $limit how many are allowed.
pickup-row-at-work = { $active } / { $limit } 个正在处理
# $limit is the most Sessions at once, 1 to 10.
pickup-row-at-most = 同时最多 { $limit } 个
pickup-row-batched = 所有已就绪的事项共用一个会话
pickup-row-unbatched = 每个事项一个会话
# $ago is a span such as 4m. $started and $left are counts of issues.
pickup-row-latest = 最近一次在 { $ago } 前：启动 { $started } 个，跳过 { $left } 个
# $ago is a span such as 4m.
pickup-row-latest-none = 最近一次在 { $ago } 前：没有已就绪的事项
pickup-row-latest-checked = 最近一次在 { $ago } 前：检查了能否归档
pickup-row-changed = 状态或提示词在开启后发生了变化。请检查并重新开启。
# Under a pickup that is off because what is picked under Repository → Issues is no longer what it was when the user turned it on.
pickup-row-links-changed = 在“{ settings-pane-issues }”中所做的选择在开启后发生了变化。请检查并重新开启。
pickup-repository-changed = 开启时事项来自 { $approved }，现在来自 { $now }。如需使用，请重新开启。
pickup-repository-gone = 开启时事项来自 { $approved }，现在不读取任何仓库。请重新开启。
pickup-repository-new = 开启时未读取任何仓库，现在事项来自 { $now }。如需使用，请重新开启。
pickup-row-not-merged = 尚未合并
# Over the keys the Workspace changes. $branch is the Workspace's branch.
pickup-row-after-merge = { $branch } 合并后：
# A pickup the Workspace removes. $branch is its branch.
pickup-row-removed = { $branch } 会移除此项。合并前仍会运行。
# Tooltip of the switch of a pickup that isn't merged.
pickup-row-switch-not-merged = 请先合并：仅运行基准分支上的配置。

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
pickup-form-status = 就绪状态
pickup-form-label = 就绪标签
pickup-form-status-or-label = 就绪状态或标签
pickup-form-prompt = 提示词
pickup-form-prompt-hint = 事项链接会添加在其后。
# Field label: how often it looks for issues.
pickup-form-every = 运行间隔
# Field label: the most Sessions at once.
pickup-form-at-most = 最多
# After the At most field.
pickup-form-at-most-unit = 个事项同时处理
pickup-form-at-most-unit-batched = 个会话同时运行
pickup-form-batch = 合并处理已就绪的事项
pickup-form-batch-help = 由一个会话处理所有已就绪的事项，每次最多 { $count } 个。
# $workspace is the Workspace whose settings.toml is written.
pickup-form-saved-in = 保存到 { $workspace }。该分支合并后才会生效。
pickup-form-turns-off = 合并后会关闭，直到你重新开启。
pickup-form-stale = 打开此对话框后，文件已更改。请关闭后重新打开。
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
pickup-remove-body-unmerged = 将从 { $workspace } 的 settings.toml 中移除。
pickup-remove-ok = 移除

pickup-run-show = 查看运行
# $name is the pickup.
pickup-run-title = { $name } 的最近一次运行
pickup-run-started = 已启动
pickup-run-left-out = 已跳过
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