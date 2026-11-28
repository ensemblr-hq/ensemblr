## Builder C's words (phase 11): the attach-and-link button and its menu, the linked row, the offer to link a folder outside the Workspace, the prompt's Restore item, the checkpoint picker, and the restore dialog.

# The attach-and-link button's tooltip.
agent-files-menu = 附加文件夹或会话摘要，或关联目录
# The attach-and-link button's label while no directory is linked.
agent-files-add = 添加文件夹
# The menu's heading over the directories linked lately.
agent-files-recent = 最近使用
# The menu's heading over the Workspace's saved Session summaries, shown only when there is one to attach.
agent-files-summaries = 会话摘要
# A summary's row: its title and when it was saved.
# Same as English.
agent-files-summary-row = { $title } · { $ago }
# The menu's Recent heading with nothing under it.
agent-files-no-recent = 尚未关联目录
# The folder picker's accept button for Attach Folder….
agent-files-pick-attach = 附加
# The folder picker's accept button for Link Directory….
agent-files-pick-link = 关联
# The linked row's label.
agent-files-linked = 已关联
# The linked row's tooltip: what a link lets the agent do, and what it doesn't hold back (ADR 0109).
agent-files-linked-tooltip = 智能体可以读取这些文件夹。文件工具无法写入，但 Shell 命令仍可写入，除非当前权限模式需要批准。
# The linked row while a turn runs and the change waits.
agent-files-pending = 下次发送时生效
# A linked directory's remove button.
agent-files-unlink = 取消关联
# The offer's button.
agent-files-link-it = 关联目录
# The offer's dismiss button.
agent-files-dismiss = 忽略
# The offer beside a folder the Workspace doesn't hold.
agent-files-outside = { $path } 位于此工作区之外。
# A prompt's menu item.
agent-files-restore-item = 将文件恢复到本轮开始前…
# Why a prompt's Restore item is off. Case: turns-running.
agent-files-blocked-turns-running = 请等待此工作区的智能体完成。
# Why a prompt's Restore item is off. Case: disconnected.
agent-files-blocked-disconnected = Ensemblr 未连接到守护进程。
# Why a prompt's Restore item is off. Case: pruned.
agent-files-blocked-pruned = 该检查点已清理。系统只保留最近 200 个检查点。
# The restore dialog's title once the restore failed.
agent-files-restore-failed = 无法恢复文件
# The picker's title.
agent-files-picker-title = 恢复检查点
# The picker's line under its title.
agent-files-picker-note = 每轮开始时都会保存工作区的文件。请选择要恢复到哪一轮开始前。
# The picker with nothing to list.
agent-files-picker-empty = 还没有检查点。每轮开始时会保存一个检查点。
# A backup's line in the picker: the files as they were before a restore.
agent-files-backup = 恢复前的文件
# A checkpoint whose chat is gone.
agent-files-no-chat = 已关闭的聊天
# How long ago, in the picker's words.
agent-files-ago-just-now = 刚刚
# How long ago, in the picker's words.
agent-files-ago-minutes = { $minutes } 分钟前
# How long ago, in the picker's words.
agent-files-ago-hours = { $hours } 小时前
# How long ago, in the picker's words.
agent-files-ago-yesterday = 昨天
# How long ago, in the picker's words.
agent-files-ago-days = { $days } 天前
# `files` files.
agent-files-count-files = { $files } 个文件
# The restore dialog's title.
agent-files-restore-title-some = 将文件恢复到「{ $prompt }」之前？
# The restore dialog's title. Case: none.
agent-files-restore-title-none = 将文件恢复到本轮开始前？
# The dialog's heading over the files.
agent-files-files-change-none = 没有文件改动：文件保持原样。
# The dialog's heading over the files.
agent-files-files-change = { $files } 个文件将发生变化
# The dialog's promise.
agent-files-backup-note = 系统会先将当前文件保存到检查点，以便撤销此次恢复。
# The commits since the checkpoint, which stay.
agent-files-commits-since = 此后创建的 { $commits } 个提交会保留，其中的改动将显示为未暂存。
# What a restore does to one file. Case: remove.
agent-files-undo-remove = 已移除
# What a restore does to one file. Case: revert.
agent-files-undo-revert = 已还原
# What a restore does to one file. Case: bring-back.
agent-files-undo-bring-back = 已找回
# The checkbox under the files.
agent-files-branch = 同时在此处创建会话分支
# Asks the daemon again after a load failed.
agent-files-retry = 重试
# The dialog's Cancel.
agent-files-cancel = 取消
# The dialog's confirm.
agent-files-restore = 恢复文件
# The confirm while the restore runs.
agent-files-restoring = 正在恢复…
# The toast once it's done.
agent-files-restored = 已恢复 { $files } 个文件。恢复前的文件已保存到检查点。
