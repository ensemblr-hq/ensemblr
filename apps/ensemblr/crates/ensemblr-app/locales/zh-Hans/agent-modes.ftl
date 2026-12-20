## Builder A's words (phase 11): the Plan and AFK toggles and their tooltips, the review bar, the Plan card, and the compute queue's panel.

# The Plan Mode toggle.
agent-modes-plan = 计划模式
# The AFK toggle.
agent-modes-afk = 离开模式
# What Plan Mode does, in the toggle's tooltip (Ensemblr 0.2 ADR 0060: name the behaviour).
agent-modes-plan-does = 智能体只读取和制定计划。批准后才可写入。
# What AFK does.
agent-modes-afk-does = 无需询问你即可工作。会创建拉取请求或合并请求，但从不合并。
# The review bar while a plan waits.
agent-modes-plan-ready-titled = 计划待审查 · { $title }
# Why the draft can't be sent while a plan waits, and what happens to it.
agent-modes-locked = 等待你决定后才能发送。输入的内容会随批准一起发送。
# The review bar while the user refines the plan.
agent-modes-refining = 正在完善计划，请发送修改意见
# Opens the plan.
agent-modes-open-plan = 打开计划
# Open plan's tooltip.
agent-modes-open-plan-does = 查看完整计划
# Approves the plan.
agent-modes-approve = 批准
# Approve's tooltip.
agent-modes-approve-does = 关闭计划模式，由智能体执行计划
# Asks for changes.
agent-modes-refine = 完善
# Refine's tooltip.
agent-modes-refine-does = 写下修改意见，由智能体重新修订计划
# Hands the plan to a new chat.
agent-modes-hand-off = 移交
# Hand off's tooltip.
agent-modes-hand-off-does = 在此工作区的新聊天中执行计划
# Hand off on this chat's model.
agent-modes-same-model = 相同模型
# The Plan card's revision.
agent-modes-revision = 第 { $revision } 版
# Under a cut plan.
agent-modes-show-more = 展开
# Under an opened plan.
agent-modes-show-less = 收起
# The timeline's line for a decision on the plan. Case: approved.
agent-modes-decided-approved = 你已批准计划
# The timeline's line for a decision on the plan. Case: refining.
agent-modes-decided-refining = 你已要求修改计划
# The timeline's line for a decision on the plan. Case: handed-off.
agent-modes-decided-handed-off = 你已将计划移交给新聊天
# The timeline's line for a decision on the plan. Case: dismissed.
agent-modes-decided-dismissed = 计划模式已关闭，计划已搁置
# The compute queue's panel.
agent-modes-queue = 计算队列
# The panel's count badge, as the screen reader says it.
agent-modes-jobs = { $count } 个作业
# A job that waits for a slot.
agent-modes-queued = 排队第 { $position } 位
# Runs a queued job now, past the slots.
agent-modes-start-now = 立即开始
# Cancels a job.
agent-modes-cancel = 取消
# Opens a job's log.
agent-modes-open-log = 打开日志
# A job's Workspace, `place`, on the Machine `machine` whose queue it is in, while the app has several Environments.
# Same as English.
agent-modes-on-machine = { $place } · { $machine }
# Show Compute Queue with nothing in it.
agent-modes-queue-empty = 计算队列中没有作业。
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-workspace = 文件位于其工作区内的 { $path }。
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-place = 文件位于 { $place } 中的 { $path }。

# A mode toggle's tooltip while the mode is on: its name, then what it does.
agent-modes-toggle-tip-on = { $name }：已开启。{ $does }
# A mode toggle's tooltip while the mode is off: its name, then what it does.
agent-modes-toggle-tip-off = { $name }：已关闭。{ $does }

# The review bar while a plan waits and has no title.
agent-modes-plan-ready-untitled = 计划待审查

# The job card the compute queue's rows open on hover.
# The job card's label for who queued the job.
agent-modes-card-queued-by = 加入者
# Who queued a job the user put in the queue themselves.
agent-modes-card-you = 你
# The job card's label for when the job was queued.
agent-modes-card-queued = 加入时间
# The job card's label for the job's Workspace.
agent-modes-card-workspace = 工作区
# Who queued a job an automation started, in the job card's Queued by row.
agent-modes-card-automation = 自动化
# The job card's label for what an automation's job belongs to, which is no Workspace.
agent-modes-card-belongs-to = 所属
# The job card's label for where the job runs: a Child worktree and a folder in it.
agent-modes-card-runs-in = 运行位置
# The job card's label for the job's log file.
agent-modes-card-log = 日志
# The job card's label for the latest earlier run of the command.
agent-modes-card-last-run = 上次运行
# The job card's label for what the job's processes use.
agent-modes-card-usage = 资源占用
# When a job that runs was queued, `time`, and how long it waited for a slot, `waited`.
agent-modes-card-queued-waited = { $time } · 等待了 { $waited }
# The folder `folder` a job runs in, inside the Child worktree `worktree`.
agent-modes-card-runs-in-both = { $worktree } › { $folder }
# The latest earlier run exited with 0 after `duration`, `ago` ago.
agent-modes-card-last-passed = 成功，用时 { $duration } · { $ago }
# The latest earlier run exited with the code `code` after `duration`, `ago` ago.
agent-modes-card-last-failed = 失败，用时 { $duration }（退出码 { $code }）· { $ago }
# The latest earlier run was ended by a signal after `duration`, `ago` ago.
agent-modes-card-last-signal = 被信号终止，用时 { $duration } · { $ago }
# The latest earlier run was cancelled after `duration`, `ago` ago.
agent-modes-card-last-cancelled = 已取消，用时 { $duration } · { $ago }
# What a job's processes use: CPU, `cpu`, resident memory, `memory`, and how many processes there are.
agent-modes-card-usage-cpu = CPU { $cpu } · { $memory } · { $processes } 个进程
# What a job's processes use before a CPU reading exists: resident memory, `memory`, and how many processes there are.
agent-modes-card-usage-idle = { $memory } · { $processes } 个进程
# A CPU share in whole percent of one core.
agent-modes-card-percent = { $percent }%
# The job card's status line for a running job: how long it has run, `elapsed`, of the typical duration, `typical`.
agent-modes-card-status-progress = { $elapsed } / 通常 { $typical }
# The job card's status line for a running job past the typical duration: how long it has run, `elapsed`, and by how much it is over, `over`.
agent-modes-card-status-over = { $elapsed } / 通常 { $typical } · 已超出 { $over }
# The job card's status line for a queued job: its place in line, `position`, from 1, and how long it has waited, `waited`.
agent-modes-card-status-queued = 排队第 { $position } 位 · 已等待 { $waited }
# The job card's status line for a running job with no earlier run to measure against: how long it has run, `elapsed`.
agent-modes-card-status-running = 已运行 { $elapsed }
# The job card's status line for a queued job whose command ran before: place in line `position`, wait `waited`, and the typical duration `typical`.
agent-modes-card-status-queued-usually = 排队第 { $position } 位 · 已等待 { $waited } · 通常 { $typical }
# The job card's history line when the command never ran before.
agent-modes-card-no-history = 没有之前的运行
