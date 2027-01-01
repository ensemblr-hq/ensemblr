## A Task's timeline: its status words, tool lines, Subagents, outputs and the Task view's header and controls.

# What a Subagent's card says when Claude gave it no description.
timeline-subagent-undescribed = 子智能体
# How many Subagents are running, in words.
timeline-subagents-running = { $count } 个子智能体正在运行

# The line under a file's name: what the Task did to it.
timeline-file-created = 已创建
# The line under a file's name: what the Task did to it.
timeline-file-changed = 已更改
# The line under a file's name when the file isn't there any more.
timeline-file-missing = 缺失

# The heading of the Work files section. $count is how many files there are.
timeline-work-files-heading = 工作文件（{ $count }）

## The screen of a deleted Task.

# What the screen of a deleted Task says.
timeline-task-deleted = 此任务已删除
# The button on that screen, which closes the Task; keep it short.
timeline-deleted-back = 返回

## The Outputs panel and its toggle.

# The tooltip of the header icon that shows the Outputs panel.
timeline-outputs-show = 显示产出文件
# The tooltip of the header icon that hides the Outputs panel.
timeline-outputs-hide = 隐藏产出文件
# The header icon's label while the panel is hidden. $count is how many Outputs there are.
timeline-outputs-toggle-count = 产出文件 { $count }
# The tooltip of an Output that lives on another Machine. $machine is its name, $path the file's path there.
timeline-output-on-machine-path = 位于 { $machine }：{ $path }
# The line under the name of an Output that lives on another Machine. $machine is its name.
timeline-output-on-machine = 位于 { $machine }

## The Task view's timeline lines.

# The label of a printed command's output when the command has no name.
timeline-command-output = 命令输出
# A notice's link; keep it short.
timeline-open-network-settings = 打开网络设置
# A notice's link; keep it short.
timeline-open-connectors = 打开连接器
# A notice's link that picks a stopped turn up again; keep it short.
timeline-continue = 继续
# The heading when the user declined to answer questions. $agent is the agent's name, $count how many questions it asked.
timeline-declined-questions = 你拒绝回答 { $agent } 的 { $count } 个提问
# The word on an approval line the user allowed.
timeline-approval-allowed = 已允许
# The word on an approval line the user denied.
timeline-approval-denied = 已拒绝
# The word on an approval line that was withdrawn before the user answered.
timeline-approval-withdrawn = 已撤回

## A Subagent's card, and a message that waits or was refused.

# What a Subagent's card says when it was stopped before it reported.
timeline-subagent-stopped = 已停止，未返回任何信息。
# What a Subagent's card says while it has no result.
timeline-subagent-no-result = 暂无结果。
# What the card of a Subagent that Concierge started says until it writes or does anything.
timeline-subagent-starting = 正在启动…
# What a held message says it waits for. $machine is the Machine's name.
timeline-held-for-machine = 等待 { $machine } 完成
# What a held message says when it waits for a Machine the Task didn't name.
timeline-held-other-machine = 等待另一台计算机完成
# What a message held for this Task's own turn says.
timeline-held-here = 等待此任务空闲
# What a refused message says. $reason is why the daemon refused it.
timeline-not-sent = 未发送：{ $reason }
# A refused message's button; keep it short.
timeline-retry = 重试
# A refused message's button that sends it without the Folders this Machine hasn't mapped; keep it short.
timeline-send-without-it = 不附带此项发送
# A refused message's button that puts it back in the message box; keep it short.
timeline-edit = 编辑
# The tooltip of that button.
timeline-edit-tip = 放回消息输入框

## A failed turn.

# Under a failed turn: what to do next. Case: signing in helps.
timeline-failure-next-sign-in = 请登录，再重新发送消息。
# Case: Pi, which is signed in from its own program. Keep pi and /login as they are.
timeline-failure-next-pi = 在终端中运行 pi，输入 /login，再重新发送消息。
# Case: it failed on another Machine, where signing in has to happen. $agent is the agent's name.
timeline-failure-next-elsewhere = 请在运行这项工作的计算机上登录 { $agent }。
# Case: a rate limit or billing.
timeline-failure-next-plan = 请检查套餐和计费情况，再继续。
# Case: the message itself was declined.
timeline-failure-next-change = 请修改消息，再次发送。
# Case: sending the message again may work.
timeline-failure-next-again = 请重新发送消息。
# Case: the provider blocked the account. Details is the toggle under this line.
timeline-failure-next-blocked = 在「详情」中查看服务提供方给出的原因。问题解决后再重新发送消息。
# Case: the provider is down.
timeline-failure-next-wait = 请稍后重新发送消息。
# Case: the account may not use the model.
timeline-failure-next-model = 请选择其他模型，再重新发送消息。
# Case: the conversation is too long.
timeline-failure-next-context = 请缩短消息或新建聊天。
# Case: a limit, or the agent cancelled. Continue is the button under this line.
timeline-failure-next-continue = 选择「继续」可从中断处接着做。

## The permission card's buttons.

# The permission card's note while the Task is held back. $held is the reason without its final full stop.
timeline-permission-held = { $held }。请在会话结束后回答。
# The permission card's button that denies the call; keep it short.
timeline-permission-deny = 拒绝
# The permission card's button that allows this one call, beside a lasting allow; keep it short.
timeline-permission-allow-once = 仅允许一次
# The permission card's button that allows the call; keep it short.
timeline-permission-allow = 允许

## The Task view's menus, header and footer.

# A right-click menu's item that copies the selected text; keep it short.
timeline-menu-copy = 复制
# A right-click menu's item that selects all the text; keep it short.
timeline-menu-select-all = 全选
# The tooltip of the button in the Task header that opens its Access level, Approval mode and Grants.
timeline-reach-tip = 访问级别、审批模式和授权
# When an Approval mode stops to ask, in a few words; starts lowercase and follows the Access level's name.
timeline-approval-ask = 操作前先询问
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-auto = 永久删除前先询问
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-never-ask = 仅在使用连接器时询问
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-ask-line = 操作前先询问
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-auto-line = 永久删除前先询问
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-never-ask-line = 仅在使用连接器时询问
# The error above the composer when the agent stopped. $agent is its name, $reason says why without a final full stop.
timeline-agent-stopped = { $agent } 已停止：{ $reason }。发送下一条消息时将重新启动。
# Who a Task was shared by when the name isn't known.
timeline-the-owner = 所有者
# The empty Task's invitation. $agent is the agent's name.
timeline-say-what-you-need = 说说你需要什么。发送第一条消息即可启动 { $agent }。
# The history's line when the Task's Approval mode changed. $mode is its name.
timeline-notice-approval-mode = 审批模式已改为{ $mode }。
# The history's line when the Task's model changed. $model is its name.
timeline-notice-model = 模型已改为 { $model }。
# The history's line when the Task's thinking level changed. $level is its name.
timeline-notice-thinking-level = 思考级别已改为{ $level }。
# The history's line when the Task's Access level changed. $access is its name.
timeline-notice-access-level = 访问级别已改为{ $access }。
# The history's line when a Folder was attached read and write. $path is the Folder's path.
timeline-notice-folder-attached = 已附加文件夹 { $path }。
# The history's line when a Folder was attached read only. $path is the Folder's path.
timeline-notice-folder-attached-read-only = 已附加文件夹 { $path }，只读。
# The history's line when a Folder was made read only. $path is the Folder's path.
timeline-notice-folder-made-read-only = 已将文件夹 { $path } 设为只读。
# The history's line when a Folder was made read and write. $path is the Folder's path.
timeline-notice-folder-made-read-write = 已将文件夹 { $path } 设为读写。
# The history's line when a Folder was detached. $path is the Folder's path.
timeline-notice-folder-detached = 已分离文件夹 { $path }。
# The history's line when the Task was archived.
timeline-notice-archived = 已归档。
# The history's line when the Task came back from the archive.
timeline-notice-unarchived = 已从归档中恢复。
# The history's line when the user stopped a turn.
timeline-notice-stopped = 已停止。
