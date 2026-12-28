## The composer: its buttons, popups, strips, the model picker's words, and the dialogs that move things between Accounts.

# The composer button that opens the file chooser. Tooltip.
composer-attach-files = 附加文件
# The Remove button on an Attachment chip. Tooltip.
composer-attachment-remove = 移除此附件
# The composer's Stop button, while a turn runs. Tooltip and accessibility label.
composer-stop = 停止
# The composer's Send button. Accessibility label; the tooltip is the send key.
composer-send = 发送

# What the empty field says: $agent is the Harness's agent name, such as Claude. Keep it on one line.
composer-placeholder = 向 { $agent } 提问。输入 / 查看命令，输入 @ 查找文件。

# Shown when a directory is dropped on the composer.
composer-attachments-no-folders = 文件夹无法随消息发送。可用输入框下方的 + 将其附加到任务。

# Shown when a directory is dropped on the Quick panel, which has no button that attaches a Folder.
composer-attachments-no-folders-quick = 文件夹无法随消息发送。请在主窗口中打开一个任务，在那里附加。

# Shown when more files are added than a message takes. $max is the limit.
composer-attachments-too-many = 每条消息最多可附加 { $max } 项附件。

## The "/" and "@" popups.

# The tag on a slash command that only works in Claude Code's terminal; keep it short.
composer-popup-terminal-only = 仅限终端
# The file popup, while the first search runs.
composer-popup-searching = 正在查找文件…
# The file popup, when nothing matched.
composer-popup-no-files = 无文件
# What the "@" popup calls where a file was found; keep it short.
composer-place-folder = 文件夹
composer-place-project = 项目
composer-place-scratch = 暂存区
composer-place-output = 产出文件
composer-place-home = 主目录

## The model picker.

# What the model picker says for a model or thinking level left to the Harness when it can't name it.
composer-model-default = 默认
# The model button's tooltip before the Harness has started and listed its models. $agent is the Harness's agent name.
composer-model-tip-empty = { $agent } 启动后将显示可用模型
# The model button's tooltip once models are listed.
composer-model-tip = 此任务从下一条消息起使用的模型和思考级别
# The picker's empty state. $agent is the Harness's agent name.
composer-model-empty = { $agent } 启动后将显示可用模型。
# Why another Harness's models can't be picked once the Task has sent. $harness is the Harness's name.
composer-model-held = 新建任务以使用 { $harness }
# The picker's footer menu heading for the Task's Access level.
composer-footer-access = 访问级别
# The picker's footer menu heading for the Task's Approval mode.
composer-footer-approval = 审批模式

## The context window meter.

# The meter popover's title.
composer-context-title = 上下文窗口
# How much of the context window is used. $percent is a whole number.
composer-context-used = 已用 { $percent }%

## The Folders this Machine hasn't mapped, above the composer.

# What the strip says when the daemon refused a message for Folders it can't name here.
composer-unmapped-refused = 有个文件夹不在此计算机上。
# The strip's button that sends the message anyway, when one Folder is unmapped.
composer-unmapped-send-without-one = 不附带此文件夹发送
# The same button when several Folders are unmapped.
composer-unmapped-send-without-many = 不附带这些文件夹发送
# The button that asks for the directory a Folder is in here, when several Folders are listed. $name is the Folder's name.
composer-unmapped-map-named = 映射 { $name }…
# The same button when one Folder is listed.
composer-unmapped-map = 映射…
# That button's tooltip for a Folder attached on another Machine. $machine is that Machine's name, $path where it sits.
composer-unmapped-attached-on = 在 { $machine } 上附加为 { $path }

## The voice button's status line.

# A failed dictation's button that tries again.
composer-voice-retry = 重试
# A failed dictation's button that downloads the speech model again.
composer-voice-redownload = 重新下载

## The Ensemblr Bridge strip.

# The button that opens Settings' Ensemblr Bridge section; keep it short.
composer-bridge-defaults = 默认设置…
# That button's tooltip.
composer-bridge-defaults-tip = 打开设置中的 Ensemblr 桥接

## Where a Task syncs: the Account chip and its menu, and the sign-out and move dialogs.

# The line under This Machine only in a picker.
composer-placement-this-machine-detail = 保存在此计算机上，不会发送到任何同步服务器。
# What a group, a picker or a mark calls a thing whose Account this Machine has left.
composer-placement-unknown-account = 其他账户
# The composer's Account chip tooltip, after the Account's name and detail.
composer-placement-chip-tooltip = 此任务的同步位置。请在发送前设置。
# The name of the place for things that never sync.
composer-placement-this-machine-only = 仅此计算机
# The line under an Account this Machine has left, in a picker.
composer-placement-account-gone = 此计算机已退出该账户。
# The line under an Account that has an Alias. $email is its address, $host its server.
composer-placement-detail-alias = { $host } 上的 { $email }
# The line under an Account in a picker. $host is its server.
composer-placement-detail-syncs = 通过 { $host } 同步

# A count in the sign-out line.
composer-placement-count-project = { $count } 个项目
composer-placement-count-task = { $count } 个任务
composer-placement-count-automation = { $count } 项自动化
composer-placement-count-skill = { $count } 项技能
# Joins the counts in the sign-out line. $rest is the earlier counts, already separated by commas.
composer-placement-list-end = { $rest }和{ $last }

# The sign-out dialog's line when nothing of the Account is here.
composer-placement-leaving-none = 此计算机上没有此账户的内容。
# What signing out removes. $list is the counts, such as "2 Projects and 1 Task". The Sync server keeps them.
composer-placement-leaving-kept = { $list }将从此计算机移除。同步服务器会保留这些内容，使用恢复密钥重新登录即可恢复。
# The same when a Project is among them.
composer-placement-leaving-kept-projects = { $list }将从此计算机移除。同步服务器会保留这些内容，使用恢复密钥重新登录即可恢复。项目下的任务、记忆和自动化也会一并移除。
# What signing out removes when this is the Account's last Machine, so the server keeps nothing.
composer-placement-leaving-last = { $list }将从此计算机移除。
# The same when a Project is among them.
composer-placement-leaving-last-projects = { $list }将从此计算机移除。项目下的任务、记忆和自动化也会一并移除。

# The warning when this Machine is the Account's last.
composer-placement-last-machine = 这是此账户的最后一台计算机。退出登录会从同步服务器上删除此账户及其所有内容。此操作无法撤销。
# The warning when the server's list of Machines hasn't been read.
composer-placement-last-machine-maybe = 同步服务器尚未返回计算机列表，因此这可能是此账户的最后一台计算机。如果是，退出登录会从同步服务器上删除此账户及其所有内容。此操作无法撤销。
# The sign-out dialog's title. $account is the Account's address.
composer-placement-sign-out-question = 要退出 { $account } 吗？
# The sign-out dialog's title once the sign-out failed.
composer-placement-sign-out-failed = 无法退出 { $account }
# The sign-out dialog's checkbox, followed by a picker of where to move things.
composer-placement-move-first = 先将这些内容移至
# The sign-out dialog's body while it counts what leaves.
composer-placement-counting = 正在统计将从此计算机移除的内容…
# The sign-out dialog's button while things move. $done is the one being moved, $total how many.
composer-placement-signing-progress = 正在移动，已完成 { $done } 项，共 { $total } 项…
# The sign-out dialog's button while it signs out.
composer-placement-signing-out = 正在退出登录…
# The sign-out dialog's button when this is the Account's last Machine.
composer-placement-sign-out-delete = 退出并删除账户
# The sign-out dialog's button.
composer-placement-sign-out = 退出登录

# The move dialog's line for a Project: what moves with it. Nothing is removed from a server.
composer-placement-move-project = 项目下的任务、指令、记忆和自动化会一并移动。
# The same for a Project that syncs through $host, whose first copy is removed.
composer-placement-move-project-removed = 项目下的任务、指令、记忆和自动化会一并移动。此项目会从 { $host } 永久移除。
# The move dialog's line for an Automation.
composer-placement-move-automation = 相关运行会一并移动。
# The same for an Automation that syncs through $host.
composer-placement-move-automation-removed = 相关运行会一并移动。此自动化会从 { $host } 永久移除。
# The move dialog's line for a Task or a Skill that syncs through $host.
composer-placement-move-removed = 此内容会从 { $host } 永久移除。
# The move dialog's title. $name is the thing's name.
composer-placement-move-question = 移动「{ $name }」
# The move dialog's title once the move failed.
composer-placement-move-failed = 无法移动「{ $name }」
# The move dialog's label before the picker of where to move to.
composer-placement-move-to = 移至
# The move dialog's button while it moves.
composer-placement-moving = 正在移动…
# The move dialog's button after a refusal.
composer-placement-move-retry = 重试
# The move dialog's button.
composer-placement-move = 移动

# The strip above the composer for a message that takes files from another Account's things to the Task's server. $count is the number of files, $from picks the source (machine, others or account), $name is the Account's name, $host the server.
composer-placement-reach = 此消息会将{ $from ->
    [machine] 仅保存在此计算机上的
    [others] 其他账户中的
   *[account] { $name } 中的
} { $count } 个文件发送至 { $host }。

## The Quick panel, the file right-click menu and the daemon start notices.

# Quick panel, Account picker button tooltip. $account is the Account the next click moves to.
composer-quick-account-tip = 此聊天的同步位置。点击切换到 { $account }。

# Quick panel, line under the box while no Harness is set up.
composer-quick-setup-missing = Concierge 尚未设置。

# Quick panel, button beside that line; opens Concierge's Setup screen. Keep it short.
composer-quick-setup-open = 打开 Concierge

# Quick panel, button that moves the Chat to the Main window. Keep it short.
composer-quick-pop-out = 在主窗口中打开

# Quick panel, the agent's name before the daemon names a Harness; the subject of the sentences below.
composer-quick-agent-generic = 智能体

# Quick panel, working line while the agent has not answered yet. $agent is its name.
composer-quick-thinking = { $agent } 正在思考…

# Quick panel, card title when the Chat waits for a permission. $agent is its name.
composer-quick-permission-title = { $agent } 需要获得许可才能继续

# Quick panel, the card's explanation.
composer-quick-permission-why = 请在主窗口中回应。

# Quick panel, the card's button; opens the permission in the Main window.
composer-quick-permission-review = 查看权限请求

# File menu, item that opens the file.
composer-menu-open = 打开

# File menu, item that shows the file in the file manager.
composer-menu-show-in-folder = 在文件夹中显示

# File menu, item that asks which app opens the file.
composer-menu-open-with = 打开方式…

# File menu, item that puts the file's path on the clipboard.
composer-menu-copy-path = 复制路径

# File menu, item that puts the picture on the clipboard.
composer-menu-copy-image = 复制图片

# File menu, item that makes a SKILL.md a new Skill.
composer-menu-add-to-skills = 添加到技能…

# File menu, greyed-out line when the file is gone.
composer-menu-missing = 此文件已不在磁盘上

# Error notice when copying a picture fails. $reason is the system's reason.
composer-menu-copy-image-failed = 无法复制图片。请重试。（{ $reason }）

# Settings note under Restart on macOS: what restarting goes through.
composer-parts-service-restarts-launchd = 重启守护进程的 launchd 代理。

# Settings note under Restart on Linux: what restarting goes through.
composer-parts-service-restarts-systemd = 重启守护进程的 systemd 用户单元。

# Notice title when the app could not start the daemon.
composer-parts-service-failed-title = 无法在后台启动 Concierge。

# Notice detail. $reason is why it failed.
composer-parts-service-failed-detail = 选择「重试」，或等待 Concierge 自动重试。（{ $reason }）

# Notice title when the daemon starts but keeps stopping.
composer-parts-service-stopping-title = Concierge 在后台反复停止。

# Notice detail. $log says where to look: a file path on macOS, a command on Linux.
composer-parts-service-stopping-detail = 请选择「重试」。如果仍反复停止，可查看日志了解原因：{ $log }。

# Notice title while the app starts the daemon.
composer-parts-service-starting = 正在启动 Concierge…

# Shown in the history when Edit can't put a message back. $held is how many Attachments the message box holds, $most how many a message takes.
composer-too-many-attachments = 消息输入框中有 { $held } 项附件，但每条消息最多可附加 { $most } 项。请移除部分附件，再选择「编辑」。
