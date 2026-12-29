## The composer: placeholders, the send key hint, the tray, the queue, the popups, the model picker and the context gauge.

# The empty field, in a draft tab and a Session's alike.
# $forge is github, gitlab or other; the field names the Project's own request kind.
chat-composer-placeholder = { $forge ->
    [github] 给智能体发消息。用 @ 附加文件或聊天，用 # 附加事项或拉取请求，用 / 选择命令，用 ! 运行 Shell 命令
    [gitlab] 给智能体发消息。用 @ 附加文件或聊天，用 # 附加事项或合并请求，用 / 选择命令，用 ! 运行 Shell 命令
   *[other] 给智能体发消息。用 @ 附加文件或聊天，用 # 附加事项、拉取请求或合并请求，用 / 选择命令，用 ! 运行 Shell 命令
}

# The line in the box while the draft is a `!` shell command.
chat-composer-shell-cue = 在底栏的新终端中运行，智能体会关注其输出。

# Send's tooltip while the draft is a `!` shell command.
chat-composer-run-in-dock = 在底栏运行

# Send with a `!` and no command after it.
chat-composer-shell-empty = 在 ! 后输入命令，然后发送。

# The composer's accessible name.
chat-composer-field = 消息

# The Send button.
chat-composer-send = 发送

# The Stop button.
chat-composer-stop = 停止

# Stop's tooltip.
chat-composer-stop-tooltip = 停止本轮

# The attach button's tooltip.
chat-composer-attach = 附加文件

# A tray item's remove button.
chat-composer-remove = 移除

# An attachment chip's tooltip while the daemon stores it.
chat-composer-still-attaching = 添加附件后即可打开

# The opened tray's way back to two rows.
chat-composer-fewer-attachments = 收起

# The tooltip on the problem strip's close button.
chat-composer-dismiss = 忽略

# A token's mark while the daemon stores it.
chat-composer-storing = 正在添加附件…

# The `#` popup with neither Linear nor GitHub to ask.
chat-composer-no-tracker = 尚未连接事项跟踪工具

# The `#` popup when no issue or pull request matches.
chat-composer-no-issues = 没有匹配的事项、拉取请求或合并请求

# The `#` popup while the daemon looks for issues and pull requests.
chat-composer-listing-issues = 正在查找事项、拉取请求和合并请求…

# The `/` popup when what was typed matches none.
chat-composer-no-commands = 没有匹配的斜杠命令

# The `/` popup when the agent listed none to match.
chat-composer-none-listed = 此智能体未列出斜杠命令

# The `/` popup while the daemon looks up the agent's commands.
chat-composer-listing-commands = 正在查找斜杠命令…

# The `@` popup with nothing to list.
chat-composer-no-files = 没有匹配的文件

# The `@` popup when the search failed.
chat-composer-search-failed = 无法搜索文件

# The `@` popup while the index is still being built and nothing matched yet.
chat-composer-indexing-none = 正在为文件建立索引，目前没有匹配项

# The `@` popup while the index is still being built.
chat-composer-indexing = 仍在建立索引，可能还有其他匹配的文件

# The `@` popup past the index's cap.
chat-composer-capped = 此工作树仅有部分文件已建立索引

# Why something couldn't go to the daemon.
chat-composer-not-connected = 未连接到守护进程，消息未发送。

# Send while an attachment is still on its way.
chat-composer-still-storing = 请等待附件添加完毕，再发送消息。

# A file on this computer that couldn't be read to send to another one.
chat-composer-unreadable = 无法读取该文件，未能发送。

# A folder dropped on a chat whose Workspace is on another computer.
chat-composer-folder-remote = 无法将本机的文件夹附加到另一台计算机上的工作区。请附加文件，或选择那台计算机上的文件夹。

# A pasted picture that couldn't be kept.
chat-composer-picture-unkept = 无法保存粘贴的图片。
# An attachment refused while its Workspace moves to another Environment.
chat-composer-switching = 工作区切换环境期间无法添加附件。切换完成后请重试。

# Edit on a queued message that has already left the queue.
chat-composer-queued-gone = 此消息已离开队列。你的草稿未更改。

# A message refused because the Workspace blocks follow-ups.
chat-composer-blocked = 当前轮次仍在运行，后续消息需要等待。请稍后再发送，或选择「立即发送」。

# Retry or Edit prompt on a turn whose prompt the window no longer holds.
chat-composer-prompt-gone = 该轮次的提示词尚未加载。请向上滚动到该轮次并重试。

# The Continue recovery button label.
chat-composer-continue = 继续

# The strip's word on a queue a stop or a failure held.
chat-composer-parked = 当前轮次已停止，队列已暂停。继续后会按顺序发送。

# Resume.
chat-composer-resume = 继续

# A queued message's buttons.
chat-composer-edit-queued = 编辑

# Send a queued message at once, out of its turn.
chat-composer-send-queued-now = 立即发送

# A queued message's grip.
chat-composer-drag-queued = 拖动以调整顺序

# The model picker's button when the tab runs on the Harness's default.
chat-composer-default-model = 默认模型

# The model picker's accessible name.
chat-composer-pick-model = 选择模型

# The catalogue not there yet.
chat-composer-no-models = 守护进程响应后会加载模型

# The gauge's popover title.
chat-composer-context = 上下文窗口

# The gauge of a window that was never measured.
chat-composer-not-measured = 尚未测量

# Before an empty chat's suggested summaries of the Workspace's earlier chats.
chat-composer-earlier-chats = 较早的聊天

# An attachment chip's tooltip: what a click on it opens. $name is the attachment.
chat-composer-open-attachment = 打开 { $name }
# A folder chip's tooltip: a click shows it in the file manager.
chat-composer-reveal-attachment = 在文件管理器中显示 { $name }
# A Linear issue chip's tooltip: a click opens it in the Issues view.
chat-composer-open-in-linear = 在 Linear 中打开 { $name }
# A GitHub issue or pull request chip's tooltip.
chat-composer-open-in-browser = 在浏览器中打开 { $name }
# A Session chip's tooltip: a click brings its tab to the front.
chat-composer-show-chat = 转到 { $name }
# A terminal chip's tooltip: a click shows it in the Dock.
chat-composer-show-terminal = 在底栏显示 { $name }
# The tray's count of the cards past its two rows; keep it short.
chat-composer-more-attachments = 另有 { $count } 项
# A `#` row's tag for an issue that is closed. $forge is github, gitlab or other; GitHub and GitLab are product names.
chat-composer-issue-closed-tag = { $forge ->
    [github] 已关闭的 GitHub 事项
    [gitlab] 已关闭的 GitLab 事项
   *[other] 已关闭的事项
}

# A `#` row's tag for a Linear issue when its organization has no name; Linear is a product name.
# Same as English.
chat-composer-linear = Linear
# A `#` row's tag for a Linear issue: its organization, a dot and its state as its team names it.
# Same as English.
chat-composer-linear-tag = { $organization } · { $state }
# A `#` row's tag for a pull request (GitHub) or merge request (GitLab), which says its state in words as its mark does in shape. $forge is github, gitlab or other.
chat-composer-pull-request = { $forge ->
    [gitlab] 合并请求
   *[other] 拉取请求
}
# A `#` row's tag for a draft pull or merge request. $forge is github, gitlab or other.
chat-composer-pull-request-draft = { $forge ->
    [gitlab] 合并请求草稿
   *[other] 拉取请求草稿
}
# A `#` row's tag for a merged pull or merge request. $forge is github, gitlab or other.
chat-composer-pull-request-merged = { $forge ->
    [gitlab] 已合并的合并请求
   *[other] 已合并的拉取请求
}
# A `#` row's tag for a closed pull or merge request. $forge is github, gitlab or other.
chat-composer-pull-request-closed = { $forge ->
    [gitlab] 已关闭的合并请求
   *[other] 已关闭的拉取请求
}
# An `@` row's tag for another Session: what it is in its delegation tree, and whether its tab is closed.
chat-composer-tag-chat = 聊天
chat-composer-tag-chat-closed = 已关闭的聊天
chat-composer-tag-manager = 管理者
chat-composer-tag-manager-closed = 已关闭的管理者
chat-composer-tag-leaf = 执行者
chat-composer-tag-leaf-closed = 已关闭的执行者

# The queue's strip, over its messages. $count is how many.
chat-composer-queued = { $count } 条待发送消息
# Why another Harness's model is disabled once a Session has sent. $model is the model.
chat-composer-other-harness = 新建聊天以使用 { $model }

# A thinking level's name.
chat-composer-level-low = 低
chat-composer-level-medium = 中
chat-composer-level-high = 高
chat-composer-level-xhigh = 超高
chat-composer-level-max = 最高

# The send key's hint when Enter sends.
chat-composer-send-hint-enter = ↵ 发送 · ⇧↵ 换行
# The send key's hint when the secondary key sends. $key is the key glyph, ⌘↵ or Ctrl+↵.
chat-composer-send-hint-mod-enter = { $key } 发送 · ↵ 换行

# Send's tooltip when a plain click starts a turn.
chat-composer-send-does-start = 发送
# Send's tooltip when a plain click steers the running turn.
chat-composer-send-does-steer = 发送到当前轮次。按 ⌥↵ 加入队列
# Send's tooltip when a plain click queues the message.
chat-composer-send-does-queue = 本轮结束后发送。按 ⌘⇧↵ 立即发送
# Send's tooltip when follow-ups wait for the turn.
chat-composer-send-does-refuse = 后续消息会在本轮结束后发送。按 ⌘⇧↵ 立即发送

# Tokens used of the window's, in the gauge's popover. $used and $window are formatted counts.
chat-composer-tokens = { $used } / { $window }
# The share used, as the gauge's button shows it; keep it short.
# Same as English.
chat-composer-percent = { $percent }%
# The share used, in the gauge's popover.
chat-composer-percent-used = 已使用 { $percent }%
# The gauge's tooltip and accessible name when the window was never measured.
chat-composer-gauge-unmeasured = 上下文窗口：尚未测量
# The gauge's tooltip and accessible name. $percent is the share used.
chat-composer-gauge = 上下文窗口：已使用 { $percent }%
# A suggested summary's tooltip. $title is its whole title, $ago how old it is.
chat-composer-attach-summary = 附加「{ $title }」的会话摘要，保存于 { $ago }

# Send's tooltip. $does is what a click does, $hint the key hint.
# Same as English.
chat-composer-send-tip = { $does } · { $hint }
# A problem strip's sentence with the Harness's reason after it. $sentence has no final full stop.
chat-composer-with-reason = { $sentence }：{ $reason }

chat-composer-open-in-kaneo = 在 Kaneo 中打开 { $name }
chat-composer-open-in-issues = 在事项视图中打开 { $name }
