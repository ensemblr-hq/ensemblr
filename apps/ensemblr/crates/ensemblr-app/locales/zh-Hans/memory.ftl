## Settings, Memory: what agents remember (ADR 0318).

# Over the list in Settings, Memory, while the Shared memory switch is off.
memory-off = 共享记忆已关闭。智能体使用自己的记忆，不会读取或更改此处列出的内容。

# Button that adds a memory.
memory-add = 添加

# Title of the dialog that adds a memory.
memory-add-title = 添加记忆

# Title of the dialog that edits a memory.
memory-edit-title = 编辑记忆

# Button that saves the dialog.
memory-save = 保存

# Label of the field with a short name of the memory.
memory-name = 名称

# Label of the picker of the kind of memory.
memory-type = 类型

# Label of the field with one line about the memory.
memory-description = 说明

# Label of the field with the memory’s full text.
memory-text = 正文

# Label of the picker of where a memory applies.
memory-place = 适用范围

# A group title and a choice: memories that every repository gets.
memory-all = 所有仓库

# Shown before the list arrives.
memory-loading = 正在加载…

# Group title when the repository’s Project was removed.
memory-removed-project = 已移除的项目

# Menu item that opens the edit dialog.
memory-edit = 编辑

# Menu item and button that moves memories elsewhere.
memory-move = 移到…

# Menu item and button that deletes a memory.
memory-delete = 删除

# Title of the question before a memory is deleted.
memory-delete-title = 删除这条记忆？

# Button that moves the memories.
memory-move-button = 移动

# What a picker shows before a place is chosen.
memory-choose = 选择…

# A type of memory: about the user.
memory-kind-user = 关于你

# A type of memory: how to work, from a correction.
memory-kind-feedback = 反馈

# A type of memory: about the work in a repository.
memory-kind-project = 项目

# A type of memory: where to look something up.
memory-kind-reference = 参考

# A row’s second line: $kind is the type, $by who saved it.
memory-row-line = { $kind } · { $by }

# What a screen reader calls a row’s menu button. $name is the memory’s name.
memory-actions-for = { $name } 的操作

# Title of the Move dialog. $count is how many memories move.
memory-move-title = 移动 { $count } 条记忆

# Why a change failed.
memory-failure-gone = 这条记忆已被删除或移动。

# Why a save failed.
memory-failure-name = 名称须为一行，最多 255 个字符。

# Why a save failed.
memory-failure-description = 说明须为一行，最多 1000 个字符。

# Why a save failed.
memory-failure-text = 正文不能为空，也不能超过 16 KB。

# Why a save failed.
memory-failure-secret = 其中似乎包含密钥或令牌。请删除后再保存。

# Shown in place of the list when nothing is remembered for all repositories.
memory-empty-all = 还没有适用于所有仓库的记忆。当你纠正智能体或说明长期规则时，智能体会保存到这里。

# Shown in place of the list when nothing is remembered about this repository.
memory-empty-repository = 还没有关于此仓库的记忆。

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = 未整理

# Under the Unsorted title.
memory-unsorted-line = 智能体搜索时能找到它们，因此整理与否均可。

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = { $count } 条记忆

# What follows deleting a memory.
memory-delete-line = 智能体将不再读取它。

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
