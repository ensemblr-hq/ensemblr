## Builder A's words (phase 11): the Plan and AFK toggles and their tooltips, the review bar, the Plan card, and the compute queue's panel.

# The Plan Mode toggle.
agent-modes-plan = 计划模式
# The AFK toggle.
agent-modes-afk = 离开模式
# What Plan Mode does, in the toggle's tooltip (Ensemblr 0.2 ADR 0060: name the behaviour).
agent-modes-plan-does = 智能体只读取和制定计划。批准后才可写入。
# What AFK does.
agent-modes-afk-does = 无需询问你即可工作。会创建拉取请求，但从不合并。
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

# A job that runs, with the time it has run as hours:minutes:seconds or minutes:seconds.
agent-modes-running = 已运行 { $time }
