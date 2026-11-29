## The chat tab strip: tab labels, menus, the tooltip, and each Session's notification.

# A draft tab's label, and a Session's label before it has a name; keep it short.
chat-tabs-new-chat = 新聊天
# The strip's new tab button.
chat-tabs-new-tab = 新增聊天分頁
# A tab's close button.
chat-tabs-close = 關閉分頁
# A working sub-agent's tab menu says this beside its Close row, which can't be picked until the sub-agent is idle.
chat-tabs-close-working = 處理中
# A tab's menu: rename.
chat-tabs-rename = 重新命名…
# The strip's accessible name.
chat-tabs-strip = 聊天分頁
# The rename field's placeholder.
chat-tabs-rename-placeholder = 分頁名稱
# The Closed tabs button's tooltip.
chat-tabs-closed-tabs = 已關閉的分頁

# A preview tab's accessible name. $name is its file.
chat-tabs-preview = { $name }，預覽
# A preview tab's tooltip, after its file on the first line. $path is the file.
chat-tabs-preview-tip = { $path }
    預覽：開啟下一個檔案時會取代目前的檔案。按兩下可保留。

# The overflow menu's button; keep it short. $count is how many tabs it holds.
chat-tabs-more = 另有 { $count } 個
# What a screen reader calls the overflow button. $more is its label, $marks what the hidden chats carry.
chat-tabs-more-name = { $more }。未顯示的聊天：{ $marks }

# A tab's tooltip while a Continue at reset is armed. $said is what failed, $continues when it sends.
# Same as English.
chat-tabs-armed-line = { $said } · { $continues }
# A share of the context window, in a tab's tooltip. $percent is a whole percent.
chat-tabs-context = 上下文 { $percent }%
# An unread tab's accessible name. $label is the tab's label.
chat-tabs-unread = { $label }，未讀

# A notice after a tab closed with messages still queued. $count is how many.
chat-tabs-dropped = 分頁已關閉，其中 { $count } 則等候傳送的訊息也已移除。

# A Session's notification body. $workspace is the Workspace's name.
chat-tabs-finished = 已在 { $workspace } 完成
# A Session's notification body when it asks a question.
chat-tabs-question = { $workspace } 有問題要問你
# A Session's notification body when it waits for an approval.
chat-tabs-approval = { $workspace } 需要你核准
# A Session's notification body when its turn failed. $phrase says what failed.
chat-tabs-failed = { $workspace }：{ $phrase }
# A Session's notification body when its Harness went silent during a turn.
chat-tabs-not-responding = 在 { $workspace } 中沒有回應

# The title of the confirmation before closing a tab.
chat-tabs-close-question = 要關閉這個分頁嗎？
# The confirmation's button.
chat-tabs-close-anyway = 關閉分頁
# What closing a tab loses, under the question: a running turn.
chat-tabs-loss-turn = 代理程式仍在處理工作。關閉會停止其工作階段。
# What closing a tab loses: queued messages. $count is how many.
chat-tabs-loss-queued = { $count } 則等候傳送的訊息也會移除。
# What closing a tab loses: a message being written.
chat-tabs-loss-text = 你正在撰寫的訊息也會移除。

# A Session branch's tab until its summary lands.
chat-tabs-branching = 正在建立分支…
