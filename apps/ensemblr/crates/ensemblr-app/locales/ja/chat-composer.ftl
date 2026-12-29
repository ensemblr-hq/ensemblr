## The composer: placeholders, the send key hint, the tray, the queue, the popups, the model picker and the context gauge.

# The empty field, in a draft tab and a Session's alike.
# $forge is github, gitlab or other; the field names the Project's own request kind.
chat-composer-placeholder = { $forge ->
    [github] エージェントにメッセージ。@ でファイルやチャットを添付、# で課題やプルリクエストを添付、/ でコマンド、! でシェル
    [gitlab] エージェントにメッセージ。@ でファイルやチャットを添付、# で課題やマージリクエストを添付、/ でコマンド、! でシェル
   *[other] エージェントにメッセージ。@ でファイルやチャットを添付、# で課題やプルリクエスト・マージリクエストを添付、/ でコマンド、! でシェル
}

# The line in the box while the draft is a `!` shell command.
chat-composer-shell-cue = ドックの新しいターミナルで実行します。エージェントもその出力を確認します。

# Send's tooltip while the draft is a `!` shell command.
chat-composer-run-in-dock = ドックで実行

# Send with a `!` and no command after it.
chat-composer-shell-empty = ! の後にコマンドを入力してから送信してください。

# The composer's accessible name.
chat-composer-field = メッセージ

# The Send button.
chat-composer-send = 送信

# The Stop button.
chat-composer-stop = 停止

# Stop's tooltip.
chat-composer-stop-tooltip = ターンを停止

# The attach button's tooltip.
chat-composer-attach = ファイルを添付

# A tray item's remove button.
chat-composer-remove = 削除

# An attachment chip's tooltip while the daemon stores it.
chat-composer-still-attaching = 添付が済むと開けます

# The opened tray's way back to two rows.
chat-composer-fewer-attachments = 表示を減らす

# The tooltip on the problem strip's close button.
chat-composer-dismiss = 閉じる

# A token's mark while the daemon stores it.
chat-composer-storing = 添付中…

# The `#` popup with neither Linear nor GitHub to ask.
chat-composer-no-tracker = 課題トラッカーが接続されていません

# The `#` popup when no issue or pull request matches.
chat-composer-no-issues = 一致する課題、プルリクエスト、マージリクエストはありません

# The `#` popup while the daemon looks for issues and pull requests.
chat-composer-listing-issues = 課題とプルリクエスト・マージリクエストを検索中…

# The `/` popup when what was typed matches none.
chat-composer-no-commands = 一致するスラッシュコマンドはありません

# The `/` popup when the agent listed none to match.
chat-composer-none-listed = このエージェントはスラッシュコマンドを提供していません

# The `/` popup while the daemon looks up the agent's commands.
chat-composer-listing-commands = スラッシュコマンドを検索中…

# The `@` popup with nothing to list.
chat-composer-no-files = 一致するファイルはありません

# The `@` popup when the search failed.
chat-composer-search-failed = ファイルを検索できませんでした

# The `@` popup while the index is still being built and nothing matched yet.
chat-composer-indexing-none = ファイルをインデックス中：まだ一致するものはありません

# The `@` popup while the index is still being built.
chat-composer-indexing = インデックス中：さらに一致するファイルが出る場合があります

# The `@` popup past the index's cap.
chat-composer-capped = このワークツリーの一部だけがインデックスされています

# Why something couldn't go to the daemon.
chat-composer-not-connected = デーモンに接続されていないため、何も送信されませんでした。

# Send while an attachment is still on its way.
chat-composer-still-storing = 添付が終わってから送信してください。

# A file on this computer that couldn't be read to send to another one.
chat-composer-unreadable = そのファイルを読み取れなかったため、送信できませんでした。

# A folder dropped on a chat whose Workspace is on another computer.
chat-composer-folder-remote = このコンピューターのフォルダは、別のコンピューターのワークスペースには送れません。ファイルを添付するか、そのコンピューター上のフォルダを選んでください。

# A pasted picture that couldn't be kept.
chat-composer-picture-unkept = 貼り付けた画像を保存できませんでした。
# An attachment refused while its Workspace moves to another Environment.
chat-composer-switching = ワークスペースの環境を切り替えている間は添付できません。切り替えが終わってからもう一度お試しください。

# Edit on a queued message that has already left the queue.
chat-composer-queued-gone = このメッセージはすでにキューから外れています。下書きは変更されていません。

# A message refused because the Workspace blocks follow-ups.
chat-composer-blocked = ターンの実行中で、フォローアップは終了まで待機します。終了後にもう一度送信するか、「今すぐ送信」を使ってください。

# Retry or Edit prompt on a turn whose prompt the window no longer holds.
chat-composer-prompt-gone = そのターンのプロンプトは読み込まれていません。そこまでスクロールして、もう一度お試しください。

# The Continue recovery button label.
chat-composer-continue = 続行

# The strip's word on a queue a stop or a failure held.
chat-composer-parked = 保留中：ターンが停止しました。再開すると順番に送信します。

# Resume.
chat-composer-resume = 再開

# A queued message's buttons.
chat-composer-edit-queued = 編集

# Send a queued message at once, out of its turn.
chat-composer-send-queued-now = 今すぐ送信

# A queued message's grip.
chat-composer-drag-queued = ドラッグして並べ替え

# The model picker's button when the tab runs on the Harness's default.
chat-composer-default-model = 既定のモデル

# The model picker's accessible name.
chat-composer-pick-model = モデルを選択

# The catalogue not there yet.
chat-composer-no-models = モデルはデーモンが応答すると読み込まれます

# The gauge's popover title.
chat-composer-context = コンテキストウィンドウ

# The gauge of a window that was never measured.
chat-composer-not-measured = まだ計測されていません

# Before an empty chat's suggested summaries of the Workspace's earlier chats.
chat-composer-earlier-chats = 以前のチャット

# An attachment chip's tooltip: what a click on it opens. $name is the attachment.
chat-composer-open-attachment = { $name } を開く
# A folder chip's tooltip: a click shows it in the file manager.
chat-composer-reveal-attachment = { $name } をファイルマネージャーで表示
# A Linear issue chip's tooltip: a click opens it in the Issues view.
chat-composer-open-in-linear = { $name } を Linear で開く
# A GitHub issue or pull request chip's tooltip.
chat-composer-open-in-browser = { $name } をブラウザで開く
# A Session chip's tooltip: a click brings its tab to the front.
chat-composer-show-chat = { $name } へ移動
# A terminal chip's tooltip: a click shows it in the Dock.
chat-composer-show-terminal = { $name } をドックで表示
# The tray's count of the cards past its two rows; keep it short.
chat-composer-more-attachments = 他 { $count }件

# A `#` row's tag for a Linear issue when its organization has no name; Linear is a product name.
# Same as English.
chat-composer-linear = Linear
# A `#` row's tag for a Linear issue: its organization, a dot and its state as its team names it.
chat-composer-linear-tag = { $organization } · { $state }
# A `#` row's tag for a pull request (GitHub) or merge request (GitLab), which says its state in words as its mark does in shape. $forge is github, gitlab or other.
chat-composer-pull-request = { $forge ->
    [gitlab] マージリクエスト
   *[other] プルリクエスト
}
# A `#` row's tag for a draft pull or merge request. $forge is github, gitlab or other.
chat-composer-pull-request-draft = { $forge ->
    [gitlab] ドラフトのマージリクエスト
   *[other] ドラフトのプルリクエスト
}
# A `#` row's tag for a merged pull or merge request. $forge is github, gitlab or other.
chat-composer-pull-request-merged = { $forge ->
    [gitlab] マージ済みのマージリクエスト
   *[other] マージ済みのプルリクエスト
}
# A `#` row's tag for a closed pull or merge request. $forge is github, gitlab or other.
chat-composer-pull-request-closed = { $forge ->
    [gitlab] クローズ済みのマージリクエスト
   *[other] クローズ済みのプルリクエスト
}
# An `@` row's tag for another Session: what it is in its delegation tree, and whether its tab is closed.
chat-composer-tag-chat = チャット
chat-composer-tag-chat-closed = 閉じたチャット
chat-composer-tag-manager = マネージャー
chat-composer-tag-manager-closed = 閉じたマネージャー
chat-composer-tag-leaf = リーフ
chat-composer-tag-leaf-closed = 閉じたリーフ

# The queue's strip, over its messages. $count is how many.
chat-composer-queued = { $count ->
   *[other] キュー内のメッセージ { $count }件
}
# Why another Harness's model is disabled once a Session has sent. $model is the model.
chat-composer-other-harness = { $model } を使うには新しいチャットを開始してください

# A thinking level's name.
chat-composer-level-low = 低
chat-composer-level-medium = 中
chat-composer-level-high = 高
chat-composer-level-xhigh = 超高
chat-composer-level-max = 最大

# The send key's hint when Enter sends.
chat-composer-send-hint-enter = ↵ 送信 · ⇧↵ 改行
# The send key's hint when the secondary key sends. $key is the key glyph, ⌘↵ or Ctrl+↵.
chat-composer-send-hint-mod-enter = { $key } 送信 · ↵ 改行

# Send's tooltip when a plain click starts a turn.
chat-composer-send-does-start = 送信
# Send's tooltip when a plain click steers the running turn.
chat-composer-send-does-steer = 実行中のターンに送信。キューに追加は ⌥↵
# Send's tooltip when a plain click queues the message.
chat-composer-send-does-queue = このターンの後に送るようキューに追加。今すぐ送信は ⌘⇧↵
# Send's tooltip when follow-ups wait for the turn.
chat-composer-send-does-refuse = フォローアップはターンの終了まで待機します。今すぐ送信は ⌘⇧↵

# Tokens used of the window's, in the gauge's popover. $used and $window are formatted counts.
chat-composer-tokens = { $used } / { $window }
# The share used, as the gauge's button shows it; keep it short.
chat-composer-percent = { $percent }%
# The share used, in the gauge's popover.
chat-composer-percent-used = { $percent }% 使用
# The gauge's tooltip and accessible name when the window was never measured.
chat-composer-gauge-unmeasured = コンテキストウィンドウ：まだ計測されていません
# The gauge's tooltip and accessible name. $percent is the share used.
chat-composer-gauge = コンテキストウィンドウ：{ $percent }% 使用
# A suggested summary's tooltip. $title is its whole title, $ago how old it is.
chat-composer-attach-summary = { $ago }に保存した「{ $title }」の要約を添付

# Send's tooltip. $does is what a click does, $hint the key hint.
chat-composer-send-tip = { $does } · { $hint }
# A problem strip's sentence with the Harness's reason after it. $sentence has no final full stop.
chat-composer-with-reason = { $sentence }：{ $reason }

# A `#` row's tag for an issue that is closed. $forge is github, gitlab or other; GitHub and GitLab are product names.
chat-composer-issue-closed-tag = { $forge ->
    [github] クローズ済みの GitHub 課題
    [gitlab] クローズ済みの GitLab 課題
   *[other] クローズ済みの課題
}

chat-composer-open-in-kaneo = { $name } を Kaneo で開く
chat-composer-open-in-issues = { $name } を課題ビューで開く
