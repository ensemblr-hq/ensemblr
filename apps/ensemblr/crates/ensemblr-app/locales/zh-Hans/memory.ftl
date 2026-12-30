## Settings, Memory: what agents remember (ADR 0318).

# Label of the Shared memory switch.
memory-switch = 共享记忆

# Under that label: what the switch does.
memory-switch-line = Claude Code、Codex 和 Pi 在整个设备群中共用一份记忆。关闭后，它们各自使用自己的记忆。

# Under the switch while it is off.
memory-restart = 已在运行的对话会继续使用它，直到重新启动。

# On a repository’s page while the switch is off.
memory-off = 共享记忆已关闭。

# In place of an empty list under All repositories while the switch is off.
memory-nothing = 还没有内容。

# Button that adds a memory.
memory-add = 添加

# Title of the dialog that adds a memory.
memory-add-title = 添加记忆

# Title of the dialog that edits a memory.
memory-edit-title = 编辑记忆

# Button that saves the dialog.
memory-save = 保存

# Label of the field with one line that says what to remember.
memory-summary = 摘要

# What the empty Summary field shows.
memory-summary-hint = 智能体应该记住什么？

# Label of the field with the memory’s full text.
memory-details = 详情（可选）

# What the empty Details field shows.
memory-details-hint = 智能体还应该知道什么？

# Label of the picker of where a memory applies.
memory-place = 适用范围

# A group title and a choice: memories that every repository gets.
memory-all = 所有仓库

# The choice and the timeline word for the repository at hand.
memory-this-repository = 此仓库

# On a repository’s page while no repository is picked.
memory-no-repository = 未选择仓库。

# Shown before the list arrives.
memory-loading = 正在加载…

# Menu item that opens the edit dialog.
memory-edit = 编辑

# Menu item and button that moves memories elsewhere.
memory-move = 移到…

# Menu item and button that deletes a memory.
memory-delete = 删除

# Title of the question before a memory is deleted.
memory-delete-title = 删除这条记忆？

# What a screen reader calls a row’s menu button. $name is the memory’s summary.
memory-actions-for = { $name } 的操作

# Why a change failed.
memory-failure-gone = 这条记忆已被删除或移动。

# Why a save failed.
memory-failure-description = 摘要须为一行，最多 1000 个字符。

# Why a save failed.
memory-failure-text = 详情不能超过 16 KB。

# Why a save failed.
memory-failure-secret = 其中似乎包含密钥或令牌。请删除后再保存。

# Shown in place of the list when nothing is remembered there.
memory-empty = 还没有内容。当你纠正智能体或说明长期规则时，智能体会保存到这里。

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = 未整理

# Under the Unsorted title: where these came from, and that sorting them is optional.
memory-unsorted-line = 来自无法对应任何仓库的旧 Claude Code 文件夹。智能体搜索时能找到它们，可以就放在这里。

# The same line while the Shared memory switch is off.
memory-unsorted-line-off = 来自无法对应任何仓库的旧 Claude Code 文件夹。

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = { $count } 条记忆

# Who saved a row and when: $who is a product name such as Claude Code, or memory-you; $when such as "2 days ago".
memory-by = { $who }，{ $when }

# The user, as the one who saved a memory.
memory-you = 你

# Who saved a row that was brought in from a Harness’s own memory files.
memory-imported = 导入

# Shown when the daemon that keeps the memories doesn’t answer.
memory-unanswered = Ensemblr 守护进程没有响应，无法读取或更改记忆。

# What a screen reader calls a group’s Move to… button. $folder is its name.
memory-move-folder = 移动 { $folder } 的全部记忆
