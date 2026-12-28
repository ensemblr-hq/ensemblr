## Words for moving a Workspace to another Environment (phase 19, part C4): the dialog, the progress on a row or card, History's moved-away row, the banner of a Move that waits, and what each refusal says.

# The menu's and palette's label.
moving-move-to = 移动到…
# The dialog's title.
moving-title = 移动 { $workspace }
# What a Move does, under the title.
moving-body = 文件、未推送的提交和会话将一并移动。传输完成后，本地副本将归档。
# Above the list of Environments.
moving-move-target = 移动到
# A greyed row's second line.
moving-unreachable = 暂时无法连接
# While the check runs.
moving-checking = 正在检查 { $machine } 和本机，确定可以移动的内容…
# The check itself failed.
moving-check-failed = 无法检查此工作区。
# What stays behind.
moving-stays = 已打开的终端会关闭。Git 忽略的文件不会移动，并会从本机删除，但 .context 会一并移动，“要复制的文件”涵盖的文件会保留在本机的归档中。
# The confirm button.
moving-confirm = 移动到 { $machine }
# The confirm button before a target is checked.
moving-confirm-plain = 移动
# Over a list of what is running.
moving-busy-title = 请先等待以下操作结束：
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-turn = { $session } 中有一轮对话正在进行。
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-queued = { $session } 中有 { $count } 条消息等待发送。
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-run-script = 脚本 { $name } 正在运行。
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it. Case: setup.
moving-busy-setup = 初始化脚本正在运行。
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-job = { $label } 正在计算队列中等待。
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-signed-in = { $machine } 上的 { $name } 尚未登录，其会话暂时无法在那里继续。
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-installed = { $machine } 尚未安装 { $name }，其会话暂时无法在那里继续。
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-no-models = { $machine } 上的 { $name } 没有可用模型，其会话暂时无法在那里继续。
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-unsupported = { $name } 无法在 { $machine } 上运行，其会话暂时无法在那里继续。
# How much moves.
moving-size = 预计移动约 { $size }。
# The Move is over what one carries, and what is largest.
moving-too-large-part = { $name }（{ $size }）
# The Move is over what one carries, and what is largest.
moving-too-large = 此工作区大小为 { $size }，超出单次移动的 { $limit } 上限。
# The Move is over what one carries, and what is largest.
moving-too-large-parts = 此工作区大小为 { $size }，超出单次移动的 { $limit } 上限。占用空间最多的是 { $parts }。请清理后重试。
# The Project has no remote.
moving-no-remote = 此项目没有远程仓库，无法在 { $machine } 上克隆。
# A Move's step, on a row or card, after "Moving to {machine}".
moving-checking-step = 正在检查
# Cloning the Project there.
moving-cloning-step = 正在克隆项目
# Writing the package.
moving-packing-step = 正在打包
# Unpacking on the target.
moving-unpacking-step = 正在解包
# The commit point.
moving-finishing-step = 正在本机归档
# The last step.
moving-committing-step = 正在启用
# Sending, with a percentage.
moving-sending-step = 正在发送 { $percent }%
# A row's and card's progress line.
moving-moving-to = 正在移动到 { $machine } · { $step }
# A sidebar row's shorter line: the step is in its tooltip.
moving-moving-short = 正在移动到 { $machine }…
# The Cancel icon's tooltip.
moving-cancel-tip = 取消移动
# History's line on the copy a Move left.
moving-moved-to = 已移动到 { $machine }
# What Restore asks of a moved-away copy.
moving-restore-ask = { $workspace } 现位于 { $machine }。也要恢复本地副本吗？
# The question's confirm button.
moving-restore-anyway = 恢复此副本
# A Move that archived here and waits for the target.
moving-waiting = 正在等待 { $machine } 完成移动
# The banner's button.
moving-retry = 重试
# History's short line for a Move that waits on its target; the machine is in its tip.
moving-waiting-short = 移动等待中
# A finished arrival's toast.
moving-finished = { $workspace } 已完成向 { $machine } 的移动
# A Move that came through.
moving-moved = { $workspace } 已移动到 { $machine }
# A Move the user cancelled.
moving-cancelled = 已停止移动 { $workspace }。工作区仍保留在原处，内容未变。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-moving = { $workspace } 已在移动中。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-not-live = { $workspace } 当前未启用，无法移动。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-same-environment = { $workspace } 已位于 { $machine }。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-disk-full = 移动需要 { $needed } 的可用空间，{ $machine } 仅剩 { $free }。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-already-here = { $workspace } 已在 { $machine } 上启用。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-diverged = { $machine } 上的 { $branch } 包含此工作区没有的提交。未移动任何内容。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-checked-out = { $machine } 上的 { $branch } 已在 { $display } 检出。未移动任何内容。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-base-missing = { $machine } 无法获取此工作区基于的某个提交。未移动任何内容。请确认 { $machine } 能访问项目的远程仓库且提交仍在其中，然后重试。
# What a refusal says, for the dialog's alert and the failure toast. Case: expired.
moving-refused-expired = 移动超时，已停止。未移动任何内容。
# What a refusal says, for the dialog's alert and the failure toast. Case: hash-mismatch.
moving-refused-hash-mismatch = 文件在传输途中发生变化。未移动任何内容，请重试。
# What a refusal says, for the dialog's alert and the failure toast. Case: out-of-order-unknown-committed.
moving-refused-out-of-order-unknown-committed = 两台计算机对移动状态的记录不一致。未移动任何内容，请重试。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-names-collide = { $machine } 无法区分 { $first } 和 { $second }。未移动任何内容。请重命名其中一个文件，然后重试。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-has-child-worktrees = { $workspace } 有子工作树。请先将它们合并回根工作树或丢弃，再移动。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-failed = 移动失败：{ $reason }。未移动任何内容。

# What a busy Workspace names when the Session has no name: used in the lines that say where a turn runs or messages wait.
moving-busy-a-session = 某个会话

# What a Move's check says for a destination whose name isn't known yet, inside a sentence.
moving-the-target = 目标位置
