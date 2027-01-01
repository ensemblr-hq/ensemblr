## A Task's timeline: its status words, tool lines, Subagents, outputs and the Task view's header and controls.

# What a Subagent's card says when Claude gave it no description.
timeline-subagent-undescribed = サブエージェント
# How many Subagents are running, in words.
timeline-subagents-running = { $count ->
   *[other] サブエージェント{ $count }件を実行中
}

# The line under a file's name: what the Task did to it.
timeline-file-created = 作成済み
# The line under a file's name: what the Task did to it.
timeline-file-changed = 変更済み
# The line under a file's name when the file isn't there any more.
timeline-file-missing = 見つかりません

# The heading of the Work files section. $count is how many files there are.
timeline-work-files-heading = 作業ファイル（{ $count }）

## The screen of a deleted Task.

# What the screen of a deleted Task says.
timeline-task-deleted = このタスクは削除されました
# The button on that screen, which closes the Task; keep it short.
timeline-deleted-back = 戻る

## The Outputs panel and its toggle.

# The tooltip of the header icon that shows the Outputs panel.
timeline-outputs-show = 出力を表示
# The tooltip of the header icon that hides the Outputs panel.
timeline-outputs-hide = 出力を隠す
# The header icon's label while the panel is hidden. $count is how many Outputs there are.
timeline-outputs-toggle-count = 出力 { $count }
# The tooltip of an Output that lives on another Machine. $machine is its name, $path the file's path there.
timeline-output-on-machine-path = { $machine } 上：{ $path }
# The line under the name of an Output that lives on another Machine. $machine is its name.
timeline-output-on-machine = { $machine } 上

## The Task view's timeline lines.

# The label of a printed command's output when the command has no name.
timeline-command-output = コマンドの出力
# A notice's link; keep it short.
timeline-open-network-settings = ネットワーク設定を開く
# A notice's link; keep it short.
timeline-open-connectors = コネクタを開く
# A notice's link that picks a stopped turn up again; keep it short.
timeline-continue = 続ける
# The heading when the user declined to answer questions. $agent is the agent's name, $count how many questions it asked.
timeline-declined-questions = { $count ->
   *[other] { $agent } の質問への回答を断りました
}
# The word on an approval line the user allowed.
timeline-approval-allowed = 許可
# The word on an approval line the user denied.
timeline-approval-denied = 拒否
# The word on an approval line that was withdrawn before the user answered.
timeline-approval-withdrawn = 取り下げ

## A Subagent's card, and a message that waits or was refused.

# What a Subagent's card says when it was stopped before it reported.
timeline-subagent-stopped = 何も報告しないまま停止しました。
# What a Subagent's card says while it has no result.
timeline-subagent-no-result = まだ結果はありません。
# What the card of a Subagent that Concierge started says until it writes or does anything.
timeline-subagent-starting = 起動しています…
# What a held message says it waits for. $machine is the Machine's name.
timeline-held-for-machine = { $machine } の処理が終わるまで待機中
# What a held message says when it waits for a Machine the Task didn't name.
timeline-held-other-machine = 別のマシンの処理が終わるまで待機中
# What a message held for this Task's own turn says.
timeline-held-here = このタスクが空くまで待機中
# What a refused message says. $reason is why the daemon refused it.
timeline-not-sent = 送信されませんでした：{ $reason }
# A refused message's button; keep it short.
timeline-retry = 再試行
# A refused message's button that sends it without the Folders this Machine hasn't mapped; keep it short.
timeline-send-without-it = 除外して送信
# A refused message's button that puts it back in the message box; keep it short.
timeline-edit = 編集
# The tooltip of that button.
timeline-edit-tip = メッセージ欄に戻す

## A failed turn.

# Under a failed turn: what to do next. Case: signing in helps.
timeline-failure-next-sign-in = サインインしてから、メッセージをもう一度送信してください。
# Case: Pi, which is signed in from its own program. Keep pi and /login as they are.
timeline-failure-next-pi = ターミナルで pi を実行して /login と入力してから、メッセージをもう一度送信してください。
# Case: it failed on another Machine, where signing in has to happen. $agent is the agent's name.
timeline-failure-next-elsewhere = これを実行したマシンで { $agent } にサインインしてください。
# Case: a rate limit or billing.
timeline-failure-next-plan = 料金プランと請求情報を確認してから続けてください。
# Case: the message itself was declined.
timeline-failure-next-change = メッセージを変更して、もう一度送信してください。
# Case: sending the message again may work.
timeline-failure-next-again = メッセージをもう一度送信してください。
# Case: the provider blocked the account. Details is the toggle under this line.
timeline-failure-next-blocked = 理由はプロバイダーが「詳細」に示しています。解消してから、メッセージをもう一度送信してください。
# Case: the provider is down.
timeline-failure-next-wait = しばらくしてから、メッセージをもう一度送信してください。
# Case: the account may not use the model.
timeline-failure-next-model = 別のモデルを選んでから、メッセージをもう一度送信してください。
# Case: the conversation is too long.
timeline-failure-next-context = メッセージを短くするか、新規チャットを始めてください。
# Case: a limit, or the agent cancelled. Continue is the button under this line.
timeline-failure-next-continue = 「続ける」で、止まったところから再開できます。

## The permission card's buttons.

# The permission card's note while the Task is held back. $held is the reason without its final full stop.
timeline-permission-held = { $held }。セッションが終わったら回答してください。
# The permission card's button that denies the call; keep it short.
timeline-permission-deny = 拒否
# The permission card's button that allows this one call, beside a lasting allow; keep it short.
timeline-permission-allow-once = 今回のみ許可
# The permission card's button that allows the call; keep it short.
timeline-permission-allow = 許可

## The Task view's menus, header and footer.

# A right-click menu's item that copies the selected text; keep it short.
timeline-menu-copy = コピー
# A right-click menu's item that selects all the text; keep it short.
timeline-menu-select-all = すべてを選択
# The tooltip of the button in the Task header that opens its Access level, Approval mode and Grants.
timeline-reach-tip = アクセスレベル、承認モード、許可
# When an Approval mode stops to ask, in a few words; starts lowercase and follows the Access level's name.
timeline-approval-ask = 実行前に確認
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-auto = 完全削除の前に確認
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-never-ask = コネクタのみ確認
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-ask-line = 実行前に確認
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-auto-line = 完全削除の前に確認
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-never-ask-line = コネクタのみ確認
# The error above the composer when the agent stopped. $agent is its name, $reason says why without a final full stop.
timeline-agent-stopped = { $agent } が停止しました：{ $reason }。次のメッセージで再開します。
# Who a Task was shared by when the name isn't known.
timeline-the-owner = オーナー
# The empty Task's invitation. $agent is the agent's name.
timeline-say-what-you-need = 必要なことを伝えてください。{ $agent } は最初のメッセージから始めます。

# The history's line when the Task's Approval mode changed. $mode is its name.
timeline-notice-approval-mode = 承認モードを { $mode } に変更しました。
# The history's line when the Task's model changed. $model is its name.
timeline-notice-model = モデルを { $model } に変更しました。
# The history's line when the Task's thinking level changed. $level is its name.
timeline-notice-thinking-level = 思考レベルを { $level } に変更しました。
# The history's line when the Task's Access level changed. $access is its name.
timeline-notice-access-level = アクセスレベルを { $access } に変更しました。
# The history's line when a Folder was attached read and write. $path is the Folder's path.
timeline-notice-folder-attached = フォルダ { $path } を追加しました。
# The history's line when a Folder was attached read only. $path is the Folder's path.
timeline-notice-folder-attached-read-only = フォルダ { $path } を読み取り専用で追加しました。
# The history's line when a Folder was made read only. $path is the Folder's path.
timeline-notice-folder-made-read-only = フォルダ { $path } を読み取り専用にしました。
# The history's line when a Folder was made read and write. $path is the Folder's path.
timeline-notice-folder-made-read-write = フォルダ { $path } を読み書き可能にしました。
# The history's line when a Folder was detached. $path is the Folder's path.
timeline-notice-folder-detached = フォルダ { $path } を外しました。
# The history's line when the Task was archived.
timeline-notice-archived = アーカイブしました。
# The history's line when the Task came back from the archive.
timeline-notice-unarchived = アーカイブから戻しました。
# The history's line when the user stopped a turn.
timeline-notice-stopped = 停止しました。
