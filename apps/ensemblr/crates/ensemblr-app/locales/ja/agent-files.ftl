## Builder C's words (phase 11): the attach-and-link button and its menu, the linked row, the offer to link a folder outside the Workspace, the prompt's Restore item, the checkpoint picker, and the restore dialog.

# The attach-and-link button's tooltip.
agent-files-menu = フォルダや要約を添付、またはディレクトリをリンク
# The attach-and-link button's label while no directory is linked.
agent-files-add = フォルダを追加
# The menu's heading over the directories linked lately.
agent-files-recent = 最近
# The menu's heading over the Workspace's saved Session summaries, shown only when there is one to attach.
agent-files-summaries = 要約
# A summary's row: its title and when it was saved.
agent-files-summary-row = { $title } · { $ago }
# The menu's Recent heading with nothing under it.
agent-files-no-recent = リンクしたディレクトリはまだありません
# The folder picker's accept button for Attach Folder….
agent-files-pick-attach = 添付
# The folder picker's accept button for Link Directory….
agent-files-pick-link = リンク
# The linked row's label.
agent-files-linked = リンク済み
# The linked row's tooltip: what a link lets the agent do, and what it doesn't hold back (ADR 0109).
agent-files-linked-tooltip = エージェントはこれらのフォルダを読み取れます。ファイルツールでは書き込めませんが、権限モードが先に確認しない限り、シェルコマンドでは書き込めます。
# The linked row while a turn runs and the change waits.
agent-files-pending = 次の送信で反映されます
# A linked directory's remove button.
agent-files-unlink = リンクを解除
# The offer's button.
agent-files-link-it = ディレクトリをリンク
# The offer's dismiss button.
agent-files-dismiss = 閉じる
# The offer beside a folder the Workspace doesn't hold.
agent-files-outside = { $path } はこのワークスペースの外にあります。
# A prompt's menu item.
agent-files-restore-item = ファイルをこのターンの前の状態に復元…
# Why a prompt's Restore item is off. Case: turns-running.
agent-files-blocked-turns-running = このワークスペースのエージェントが終わるまでお待ちください。
# Why a prompt's Restore item is off. Case: disconnected.
agent-files-blocked-disconnected = Ensemblr がデーモンに接続されていません。
# Why a prompt's Restore item is off. Case: pruned.
agent-files-blocked-pruned = このチェックポイントはもうありません。保持されるのは最新の 200 件だけです。
# The restore dialog's title once the restore failed.
agent-files-restore-failed = ファイルを復元できませんでした
# The picker's title.
agent-files-picker-title = チェックポイントを復元
# The picker's line under its title.
agent-files-picker-note = ターンの開始ごとに、ワークスペースのファイルが保存されます。どのターンの前の状態に戻すかを選んでください。
# The picker with nothing to list.
agent-files-picker-empty = チェックポイントはまだありません。ターンの開始ごとに 1 つ保存されます。
# A backup's line in the picker: the files as they were before a restore.
agent-files-backup = 復元前のファイル
# A checkpoint whose chat is gone.
agent-files-no-chat = 閉じたチャット
# How long ago, in the picker's words.
agent-files-ago-just-now = たった今
# How long ago, in the picker's words.
agent-files-ago-minutes = { $minutes } 分前
# How long ago, in the picker's words.
agent-files-ago-hours = { $hours } 時間前
# How long ago, in the picker's words.
agent-files-ago-yesterday = 昨日
# How long ago, in the picker's words.
agent-files-ago-days = { $days } 日前
# `files` files.
agent-files-count-files = { $files ->
   *[other] { $files }個のファイル
    }
# The restore dialog's title.
agent-files-restore-title-some = ファイルを「{ $prompt }」の前の状態に復元しますか？
# The restore dialog's title. Case: none.
agent-files-restore-title-none = ファイルをこのターンの前の状態に復元しますか？
# The dialog's heading over the files.
agent-files-files-change-none = ファイルの変更はありません。ファイルは元のままです。
# The dialog's heading over the files.
agent-files-files-change = { $files ->
   *[other] { $files }個のファイルが変わります
    }
# The dialog's promise.
agent-files-backup-note = 現在のファイルを先にチェックポイントとして保存するので、元に戻せます。
# The commits since the checkpoint, which stay.
agent-files-commits-since = { $commits ->
   *[other] それ以降の { $commits }件のコミットは残ります。その変更は未ステージとして表示されます。
    }
# What a restore does to one file. Case: remove.
agent-files-undo-remove = 削除
# What a restore does to one file. Case: revert.
agent-files-undo-revert = 元に戻る
# What a restore does to one file. Case: bring-back.
agent-files-undo-bring-back = 復活
# The checkbox under the files.
agent-files-branch = 会話もここから分岐する
# Asks the daemon again after a load failed.
agent-files-retry = 再試行
# The dialog's Cancel.
agent-files-cancel = キャンセル
# The dialog's confirm.
agent-files-restore = ファイルを復元
# The confirm while the restore runs.
agent-files-restoring = 復元中…
# The toast once it's done.
agent-files-restored = { $files ->
   *[other] { $files }個のファイルを復元しました。元のファイルはチェックポイントにあります。
    }
