## The chat tab strip: tab labels, menus, the tooltip, and each Session's notification.

# A draft tab's label, and a Session's label before it has a name; keep it short.
chat-tabs-new-chat = 新建聊天
# The strip's new tab button.
chat-tabs-new-tab = 新建聊天标签页
# A tab's close button.
chat-tabs-close = 关闭标签页
# A working sub-agent's tab menu says this beside its Close row, which can't be picked until the sub-agent is idle.
chat-tabs-close-working = 工作中
# A tab's menu: rename.
chat-tabs-rename = 重命名…
# The strip's accessible name.
chat-tabs-strip = 聊天标签页
# The rename field's placeholder.
chat-tabs-rename-placeholder = 标签页名称
# The Closed tabs button's tooltip.
chat-tabs-closed-tabs = 已关闭的标签页

# A preview tab's accessible name. $name is its file.
chat-tabs-preview = { $name }，预览
# A preview tab's tooltip, after its file on the first line. $path is the file.
chat-tabs-preview-tip =
    { $path }
    预览：下次打开文件时会替换此页。双击可保留。

# The overflow menu's button; keep it short. $count is how many tabs it holds.
chat-tabs-more = 另有 { $count } 项
# What a screen reader calls the overflow button. $more is its label, $marks what the hidden chats carry.
chat-tabs-more-name = { $more }。未显示的聊天：{ $marks }

# A tab's tooltip while a Continue at reset is armed. $said is what failed, $continues when it sends.
# Same as English.
chat-tabs-armed-line = { $said } · { $continues }
# A share of the context window, in a tab's tooltip. $percent is a whole percent.
chat-tabs-context = 上下文 { $percent }%
# An unread tab's accessible name. $label is the tab's label.
chat-tabs-unread = { $label }，未读

# A notice after a tab closed with messages still queued. $count is how many.
chat-tabs-dropped = 已关闭标签页，其中 { $count } 条待发送消息已移除。

# A Session's notification body. $workspace is the Workspace's name.
chat-tabs-finished = 在 { $workspace } 中已完成
# A Session's notification body when it asks a question.
chat-tabs-question = 在 { $workspace } 中向你提问
# A Session's notification body when it waits for an approval.
chat-tabs-approval = 在 { $workspace } 中等待你批准
# A Session's notification body when its turn failed. $phrase says what failed.
chat-tabs-failed = { $workspace }：{ $phrase }
# A Session's notification body when its Harness went silent during a turn.
chat-tabs-not-responding = 在 { $workspace } 中无响应

# The title of the confirmation before closing a tab.
chat-tabs-close-question = 关闭此标签页？
# The confirmation's button.
chat-tabs-close-anyway = 关闭标签页
# What closing a tab loses, under the question: a running turn.
chat-tabs-loss-turn = 智能体仍在工作。关闭标签页将停止会话。
# What closing a tab loses: queued messages. $count is how many.
chat-tabs-loss-queued = 其中 { $count } 条待发送消息也会移除。
# What closing a tab loses: a message being written.
chat-tabs-loss-text = 正在编辑的消息也会丢失。

# A Session branch's tab until its summary lands.
chat-tabs-branching = 正在创建会话分支…
