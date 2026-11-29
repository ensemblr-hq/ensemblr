## The chat tab strip: tab labels, menus, the tooltip, and each Session's notification.

# A draft tab's label, and a Session's label before it has a name; keep it short.
chat-tabs-new-chat = 新規チャット
# The strip's new tab button.
chat-tabs-new-tab = 新規チャットタブ
# A tab's close button.
chat-tabs-close = タブを閉じる
# A working sub-agent's tab menu says this beside its Close row, which can't be picked until the sub-agent is idle.
chat-tabs-close-working = 作業中
# A tab's menu: rename.
chat-tabs-rename = 名前を変更…
# The strip's accessible name.
chat-tabs-strip = チャットタブ
# The rename field's placeholder.
chat-tabs-rename-placeholder = タブ名
# The Closed tabs button's tooltip.
chat-tabs-closed-tabs = 閉じたタブ

# A preview tab's accessible name. $name is its file.
chat-tabs-preview = { $name }（プレビュー）
# A preview tab's tooltip, after its file on the first line. $path is the file.
chat-tabs-preview-tip =
    { $path }
    プレビュー：次に開くファイルがこのタブに入ります。ダブルクリックで固定します。

# The overflow menu's button; keep it short. $count is how many tabs it holds.
chat-tabs-more = 他 { $count }件
# What a screen reader calls the overflow button. $more is its label, $marks what the hidden chats carry.
chat-tabs-more-name = { $more }。表示されていないチャット：{ $marks }

# A tab's tooltip while a Continue at reset is armed. $said is what failed, $continues when it sends.
chat-tabs-armed-line = { $said } · { $continues }
# A share of the context window, in a tab's tooltip. $percent is a whole percent.
chat-tabs-context = コンテキスト { $percent }%
# An unread tab's accessible name. $label is the tab's label.
chat-tabs-unread = { $label }（未読）

# A notice after a tab closed with messages still queued. $count is how many.
chat-tabs-dropped = { $count ->
   *[other] タブを閉じたため、キューにあった { $count }件のメッセージも破棄されました。
}

# A Session's notification body. $workspace is the Workspace's name.
chat-tabs-finished = { $workspace } で完了しました
# A Session's notification body when it asks a question.
chat-tabs-question = { $workspace } であなたへの質問があります
# A Session's notification body when it waits for an approval.
chat-tabs-approval = { $workspace } であなたの承認が必要です
# A Session's notification body when its turn failed. $phrase says what failed.
chat-tabs-failed = { $workspace }：{ $phrase }
# A Session's notification body when its Harness went silent during a turn.
chat-tabs-not-responding = { $workspace } で応答がありません

# The title of the confirmation before closing a tab.
chat-tabs-close-question = このタブを閉じますか？
# The confirmation's button.
chat-tabs-close-anyway = タブを閉じる
# What closing a tab loses, under the question: a running turn.
chat-tabs-loss-turn = エージェントはまだ作業中です。閉じるとセッションが停止します。
# What closing a tab loses: queued messages. $count is how many.
chat-tabs-loss-queued = { $count ->
   *[other] キューにある { $count }件のメッセージも破棄されます。
}
# What closing a tab loses: a message being written.
chat-tabs-loss-text = 入力中のメッセージも破棄されます。

# A Session branch's tab until its summary lands.
chat-tabs-branching = 分岐中…
