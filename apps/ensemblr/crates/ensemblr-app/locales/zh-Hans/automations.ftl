## Every word of a Project's automations (ADR 0250): the section's rows, their refusals and the lines that name an automation elsewhere.

# The Automations section's title.
automations-title = 自动化

# What the section is for, under its title.
automations-intro = 此项目的 .ensemblr/settings.toml 所声明的命令。开启后，每条命令按其间隔运行。

# The Project declares no automation.
automations-empty = 此项目没有声明自动化。

# The automations are on their way.
automations-loading = 正在读取自动化…

# An automation that has no run to show yet.
automations-never-ran = 尚未运行

# An automation's command changed while the section was open. $name is the automation.
automations-notice-changed = 查看期间，{ $name } 发生了变化。现显示它当前运行的内容；开启前请先检查。

# The Project's automation checkout couldn't be updated. $reason is the daemon's reason.
automations-fetch-error = 无法更新项目的自动化检出：{ $reason }

# How often an automation fires. $every is a span such as 15m.
automations-every = 每 { $every }

# How long a run may take before it is stopped. $timeout is a span such as 1h.
automations-timeout = { $timeout } 后停止

# State chip: the automation is off.
automations-state-off = 已关闭

# State chip: the automation is on.
automations-state-on = 已开启

# State chip: the declared command is not the one that was turned on.
automations-state-changed = 已变更

# State chip: the latest run failed.
automations-state-failing = 失败中

# Why a changed automation does not run.
automations-changed-reason = 命令在你开启后发生了变化。请再次开启才能运行。

# When the next run is due. $span is the time from now, such as 12m.
automations-next-due = 下次运行：{ $span } 后

# A run's outcome: waiting in the Compute queue.
automations-outcome-queued = 排队中

# A run's outcome: running now.
automations-outcome-running = 运行中

# A run's outcome: it succeeded.
automations-outcome-succeeded = 成功

# A run's outcome: it failed.
automations-outcome-failed = 失败

# A run's outcome: it ran out of time.
automations-outcome-timed-out = 已超时

# A run's outcome: it was cancelled.
automations-outcome-cancelled = 已取消

# A run's outcome: the checkout couldn't be fetched, so nothing ran.
automations-outcome-fetch-failed = 获取失败

# The latest run. $outcome is its outcome, $span how long ago, such as 3h.
automations-last-run = { $outcome } · { $span }前

# The latest run, with the code its command exited with. $outcome, $span, $code.
automations-last-run-exit = { $outcome } · { $span }前 · 退出码 { $code }

# The switch's label and tooltip. $name is the automation.
automations-switch = 按间隔运行 { $name }

# Opens the latest run's log.
automations-show-log = 查看日志

# Runs an automation now.
automations-run-now = 立即运行

# Run now's tooltip while it can run.
automations-run-now-go = 立即运行它

# Run now's tooltip while the automation is off.
automations-run-now-off = 请先开启。

# Run now's tooltip while the command changed.
automations-run-now-changed = 它运行的内容已变化。请先再次开启。

# Run now's tooltip while a run holds the Project.
automations-run-now-busy = 有运行占用着此项目。请等它结束。

# The log panel's title. $name is the automation.
automations-log-title = { $name } 的最近一次运行

# The log is on its way.
automations-log-loading = 正在读取日志…

# The run wrote nothing.
automations-log-empty = 这次运行没有写入任何内容。

# Only the end of the log is shown.
automations-log-truncated = 日志已截断：仅显示末尾部分。

# Closes the log panel.
automations-log-close = 关闭

# What a Session an automation's run started says of its start. $name is the automation.
automations-started-by = 由自动化 { $name } 启动

# What a compute-queue job of an automation is for, in place of a Workspace's name.
automations-job-place = 自动化 { $project }/{ $automation }

# The title of a compute-queue job of an automation, in place of the label a Workspace job carries.
automations-job-title = 自动化 { $automation }

# The daemon refused: no such automation. $name.
automations-failure-unknown = 未声明自动化 { $name }。

# The daemon refused: the automation checkout isn't ready. $reason.
automations-failure-no-checkout = 项目的自动化检出尚未就绪：{ $reason }

# The daemon refused: the command changed since it was shown. $name.
automations-failure-command-changed = { $name } 在显示之后发生了变化。
automations-failure-repository-unknown = 无法确定 { $name } 要读取的仓库，因此未开启。{ $reason }

# The daemon refused: the automation is off. $name.
automations-failure-off = { $name } 已关闭。请先开启。

# The daemon refused: the command changed since it was turned on. $name.
automations-failure-changed = { $name } 运行的内容在开启之后发生了变化。请再次开启。

# The daemon refused: a run holds the Project. $running is the automation that runs.
automations-failure-busy = { $running } 的运行占用着此项目。请等它结束。

# The daemon refused: no such run.
automations-failure-unknown-run = 该运行已不存在。

# The daemon refused: its store of automations failed.
automations-failure-store-failed = Ensemblr 无法读取或写入自动化的状态。

# Run now's tooltip and refusal: another Machine runs automations. $machine is it.
automations-held-elsewhere = 仅在 { $machine } 上运行。

# The same, and a switch's tooltip: no Machine is chosen.
automations-held-none = 请先选择运行自动化的计算机。

# Run now's tooltip and refusal: the selected Machine waits. $stopping are the names.
automations-held-waiting = 正在等待 { $stopping } 停止。

# Run now's tooltip and refusal: the Machine hasn't asked its Fleet yet.
automations-held-asking = 它会先询问设备群。请稍后再试。

# Run now's tooltip and refusal: the Machine is leaving its Fleet.
automations-held-leaving = 此计算机正在退出它的设备群。

# Run now's tooltip and refusal, the selected Machine's row and the Fleet's card: members don't admit it. $machine is the selected one, $machines the members.
automations-held-turned-away = { $machines } 不接受 { $machine } 的连接，因此 { $machine } 不会启动任何自动化。请在 { $machines } 上检查 { $machine } 是否已从设备群移除。不会再回来的计算机可以从设备群移除。

# The daemon refused: the selection changed while the question was open.
automations-failure-selection-changed = 选择在此期间已改变，因此未做任何操作。

# The daemon refused: the key names no member.
automations-failure-not-a-member = 那台计算机已不在你的设备群中。
