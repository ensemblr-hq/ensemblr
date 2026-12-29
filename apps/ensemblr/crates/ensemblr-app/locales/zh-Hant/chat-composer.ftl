## The composer: placeholders, the send key hint, the tray, the queue, the popups, the model picker and the context gauge.

# The empty field, in a draft tab and a Session's alike.
# $forge is github, gitlab or other; the field names the Project's own request kind.
chat-composer-placeholder = { $forge ->
    [github] 傳訊息給代理程式。輸入 @ 附加檔案或聊天、# 附加議題或拉取請求、/ 選擇指令、! 執行 Shell 指令
    [gitlab] 傳訊息給代理程式。輸入 @ 附加檔案或聊天、# 附加議題或合併請求、/ 選擇指令、! 執行 Shell 指令
   *[other] 傳訊息給代理程式。輸入 @ 附加檔案或聊天、# 附加議題、拉取請求或合併請求、/ 選擇指令、! 執行 Shell 指令
}

# The line in the box while the draft is a `!` shell command.
chat-composer-shell-cue = 會在底部面板的新終端機執行，代理程式會監看。

# Send's tooltip while the draft is a `!` shell command.
chat-composer-run-in-dock = 在底部面板執行

# Send with a `!` and no command after it.
chat-composer-shell-empty = 請在 ! 後輸入指令，再傳送。

# The composer's accessible name.
chat-composer-field = 訊息

# The Send button.
chat-composer-send = 傳送

# The Stop button.
chat-composer-stop = 停止

# Stop's tooltip.
chat-composer-stop-tooltip = 停止這一輪

# The attach button's tooltip.
chat-composer-attach = 附加檔案

# A tray item's remove button.
chat-composer-remove = 移除

# An attachment chip's tooltip while the daemon stores it.
chat-composer-still-attaching = 附件加入後即可開啟

# The opened tray's way back to two rows.
chat-composer-fewer-attachments = 顯示較少

# The tooltip on the problem strip's close button.
chat-composer-dismiss = 關閉

# A token's mark while the daemon stores it.
chat-composer-storing = 正在附加…

# The `#` popup with neither Linear nor GitHub to ask.
chat-composer-no-tracker = 尚未連線至議題追蹤工具

# The `#` popup when no issue or pull request matches.
chat-composer-no-issues = 沒有符合的議題、拉取請求或合併請求

# The `#` popup while the daemon looks for issues and pull requests.
chat-composer-listing-issues = 正在尋找議題、拉取請求和合併請求…

# The `/` popup when what was typed matches none.
chat-composer-no-commands = 找不到符合的斜線指令

# The `/` popup when the agent listed none to match.
chat-composer-none-listed = 此代理程式未列出斜線指令

# The `/` popup while the daemon looks up the agent's commands.
chat-composer-listing-commands = 正在搜尋斜線指令…

# The `@` popup with nothing to list.
chat-composer-no-files = 找不到符合的檔案

# The `@` popup when the search failed.
chat-composer-search-failed = 無法搜尋檔案

# The `@` popup while the index is still being built and nothing matched yet.
chat-composer-indexing-none = 正在為檔案建立索引，目前沒有符合的檔案

# The `@` popup while the index is still being built.
chat-composer-indexing = 仍在建立索引，可能還有其他符合的檔案

# The `@` popup past the index's cap.
chat-composer-capped = 只為此工作樹的部分檔案建立了索引

# Why something couldn't go to the daemon.
chat-composer-not-connected = 未連線至背景服務程式，因此未傳送任何內容。

# Send while an attachment is still on its way.
chat-composer-still-storing = 請等候附件加入後再傳送。

# A file on this computer that couldn't be read to send to another one.
chat-composer-unreadable = 無法讀取要傳送的檔案。

# A folder dropped on a chat whose Workspace is on another computer.
chat-composer-folder-remote = 此電腦的資料夾無法附加至其他電腦上的工作區。請改附加檔案，或選取該電腦上的資料夾。

# A pasted picture that couldn't be kept.
chat-composer-picture-unkept = 無法儲存貼上的圖片。
# An attachment refused while its Workspace moves to another Environment.
chat-composer-switching = 工作區切換環境時無法附加任何內容。請等候切換完成後再試。

# Edit on a queued message that has already left the queue.
chat-composer-queued-gone = 此訊息已離開佇列。你的草稿未變更。

# A message refused because the Workspace blocks follow-ups.
chat-composer-blocked = 目前這輪仍在進行，後續訊息須等到結束才能送出。請稍後重試，或選擇立即傳送。

# Retry or Edit prompt on a turn whose prompt the window no longer holds.
chat-composer-prompt-gone = 尚未載入那一輪的提示詞。請向上捲動到該處，再試一次。

# The Continue recovery button label.
chat-composer-continue = 繼續

# The strip's word on a queue a stop or a failure held.
chat-composer-parked = 這一輪已停止，後續訊息暫緩傳送。繼續後會依序傳送。

# Resume.
chat-composer-resume = 繼續

# A queued message's buttons.
chat-composer-edit-queued = 編輯

# Send a queued message at once, out of its turn.
chat-composer-send-queued-now = 立即傳送

# A queued message's grip.
chat-composer-drag-queued = 拖曳以重新排序

# The model picker's button when the tab runs on the Harness's default.
chat-composer-default-model = 預設模型

# The model picker's accessible name.
chat-composer-pick-model = 選擇模型

# The catalogue not there yet.
chat-composer-no-models = 背景服務程式回應後將載入模型

# The gauge's popover title.
chat-composer-context = 上下文視窗

# The gauge of a window that was never measured.
chat-composer-not-measured = 尚未量測

# Before an empty chat's suggested summaries of the Workspace's earlier chats.
chat-composer-earlier-chats = 先前的聊天

# An attachment chip's tooltip: what a click on it opens. $name is the attachment.
chat-composer-open-attachment = 開啟 { $name }
# A folder chip's tooltip: a click shows it in the file manager.
chat-composer-reveal-attachment = 在檔案管理員中顯示 { $name }
# A Linear issue chip's tooltip: a click opens it in the Issues view.
chat-composer-open-in-linear = 在 Linear 中開啟 { $name }
# A GitHub issue or pull request chip's tooltip.
chat-composer-open-in-browser = 在瀏覽器中開啟 { $name }
# A Session chip's tooltip: a click brings its tab to the front.
chat-composer-show-chat = 前往 { $name }
# A terminal chip's tooltip: a click shows it in the Dock.
chat-composer-show-terminal = 在底部面板顯示 { $name }
# The tray's count of the cards past its two rows; keep it short.
chat-composer-more-attachments = 另有 { $count } 項
# A `#` row's tag for an issue that is closed. $forge is github, gitlab or other; GitHub and GitLab are product names.
chat-composer-issue-closed-tag = { $forge ->
    [github] 已關閉的 GitHub 議題
    [gitlab] 已關閉的 GitLab 議題
   *[other] 已關閉的議題
}

# A `#` row's tag for a Linear issue when its organization has no name; Linear is a product name.
# Same as English.
chat-composer-linear = Linear
# A `#` row's tag for a Linear issue: its organization, a dot and its state as its team names it.
# Same as English.
chat-composer-linear-tag = { $organization } · { $state }
# A `#` row's tag for a pull request (GitHub) or merge request (GitLab), which says its state in words as its mark does in shape. $forge is github, gitlab or other.
chat-composer-pull-request = { $forge ->
    [gitlab] 合併請求
   *[other] 拉取請求
}
# A `#` row's tag for a draft pull or merge request. $forge is github, gitlab or other.
chat-composer-pull-request-draft = { $forge ->
    [gitlab] 合併請求草稿
   *[other] 拉取請求草稿
}
# A `#` row's tag for a merged pull or merge request. $forge is github, gitlab or other.
chat-composer-pull-request-merged = { $forge ->
    [gitlab] 已合併的合併請求
   *[other] 已合併的拉取請求
}
# A `#` row's tag for a closed pull or merge request. $forge is github, gitlab or other.
chat-composer-pull-request-closed = { $forge ->
    [gitlab] 已關閉的合併請求
   *[other] 已關閉的拉取請求
}
# An `@` row's tag for another Session: what it is in its delegation tree, and whether its tab is closed.
chat-composer-tag-chat = 聊天
chat-composer-tag-chat-closed = 已關閉的聊天
chat-composer-tag-manager = 管理代理程式
chat-composer-tag-manager-closed = 已關閉的管理代理程式
chat-composer-tag-leaf = 末端代理程式
chat-composer-tag-leaf-closed = 已關閉的末端代理程式

# The queue's strip, over its messages. $count is how many.
chat-composer-queued = 有 { $count } 則訊息正在等候傳送
# Why another Harness's model is disabled once a Session has sent. $model is the model.
chat-composer-other-harness = 開啟新聊天來使用 { $model }

# A thinking level's name.
chat-composer-level-low = 低
chat-composer-level-medium = 中
chat-composer-level-high = 高
chat-composer-level-xhigh = 極高
chat-composer-level-max = 最高

# The send key's hint when Enter sends.
chat-composer-send-hint-enter = ↵ 傳送 · ⇧↵ 換行
# The send key's hint when the secondary key sends. $key is the key glyph, ⌘↵ or Ctrl+↵.
chat-composer-send-hint-mod-enter = { $key } 傳送 · ↵ 換行

# Send's tooltip when a plain click starts a turn.
chat-composer-send-does-start = 傳送
# Send's tooltip when a plain click steers the running turn.
chat-composer-send-does-steer = 傳送至目前這輪。按 ⌥↵ 加入佇列
# Send's tooltip when a plain click queues the message.
chat-composer-send-does-queue = 這輪結束後傳送。按 ⌘⇧↵ 立即傳送
# Send's tooltip when follow-ups wait for the turn.
chat-composer-send-does-refuse = 後續訊息須等到這輪結束。按 ⌘⇧↵ 立即傳送

# Tokens used of the window's, in the gauge's popover. $used and $window are formatted counts.
chat-composer-tokens = 已用 { $used }，上限為 { $window }
# The share used, as the gauge's button shows it; keep it short.
# Same as English.
chat-composer-percent = { $percent }%
# The share used, in the gauge's popover.
chat-composer-percent-used = 已用 { $percent }%
# The gauge's tooltip and accessible name when the window was never measured.
chat-composer-gauge-unmeasured = 上下文視窗：尚未量測
# The gauge's tooltip and accessible name. $percent is the share used.
chat-composer-gauge = 上下文視窗：已用 { $percent }%
# A suggested summary's tooltip. $title is its whole title, $ago how old it is.
chat-composer-attach-summary = 附加「{ $title }」的摘要，儲存於 { $ago }

# Send's tooltip. $does is what a click does, $hint the key hint.
# Same as English.
chat-composer-send-tip = { $does } · { $hint }
# A problem strip's sentence with the Harness's reason after it. $sentence has no final full stop.
chat-composer-with-reason = { $sentence }：{ $reason }

chat-composer-open-in-kaneo = 在 Kaneo 中開啟 { $name }
chat-composer-open-in-issues = 在議題檢視中開啟 { $name }
