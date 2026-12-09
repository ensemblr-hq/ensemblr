## The timeline's rows, cards, notices and every failure's sentence and next step.

# A thinking block still being written.
chat-timeline-thinking = 思考中

# The working row, while the turn writes its answer.
chat-timeline-writing = 正在编写

# The working row, while a call's input is being written.
chat-timeline-preparing = 正在准备工具调用

# The working row, while a call of its kind runs.
chat-timeline-running-command = 正在运行命令

# See [`RUNNING_COMMAND`].
chat-timeline-reading = 正在读取

# See [`RUNNING_COMMAND`].
chat-timeline-editing = 正在编辑

# See [`RUNNING_COMMAND`].
chat-timeline-searching = 正在搜索

# See [`RUNNING_COMMAND`].
chat-timeline-on-the-web = 正在搜索网页

# See [`RUNNING_COMMAND`].
chat-timeline-subagent-at-work = 子智能体正在工作

# The working row, when nothing says more.
chat-timeline-working = 工作中

# A prompt's menu item and button.
chat-timeline-branch = 从此处创建会话分支

# The right click menu's items.
chat-timeline-copy = 复制

chat-timeline-select-all = 全选

# Under a prompt sent into a running turn.
chat-timeline-steered = 在智能体工作期间发送

# An open Subagent card with nothing to show yet.
chat-timeline-nothing-yet = 尚无结果。

# An open Subagent card that was stopped before it reported.
chat-timeline-stopped-early = 报告结果之前已停止。

# Questions that wait.
chat-timeline-waiting-answer = 等待你回答

# A permission request the Harness withdrew.
chat-timeline-withdrawn = 已撤回

# A Question left unanswered.
chat-timeline-no-answer = 未回答

# An interrupted turn, as a notice.
chat-timeline-you-stopped = 你停止了本轮

# The timeline, to a screen reader.
chat-timeline-timeline = 时间线

# How the user answered a permission request. Case: ApprovalAnswer::Allow
chat-timeline-answered-allowed = 已允许

# How the user answered a permission request. Case: ApprovalAnswer::AllowForSession
chat-timeline-answered-allowed-for-this-session = 已为此会话允许

# How the user answered a permission request. Case: ApprovalAnswer::Deny
chat-timeline-answered-denied = 已拒绝

# What a notice says. Case: SessionNotice::Compacted
chat-timeline-notice-context-compacted = 已压缩上下文

# What a notice says. Case: SessionNotice::SteerQueued
chat-timeline-notice-your-message-waits-in = 当前轮次未能接收你的消息，消息仍在队列中

# What a notice says. Case: SessionNotice::PlanSubmitted
chat-timeline-notice-plan-submitted-for-your = 已提交计划，等待你审查

# What a notice says. Case: SessionNotice::CheckpointFailed
chat-timeline-notice-this-turn-has-no = 未能记录本轮的检查点

# What a notice says. Case: SessionNotice::CheckpointRestored
chat-timeline-notice-files-restored-to-an = 文件已恢复到较早的检查点

# What a notice says. Case: SessionNotice::LinkedDirectoriesApplied
chat-timeline-notice-linked-directories-updated = 已更新关联目录

# What a command's output is headed when the Harness names no command.
chat-timeline-command-output = 命令输出

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, _, _, true)
chat-timeline-mode-change-switched-to-plan-mode = 已切换到计划模式 · 离开模式已关闭

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, ..)
chat-timeline-mode-change-switched-to-plan-mode-2 = 已切换到计划模式

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, true, _)
chat-timeline-mode-change-switched-to-afk-plan = 已切换到离开模式 · 计划模式已关闭

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, ..)
chat-timeline-mode-change-switched-to-afk = 已切换到离开模式

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, true, _)
chat-timeline-mode-change-plan-mode-off = 计划模式已关闭

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, true)
chat-timeline-mode-change-afk-off = 离开模式已关闭

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, false)
chat-timeline-mode-change-plan-mode-and-afk = 计划模式和离开模式均已关闭

# The Session's Harness by name, once its summary came. Case: agent.map_or
chat-timeline-agent-name-the-agent = 智能体

# The Continue at reset switch's tooltip.
chat-timeline-continue-at-reset-tip = 限额重置半分钟后自动发送继续消息。提前发送任何消息都会取消自动发送。

# A recovery's button. Case: Recovery::Retry
chat-timeline-recovery-retry = 重试

# A recovery's button. Case: Recovery::EditPrompt
chat-timeline-recovery-edit-prompt = 编辑提示词

# A recovery's button. Case: Recovery::ChangePermissionMode
chat-timeline-recovery-change-permission-mode = 更改权限模式

# A recovery's button. Case: Recovery::SignIn
chat-timeline-recovery-sign-in = 登录

# A recovery's button. Case: Recovery::SwitchModel
chat-timeline-recovery-switch-model = 切换模型

# A recovery's button. Case: Recovery::NewSession
chat-timeline-recovery-new-session = 新建会话

# A recovery's button. Case: Recovery::StatusPage
chat-timeline-recovery-open-status-page = 打开状态页面

# A recovery's button. Case: Recovery::OpenDiagnostics
chat-timeline-recovery-open-diagnostics = 打开诊断

# A recovery's button. Case: Recovery::OpenSetup
chat-timeline-recovery-open-setup = 打开智能体程序设置

# A recovery's button. Case: Recovery::OpenConnectors
chat-timeline-recovery-open-connectors = 打开连接器

# A recovery's button. Case: Recovery::Restart
chat-timeline-recovery-restart = 重启

# A recovery's button. Case: Recovery::TurnOffPlanMode
chat-timeline-recovery-turn-plan-mode-off = 关闭计划模式

# A recovery's button. Case: Recovery::TurnOffAfk
chat-timeline-recovery-turn-afk-off = 关闭离开模式

# The Continue button's label while a Continue at reset is armed.
chat-timeline-continue-now = 立即继续

# The empty tab's second line, before the branch it works on.
chat-timeline-works-on = 所在分支

# The empty tab when no Harness can take a message.
chat-timeline-no-agent = 没有可用的智能体。请安装并登录。

# Why the user is asked. Case: AskReason::ApprovalRequired
chat-timeline-why-this-workspace-asks-before = 在此工作区内，工具写入前需要你的批准。

# Why the user is asked. Case: AskReason::OutsideWorkspace
chat-timeline-why-it-would-write-outside = 该操作会写入工作区之外。

# Why the user is asked. Case: AskReason::ConnectorAskFirst
chat-timeline-why-you-set-this-connector = 你将此连接器设置为「先询问」。

# The approval card's buttons.
chat-timeline-allow = 允许

chat-timeline-allow-for-session = 允许此会话使用

chat-timeline-deny = 拒绝

# Under a Question that takes several options.
chat-timeline-pick-several = 可选择多项

# The field under the options.
chat-timeline-something-else = 其他…

# Opens the note.
chat-timeline-add-note = 添加备注

# The question card's buttons.
chat-timeline-decline = 拒绝回答

chat-timeline-back = 返回

# The last step's tab.
chat-timeline-review = 检查答案

# After a first Esc.
chat-timeline-esc-again = 再按一次 Esc 即可拒绝

# The answers didn't reach the agent.
chat-timeline-not-sent = 无法发送答案，请重试。

# An approval's answer didn't reach the agent.
chat-timeline-approval-not-sent = 无法发送答案，请重新选择。

# What the button that goes on says. Case: Next::Question
chat-timeline-next-next = 下一步

# What the button that goes on says. Case: Next::Review
chat-timeline-next-review = 检查答案

# What the button that goes on says. Case: Next::SendOne
chat-timeline-next-send-answer = 发送答案

# What the button that goes on says. Case: Next::SendAll
chat-timeline-next-send-answers = 发送答案

# What Enter does, in a key hint. Case: Next::Question
chat-timeline-enter-hint-next = 下一步

# What Enter does, in a key hint. Case: Next::Review
chat-timeline-enter-hint-review = 检查答案

# What Enter does, in a key hint. Case: Next::SendOne | Next::SendAll
chat-timeline-enter-hint-send = 发送

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-it-didn-t-say = 未收到限额重置时间。请检查套餐和计费情况。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-check-the-plan-and = 请检查套餐和计费情况，再继续。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-change-the-prompt-and = 请修改提示词，再次发送。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-sends-the-prompt = 重试将重新发送提示词。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-the-provider-says-why = 在「详情」中查看服务提供方给出的原因。问题解决后再重试。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-in-a-moment = 请稍后重试。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-switch-to-another-model = 请切换到其他模型，再重试。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-shorten-the-prompt-or = 请缩短提示词或新建会话。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-picks-up-where = 选择「继续」可从中断处接着做，也可以编辑提示词。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-carries-on-or = 选择「继续」可接着做，选择「重试」则会重新发送提示词。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-run-pi-in-a = 在终端中运行 pi，输入 /login，再重试。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-sign-in-then-retry = 登录后重试。

# The working row, while an MCP server's tool runs. $server is the server's name.
chat-timeline-using = 正在使用 { $server }
# Why a test run failed. $count is how many tests.
chat-timeline-tests-failed = { $count } 项测试失败

# The head of a panel of Questions the user left unanswered. $total is how many.
chat-timeline-questions-left = 你有 { $total } 个问题未回答
# The head of a panel of Questions the user answered.
chat-timeline-questions-answered = 你回答了 { $total } 个问题
# The head of a panel of Questions with some answered. $answered of $total.
chat-timeline-questions-answered-of = 你回答了 { $answered } 个问题，共 { $total } 个
# The head of a panel of Questions the user dismissed.
chat-timeline-questions-dismissed = 你忽略了 { $total } 个问题
# The head of a panel of Questions the agent withdrew.
chat-timeline-questions-withdrawn = 已撤回 { $total } 个问题

# A notice: compacting the conversation failed.
chat-timeline-compaction-failed = 无法压缩会话
# A notice: a Connector failed to start. $name is the Connector.
chat-timeline-connector-failed = 连接器 { $name } 启动失败
# A notice: a Connector needs a sign-in. $name is the Connector.
chat-timeline-connector-needs-sign-in = 连接器 { $name } 需要你登录
# A Harness warning's headline by where it came from.
chat-timeline-warning-hook = 钩子报告了一个问题
chat-timeline-warning-extension = 扩展报告了一个问题
chat-timeline-warning-config = 配置警告
chat-timeline-warning-harness = 智能体发出了警告
# A Harness warning with a name. $what is the headline, $name what it names.
chat-timeline-warning-named = { $what }：{ $name }

# The one notice for two or more Connectors that failed to start. $count is how many.
chat-timeline-connectors-failed = { $count } 个连接器启动失败
# The one notice for two or more Connectors that need a sign-in. $count is how many.
chat-timeline-connectors-sign-in = { $count } 个连接器需要你登录
# The one notice for Connectors down for both reasons. $total are down, $sign_in need a sign-in, $failed failed to start.
chat-timeline-connectors-both = 有 { $total } 个连接器不可用：{ $sign_in } 个需要你登录，{ $failed } 个启动失败
# One Connector's line in the notice's Details. $name is the Connector.
chat-timeline-connector-line-sign-in = { $name }（需要你登录）
chat-timeline-connector-line-failed = { $name }（启动失败）

# A goal notice. $objective is the goal.
chat-timeline-goal-set = 已设置目标：{ $objective }
chat-timeline-goal-cleared = 已清除目标
chat-timeline-goal-reached = 已达成目标
chat-timeline-goal-paused = 已暂停目标
chat-timeline-goal-resumed = 已继续推进目标

# What a kind of background work is called, lowercase, inside a sentence.
chat-timeline-kind-subagent = 子智能体
chat-timeline-kind-shell = Shell 命令
chat-timeline-kind-monitor = 监控
chat-timeline-kind-workflow = 工作流
chat-timeline-kind-mcp-task = MCP 任务
# A kind of background work the app doesn't know. $name is what the Harness called it.
chat-timeline-kind-other = 任务（{ $name }）
# The line of background work that started, by kind.
chat-timeline-started-subagent = 已启动子智能体
chat-timeline-started-shell = 已启动 Shell 命令
chat-timeline-started-monitor = 已启动监控
chat-timeline-started-workflow = 已启动工作流
chat-timeline-started-mcp-task = 已启动 MCP 任务
# The line of background work of an unknown kind that started. $name is what the Harness called it.
chat-timeline-started-other = 已启动任务（{ $name }）
# How a background task ended, lowercase, after its kind.
chat-timeline-outcome-completed = 已完成
chat-timeline-outcome-stopped = 已停止
chat-timeline-outcome-failed = 失败
chat-timeline-outcome-replaced = 已替换
# The line of background work that ended. $kind is its kind and $outcome how it ended, as words.
chat-timeline-background-ended = { $kind } · { $outcome }

# A failed turn's sentence. $agent is the Session's Harness, or "The agent" when unknown.
chat-timeline-failure-rate-limit = { $agent } 已达到套餐的速率上限。
chat-timeline-failure-billing = 服务提供方的账户无法支付本轮费用。
chat-timeline-failure-refusal = 模型拒绝回答。
# $status is the exit status of its process.
chat-timeline-failure-crash-status = { $agent } 已停止，进程退出状态为 { $status }。
chat-timeline-failure-crash-killed = { $agent } 已停止，进程被终止。
chat-timeline-failure-disconnected = { $agent } 与服务提供方失去连接。
chat-timeline-failure-not-signed-in = { $agent } 尚未登录。
chat-timeline-failure-other = 本轮失败。
chat-timeline-failure-account-blocked = { $agent } 的服务提供方已封锁此账户。
chat-timeline-failure-provider-unavailable = { $agent } 的服务提供方不可用。
chat-timeline-failure-invalid-request = 服务提供方拒绝了请求。
chat-timeline-failure-model-unavailable = 此账户无法使用该模型。
chat-timeline-failure-context-full = 会话长度已超出模型的上下文窗口。
# The sentence for a turn that hit a limit.
chat-timeline-limit-output = 模型已达到本轮的输出上限。
chat-timeline-limit-turns = { $agent } 已达到轮次上限。
chat-timeline-limit-spend = { $agent } 已达到本轮的支出上限。
chat-timeline-limit-attempts = { $agent } 已用完重试次数。
# The sentence for a turn that was cancelled.
chat-timeline-cancelled-harness = { $agent } 取消了本轮。
chat-timeline-cancelled-hook = 钩子停止了本轮。
# The second line of a rate-limit row whose reset has passed. $time is a clock time.
chat-timeline-reset-passed = 限额已于 { $time } 重置。

# A tool call the daemon refused without asking, and why. $tool is the tool.
chat-timeline-refused-read-only = 已拒绝 { $tool }：此工作区为只读。
chat-timeline-refused-plan-mode = 已拒绝 { $tool }：计划模式已开启，只允许读取。
chat-timeline-refused-unvouched = 已拒绝 { $tool }：Ensemblr 无法确认此工具可信。
chat-timeline-refused-afk = 已拒绝 { $tool }：离开模式已开启，无法等待你处理。
chat-timeline-refused-afk-history = 已拒绝 { $tool }：离开模式已开启，此操作会合并或改写历史。
chat-timeline-refused-compute-queue = 已拒绝 { $tool }：耗用资源较多的命令必须经计算队列运行。
chat-timeline-refused-harness-launch = 已拒绝 { $tool }：智能体必须以 Ensemblr 会话的方式启动其他智能体。
chat-timeline-refused-linked-directory = 已拒绝 { $tool }：关联目录为只读。
chat-timeline-refused-other-worktree = 已拒绝 { $tool }：子工作树中的智能体只能写入自己的工作树。
chat-timeline-refused-not-planning = 已拒绝 { $tool }：计划模式已关闭。
chat-timeline-refused-plan-enter = 已拒绝 { $tool }：只有你可以开启计划模式。
chat-timeline-refused-descendant = 已拒绝 { $tool }：只有主智能体可以提交计划或向你提问。
chat-timeline-refused-unreachable = 已拒绝 { $tool }：Ensemblr 无法检查此调用。
chat-timeline-refused-connector-off = 已拒绝 { $tool }：你已关闭此会话的该连接器。
chat-timeline-refused-unanswered = 已拒绝 { $tool }：等待回答超时。

# The rule that refused a tool, as the Details of its row name it.
chat-timeline-rule-read-only = 权限模式：只读
chat-timeline-rule-plan-mode = 此会话已开启计划模式
chat-timeline-rule-unvouched = Ensemblr 无法确认此工具可信
chat-timeline-rule-afk = 此会话已开启离开模式
chat-timeline-rule-afk-history = 离开模式拒绝合并和改写历史
chat-timeline-rule-compute-queue = 耗用资源较多的命令经计算队列运行
chat-timeline-rule-harness-launch = 智能体以 Ensemblr 会话的方式启动其他智能体
chat-timeline-rule-linked-directory = 关联目录为只读
chat-timeline-rule-other-worktree = 子工作树中的智能体只能写入自己的工作树
chat-timeline-rule-not-planning = 计划模式已关闭，无法提交计划
chat-timeline-rule-plan-enter = 只有用户可以开启计划模式
chat-timeline-rule-descendant = 只有主智能体可以提交计划或向用户提问
chat-timeline-rule-unreachable = 守护进程无法检查此调用
chat-timeline-rule-connector-off = 此会话已关闭该工具的连接器
chat-timeline-rule-unanswered = 等待批准超时
# The Details line naming that rule. $rule is one of the lines above.
chat-timeline-rule = 规则：{ $rule }

# The empty tab's first line. $agent is the Harness.
chat-timeline-new-chat = 与 { $agent } 开始新聊天
# The approval card's title. $agent is the Harness, or "The agent". $tool is the tool.
chat-timeline-wants-to-use = { $agent } 想要使用 { $tool }
# Which of the waiting requests or Questions shows, such as "1 of 3"; keep it short.
chat-timeline-position = 第 { $index } 个，共 { $of } 个
# The question card's title with one Question. $agent is the Harness, or "The agent".
chat-timeline-has-a-question = { $agent } 有问题要问你
# The note field's placeholder. $agent is the Harness.
chat-timeline-note-for = 给 { $agent } 的备注…
# The note field's placeholder when no Harness is known.
chat-timeline-note-for-agent = 给智能体的备注…
# A Question's step whose header is too long for a tab; keep it short. $number counts from 1.
chat-timeline-step-title = 问题 { $number }
# The review's progress when every question is answered.
chat-timeline-all-answered = 已全部回答
# The review's progress, such as "2 of 3 answered".
chat-timeline-answered-count = 已回答 { $answered } 个，共 { $of } 个
# The key hint under a Question: the keys that choose, such as "↑↓ 1-4". $max is the highest number key.
# Same as English.
chat-timeline-choose-keys = ↑↓ 1-{ $max }
# The key hint under a Question that takes several options: what the keys do.
chat-timeline-choose-toggle = 切换
# The key hint under a Question that takes one option: what the keys do.
chat-timeline-choose-choose = 选择

# A search call's target. $pattern is what it searched for, $path where.
chat-timeline-grep-in = { $path } 中的 { $pattern }
# The last line of a long tool input cut short. $count is how many lines are left out.
chat-timeline-input-more-lines = …还有 { $count } 行
# A call row's sentence when it failed without saying why. $verb is the call's verb, such as Read.
chat-timeline-verb-failed = { $verb }失败
# A background task row's tooltip. $id is the task's id.
chat-timeline-task-tip = 任务 { $id }
# Why a worktree merge was refused, as a clause inside the sentence about the merge.
chat-timeline-worktree-why-conflicts = 它与根工作树有冲突
chat-timeline-worktree-why-child-dirty = 它有未提交的变更
chat-timeline-worktree-why-root-dirty = 根工作树有未提交的变更
chat-timeline-worktree-why-child-busy = 其中仍有会话正在工作
chat-timeline-worktree-why-nothing-to-merge = 没有可以合并的内容
chat-timeline-worktree-why-git-too-old = 此 Git 版本过旧
chat-timeline-worktree-why-not-live = 它已不再有效
chat-timeline-worktree-why-failed = 操作失败
chat-timeline-tool-read = 读取：{ $target }
chat-timeline-tool-write = 写入：{ $target }
chat-timeline-tool-edit = 编辑：{ $target }
chat-timeline-tool-patch = 补丁：{ $target }
chat-timeline-tool-bash = Bash：{ $target }
chat-timeline-tool-grep = 文本搜索：{ $target }
chat-timeline-tool-glob = 文件查找：{ $target }
chat-timeline-tool-list = 列出目录：{ $target }
chat-timeline-tool-fetch = 获取：{ $target }
chat-timeline-tool-search = 网络搜索：{ $target }
chat-timeline-tool-subagent = 子智能体：{ $target }
chat-timeline-tool-tasks = 任务列表

# A file's right click menu: a tool line's, or an opened picture's.
chat-timeline-open-in-tab = 在标签页中打开
chat-timeline-open-diff-in-tab = 在标签页中打开差异
chat-timeline-open-in-image-viewer = 在图像查看器中打开
chat-timeline-show-in-folder = 在文件夹中显示
