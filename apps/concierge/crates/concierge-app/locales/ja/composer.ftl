## The composer: its buttons, popups, strips, the model picker's words, and the dialogs that move things between Accounts.

# The composer button that opens the file chooser. Tooltip.
composer-attach-files = ファイルを添付
# The Remove button on an Attachment chip. Tooltip.
composer-attachment-remove = この添付ファイルを削除
# The composer's Stop button, while a turn runs. Tooltip and accessibility label.
composer-stop = 停止
# The composer's Send button. Accessibility label; the tooltip is the send key.
composer-send = 送信

# What the empty field says: $agent is the Harness's agent name, such as Claude. Keep it on one line.
composer-placeholder = { $agent } に何でも質問。/ でコマンド、@ でファイル。

# Shown when a directory is dropped on the composer.
composer-attachments-no-folders = フォルダはメッセージに添付できません。代わりに、入力欄の下の「+」でタスクに添付してください。

# Shown when a directory is dropped on the Quick panel, which has no button that attaches a Folder.
composer-attachments-no-folders-quick = フォルダはメッセージに添付できません。メインウィンドウでタスクを開いて添付してください。

# Shown when more files are added than a message takes. $max is the limit.
composer-attachments-too-many = 1 通のメッセージに添付できるのは最大{ $max }件です。

## The "/" and "@" popups.

# The tag on a slash command that only works in Claude Code's terminal; keep it short.
composer-popup-terminal-only = ターミナル専用
# The file popup, while the first search runs.
composer-popup-searching = ファイルを探しています…
# The file popup, when nothing matched.
composer-popup-no-files = ファイルなし
# What the "@" popup calls where a file was found; keep it short.
composer-place-folder = フォルダ
composer-place-project = プロジェクト
composer-place-scratch = 作業用領域
composer-place-output = 出力
composer-place-home = ホーム

## The model picker.

# What the model picker says for a model or thinking level left to the Harness when it can't name it.
composer-model-default = デフォルト
# The model button's tooltip before the Harness has started and listed its models. $agent is the Harness's agent name.
composer-model-tip-empty = { $agent } の起動後にモデルが表示されます
# The model button's tooltip once models are listed.
composer-model-tip = 次のメッセージから、このタスクが使うモデルと思考レベル
# The picker's empty state. $agent is the Harness's agent name.
composer-model-empty = { $agent } の起動後にモデルが表示されます。
# Why another Harness's models can't be picked once the Task has sent. $harness is the Harness's name.
composer-model-held = { $harness } を使うには、新しいタスクを開始してください
# The picker's footer menu heading for the Task's Access level.
composer-footer-access = アクセスレベル
# The picker's footer menu heading for the Task's Approval mode.
composer-footer-approval = 承認モード

## The context window meter.

# The meter popover's title.
composer-context-title = コンテキストウィンドウ
# How much of the context window is used. $percent is a whole number.
composer-context-used = { $percent }% 使用

## The Folders this Machine hasn't mapped, above the composer.

# What the strip says when the daemon refused a message for Folders it can't name here.
composer-unmapped-refused = このマシンにないフォルダがあります。
# The strip's button that sends the message anyway, when one Folder is unmapped.
composer-unmapped-send-without-one = 除外して送信
# The same button when several Folders are unmapped.
composer-unmapped-send-without-many = 除外して送信
# The button that asks for the directory a Folder is in here, when several Folders are listed. $name is the Folder's name.
composer-unmapped-map-named = { $name } を割り当て…
# The same button when one Folder is listed.
composer-unmapped-map = 割り当て…
# That button's tooltip for a Folder attached on another Machine. $machine is that Machine's name, $path where it sits.
composer-unmapped-attached-on = { $machine } で { $path } として添付済み

## The voice button's status line.

# A failed dictation's button that tries again.
composer-voice-retry = 再試行
# A failed dictation's button that downloads the speech model again.
composer-voice-redownload = 再ダウンロード

## The Ensemblr Bridge strip.

# The button that opens Settings' Ensemblr Bridge section; keep it short.
composer-bridge-defaults = デフォルト…
# That button's tooltip.
composer-bridge-defaults-tip = 設定の Ensemblr ブリッジを開く

## Where a Task syncs: the Account chip and its menu, and the sign-out and move dialogs.

# The line under This Machine only in a picker.
composer-placement-this-machine-detail = このマシンにだけ保存されます。どの同期サーバーにも送られません。
# What a group, a picker or a mark calls a thing whose Account this Machine has left.
composer-placement-unknown-account = 別のアカウント
# The composer's Account chip tooltip, after the Account's name and detail.
composer-placement-chip-tooltip = このタスクの同期先です。送信前に設定してください。
# The name of the place for things that never sync.
composer-placement-this-machine-only = このマシンのみ
# The line under an Account this Machine has left, in a picker.
composer-placement-account-gone = このマシンは、このアカウントからサインアウトしています。
# The line under an Account that has an Alias. $email is its address, $host its server.
composer-placement-detail-alias = { $host } 上の { $email }
# The line under an Account in a picker. $host is its server.
composer-placement-detail-syncs = { $host } 経由で同期

# A count in the sign-out line.
composer-placement-count-project = { $count ->
   *[other] プロジェクト{ $count }件
}
composer-placement-count-task = { $count ->
   *[other] タスク{ $count }件
}
composer-placement-count-automation = { $count ->
   *[other] オートメーション{ $count }件
}
composer-placement-count-skill = { $count ->
   *[other] スキル{ $count }件
}
# Joins the counts in the sign-out line. $rest is the earlier counts, already separated by commas.
composer-placement-list-end = { $rest }、{ $last }

# The sign-out dialog's line when nothing of the Account is here.
composer-placement-leaving-none = このアカウントのデータは、このマシンにありません。
# What signing out removes. $list is the counts, such as "2 Projects and 1 Task". The Sync server keeps them.
composer-placement-leaving-kept = { $list }がこのマシンから削除されます。同期サーバーには残り、復旧キーで再びサインインすると戻ります。
# The same when a Project is among them.
composer-placement-leaving-kept-projects = { $list }がこのマシンから削除されます。同期サーバーには残り、復旧キーで再びサインインすると戻ります。プロジェクトのタスク、メモリ、オートメーションも一緒に削除されます。
# What signing out removes when this is the Account's last Machine, so the server keeps nothing.
composer-placement-leaving-last = { $list }がこのマシンから削除されます。
# The same when a Project is among them.
composer-placement-leaving-last-projects = { $list }がこのマシンから削除されます。プロジェクトのタスク、メモリ、オートメーションも一緒に削除されます。

# The warning when this Machine is the Account's last.
composer-placement-last-machine = このマシンは、アカウントの最後のマシンです。サインアウトすると、アカウントとその中のすべてが同期サーバーから削除されます。この操作は取り消せません。
# The warning when the server's list of Machines hasn't been read.
composer-placement-last-machine-maybe = このマシンは、アカウントの最後のマシンかもしれません。同期サーバーがマシンの一覧を返していません。最後の場合、サインアウトすると、アカウントとその中のすべてが同期サーバーから削除されます。この操作は取り消せません。
# The sign-out dialog's title. $account is the Account's address.
composer-placement-sign-out-question = { $account } からサインアウトしますか？
# The sign-out dialog's title once the sign-out failed.
composer-placement-sign-out-failed = { $account } からサインアウトできませんでした
# The sign-out dialog's checkbox, followed by a picker of where to move things.
composer-placement-move-first = 先に次の場所へ移動
# The sign-out dialog's body while it counts what leaves.
composer-placement-counting = このマシンから削除される内容を数えています…
# The sign-out dialog's button while things move. $done is the one being moved, $total how many.
composer-placement-signing-progress = { $done } / { $total } を移動中…
# The sign-out dialog's button while it signs out.
composer-placement-signing-out = サインアウト中…
# The sign-out dialog's button when this is the Account's last Machine.
composer-placement-sign-out-delete = サインアウトしてアカウントを削除
# The sign-out dialog's button.
composer-placement-sign-out = サインアウト

# The move dialog's line for a Project: what moves with it. Nothing is removed from a server.
composer-placement-move-project = タスク、指示、メモリ、オートメーションも一緒に移動します。
# The same for a Project that syncs through $host, whose first copy is removed.
composer-placement-move-project-removed = タスク、指示、メモリ、オートメーションも一緒に移動します。{ $host } からは完全に削除されます。
# The move dialog's line for an Automation.
composer-placement-move-automation = 実行履歴も一緒に移動します。
# The same for an Automation that syncs through $host.
composer-placement-move-automation-removed = 実行履歴も一緒に移動します。{ $host } からは完全に削除されます。
# The move dialog's line for a Task or a Skill that syncs through $host.
composer-placement-move-removed = { $host } からは完全に削除されます。
# The move dialog's title. $name is the thing's name.
composer-placement-move-question = 「{ $name }」を移動
# The move dialog's title once the move failed.
composer-placement-move-failed = 「{ $name }」を移動できませんでした
# The move dialog's label before the picker of where to move to.
composer-placement-move-to = 移動先
# The move dialog's button while it moves.
composer-placement-moving = 移動中…
# The move dialog's button after a refusal.
composer-placement-move-retry = 再試行
# The move dialog's button.
composer-placement-move = 移動

# The strip above the composer for a message that takes files from another Account's things to the Task's server. $count is the number of files, $from picks the source (machine, others or account), $name is the Account's name, $host the server.
composer-placement-reach = このメッセージは、{ $from ->
    [machine] このマシンだけに保存されている
    [others] 別のアカウントの
   *[account] { $name } の
}ファイル{ $count }件を { $host } に送ります。

## The Quick panel, the file right-click menu and the daemon start notices.

# Quick panel, Account picker button tooltip. $account is the Account the next click moves to.
composer-quick-account-tip = このチャットの同期先です。クリックすると { $account } に切り替わります。

# Quick panel, line under the box while no Harness is set up.
composer-quick-setup-missing = Concierge はまだセットアップされていません。

# Quick panel, button beside that line; opens Concierge's Setup screen. Keep it short.
composer-quick-setup-open = Concierge を開く

# Quick panel, button that moves the Chat to the Main window. Keep it short.
composer-quick-pop-out = メインウィンドウで開く

# Quick panel, the agent's name before the daemon names a Harness; the subject of the sentences below.
composer-quick-agent-generic = エージェント

# Quick panel, working line while the agent has not answered yet. $agent is its name.
composer-quick-thinking = { $agent } が考え中…

# Quick panel, card title when the Chat waits for a permission. $agent is its name.
composer-quick-permission-title = { $agent } が続けるには許可が必要です

# Quick panel, the card's explanation.
composer-quick-permission-why = メインウィンドウで回答してください。

# Quick panel, the card's button; opens the permission in the Main window.
composer-quick-permission-review = 許可を確認

# File menu, item that opens the file.
composer-menu-open = 開く

# File menu, item that shows the file in the file manager.
composer-menu-show-in-folder = フォルダで表示

# File menu, item that asks which app opens the file.
composer-menu-open-with = このアプリで開く…

# File menu, item that puts the file's path on the clipboard.
composer-menu-copy-path = パスをコピー

# File menu, item that puts the picture on the clipboard.
composer-menu-copy-image = 画像をコピー

# File menu, item that makes a SKILL.md a new Skill.
composer-menu-add-to-skills = スキルに追加…

# File menu, greyed-out line when the file is gone.
composer-menu-missing = このファイルはディスク上にありません

# Error notice when copying a picture fails. $reason is the system's reason.
composer-menu-copy-image-failed = 画像をコピーできませんでした。もう一度お試しください。（{ $reason }）

# Settings note under Restart on macOS: what restarting goes through.
composer-parts-service-restarts-launchd = デーモンの launchd エージェントを再起動します。

# Settings note under Restart on Linux: what restarting goes through.
composer-parts-service-restarts-systemd = デーモンの systemd ユーザーユニットを再起動します。

# Notice title when the app could not start the daemon.
composer-parts-service-failed-title = Concierge をバックグラウンドで起動できませんでした。

# Notice detail. $reason is why it failed.
composer-parts-service-failed-detail = 「再試行」を選ぶか、そのままお待ちください。Concierge は再試行を続けます。（{ $reason }）

# Notice title when the daemon starts but keeps stopping.
composer-parts-service-stopping-title = Concierge がバックグラウンドで繰り返し停止しています。

# Notice detail. $log says where to look: a file path on macOS, a command on Linux.
composer-parts-service-stopping-detail = 「再試行」を選んでください。繰り返し停止する場合は、ログに理由が記録されているかもしれません：{ $log }

# Notice title while the app starts the daemon.
composer-parts-service-starting = Concierge を起動中…

# Shown in the history when Edit can't put a message back. $held is how many Attachments the message box holds, $most how many a message takes.
composer-too-many-attachments = 入力欄には添付ファイルが{ $held }件あります。1通に添付できるのは{ $most }件までです。いくつか外してから、もう一度「編集」を選んでください。
