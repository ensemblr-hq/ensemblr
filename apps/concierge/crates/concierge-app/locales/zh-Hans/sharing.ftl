## Sharing a Task: Collaborators, Conflict copies, Published copies and the Share picker.

# Why Invite is off for a Task in a Project.
sharing-in-a-project = 将任务移出所属项目后即可邀请他人。

# What the Collaborators panel says to a Collaborator the starter removed. $owner is the starter's address.
sharing-removed-line = { $owner } 已将你从此任务中移除。

# The owner's name in that sentence when the Task doesn't say who started it.
sharing-the-owner = 所有者

# What the Collaborators panel says to a Collaborator. $owner is the starter's address.
sharing-started-by = 由 { $owner } 发起

# The label above the user's own message in a shared Task.
sharing-sender-you = 你

# The line above the composer while one person in another Account types. $name is their address.
sharing-typing-one = { $name } 正在输入…

# The line above the composer while two people type.
sharing-typing-two = { $first } 和 { $second } 正在输入…

# The line above the composer while more than two people type. $first is one address, $count how many others.
sharing-typing-many = { $first } 和另外 { $count } 人正在输入…

# The Collaborators button's tooltip and the panel's heading.
sharing-collaborators = 协作者

# What the panel says to the Account that started the Task. Claude Code, Codex and Pi are product names.
sharing-owner-note = 可邀请使用同一同步服务器的人。他们发送的消息各自在自己的计算机上处理，使用自己安装并登录的 Claude Code、Codex 或 Pi。

# What the panel says where the Collaborators would be, with none yet.
sharing-no-collaborators = 此任务暂无其他协作者。

# What the question before removing a Collaborator says follows.
sharing-remove-note = 任务将停止同步到对方的计算机。对方已收到的内容仍会保留。

# The title of the question before removing a Collaborator. $email is their address.
sharing-remove-title = 要移除 { $email } 吗？

# The button beside an address that removes that Collaborator, and the confirm button of that question.
sharing-remove = 移除

# The button that sends an invitation.
sharing-invite = 邀请

# The label beside the Task's starter in the Collaborators panel. Keep it short.
sharing-started-the-task = 发起了此任务

# What the badge says a Conflict copy is. A Conflict copy is the other version kept when two Machines changed the same file.
sharing-conflicts-message = 指令或记忆在两台计算机上均有变更。另一个版本已一并保留。

# What the Publish panel says about who can read a copy.
sharing-publish-note = 获同步服务器授权的人可以通过地址阅读发布副本。发布后发送的对话内容不会加入此副本。

# Why the Publish button is off while this Machine has no Account.
sharing-publish-sign-in-first = 请在设置中登录同步服务器后再发布。

# What the Publish button's tooltip says while it can be used.
sharing-publish-tooltip = 发布

# What the panel says where the copies would be, with none yet.
sharing-publish-no-copies = 此任务没有发布副本。

# The title of the question before a copy is unpublished.
sharing-unpublish-title = 要取消发布此副本吗？

# What that question says follows.
sharing-unpublish-note = 该地址将失效，服务器上的副本文件也会删除。

# The button that publishes, while the Task has no copy.
sharing-publish = 发布

# The button that publishes once the Task has a copy; it makes a new copy at a new address.
sharing-publish-again = 再次发布

# When a copy was published. $when is a relative time such as "5 minutes ago".
sharing-published-line = 发布时间：{ $when }

# What the panel says when a request arrives while another still runs.
sharing-publish-still-running = 请等待当前请求完成。

# The Publish header button's label once the Task has copies. $count is how many.
sharing-published-count = 已发布 { $count } 份

# The Publish panel's heading.
sharing-published-copies = 发布副本

# The button that opens the Account settings, shown in place of Publish while signed out.
sharing-open-account-settings = 打开账户设置

# The button that copies a Published copy's address.
sharing-copy-address = 复制地址

# The button that opens a Published copy in the browser.
sharing-open = 打开

# The button that unpublishes a copy, and the confirm button of that question.
sharing-unpublish = 取消发布

# The search field's placeholder in the Share picker.
sharing-picker-find-a-task = 查找任务

# What the Share picker says while it reads the selected text.
sharing-picker-reading = 正在读取选中的文本…

# After the files the preview shows, how many more there are. $count is at least 1.
sharing-picker-more-files = 另有 { $count } 项

# After the links the preview shows, how many more there are. $count is at least 1.
sharing-picker-more-links = 另有 { $count } 个链接

# The picker's row that starts a new Task.
sharing-picker-new-task = 新建任务

# The new Task row, when the picker has chosen no Project.
sharing-picker-no-project = 无项目

# The new Task row, naming the Project the Task goes in. $project is the Project's name.
sharing-picker-in-project = 位于 { $project }

# The picker's title.
sharing-picker-title = 发送到 Concierge

# What the keys at the foot of the picker do. Tab, Enter, Esc and the arrows are key names.
sharing-picker-hint = ↑↓ 选择 · Tab 更改新任务的项目 · Enter 放入消息输入框 · Esc 取消

# The line under the keys at the foot of the picker.
sharing-picker-nothing-sent = 点击「发送」后才会发送。

# The preview's first line when the Share holds nothing.
sharing-headline-nothing = 无内容

# The preview's first line when the Share holds only files. $files is how many.
sharing-headline-files = { $files } 个文件

# The preview's first line when the Share holds only links. $links is how many.
sharing-headline-links = { $links } 个链接

# The preview's first line when the Share holds only text.
sharing-headline-text = 文本

# The preview's first line when the Share holds files and links, such as "A file and a link".
sharing-headline-files-links = { $files } 个文件和 { $links } 个链接

# The preview's first line when the Share holds files and text, such as "2 files and text".
sharing-headline-files-text = { $files } 个文件和文本

# The preview's first line when the Share holds links and text, such as "A link and text".
sharing-headline-links-text = { $links } 个链接和文本

# The preview's first line when the Share holds files, links and text, such as "2 files, 3 links and text".
sharing-headline-all = { $files } 个文件、{ $links } 个链接和文本

# What the preview says when files were left out. $count is how many, $max the most a message takes.
sharing-left-out-files = 已省略 { $count } 个文件。此计算机上的每条消息最多可附加 { $max } 个文件。

# What the preview says when links were left out. $count is how many.
sharing-left-out-links = 已省略 { $count } 个链接。

# What the preview says when the shared text was cut. $kb is the size kept, in kilobytes.
sharing-left-out-text = 文本仅保留开头的 { $kb } KB。
