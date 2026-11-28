## Environments: Settings' pane, the Add dialog, ssh's questions, the version-mismatch screens and the sidebar's section.

# The line under the pane's title.
environments-pane-line = Ensemblr が作業するコンピューターです。それぞれで Ensemblr が個別に動作します。
# The own Environment, on a Mac.
environments-this-machine-mac = この Mac
# The own Environment, on Linux.
environments-this-machine-other = このコンピューター
# The section holding the list.
environments-list-title = あなたのコンピューター
# The pane's add button.
environments-add = 環境を追加…
# Its tooltip.
environments-add-tip = SSH で別のコンピューターに接続
# What the own Environment's route says.
environments-route-own = このコンピューター上
# A fact value when nothing is known yet.
environments-unknown = まだ不明
# The row's Reconnect button, an icon: its tooltip.
environments-reconnect = 再接続
# The row's ⋯ button: its tooltip.
environments-more = その他の操作
# The ⋯ menu: show the log.
environments-show-log = ログを表示
# Hide it.
environments-hide-log = ログを非表示
# Edit the entry.
environments-edit = 編集…
# Remove the entry.
environments-remove = 削除…
# Nothing in the log yet.
environments-log-empty = 表示するものはありません。向こうの Ensemblr はまだ何も出力していません。
# The empty list, under the own row.
environments-none-added = 他のコンピューターはまだありません。追加すると、そこでエージェントを実行し、ここから操作できます。
# What it explains.
environments-remove-body = Ensemblr はそのコンピューターに接続しなくなります。そのコンピューター上は何も変わらず、ワークスペースとセッションはそのまま残ります。あとで追加し直せます。
# Its button.
environments-remove-ok = 削除
# The Cancel button.
environments-cancel = キャンセル
# How an Environment stands, as the chip says.
environments-state-ready = 接続済み
# Connecting.
environments-state-connecting = 接続中
# Can't be reached.
environments-state-unreachable = 接続できません
# Needs an update.
environments-state-update = 更新が必要
# Its title.
environments-add-title = 環境を追加
# Its title while editing.
environments-edit-title = 環境を編集
# What it is.
environments-add-body = Ensemblr はお使いの SSH 設定でログインするため、~/.ssh/config のホストをそのまま使えます。そのコンピューターに Ensemblr をインストールしておく必要があります。
# Field label.
environments-field-host = ホスト
# Its placeholder.
environments-field-host-placeholder = build-box または build.example.com
# Field label.
environments-field-user = ユーザー
# Field label.
environments-field-port = ポート
# Placeholder.
environments-field-optional = 任意
# Field label.
environments-field-key = 鍵ファイル
# The key file's picker.
environments-key-choose = 選択
# No key file.
environments-key-none = 既定の鍵または SSH エージェントを使う
# The Advanced disclosure.
environments-advanced = 詳細設定
# The remote command.
environments-field-command = リモートコマンド
# Its note.
environments-field-command-note = 空のままにすると、そのコンピューター上の Ensemblr を自動で探します。
# The connect button.
environments-connect = 接続
# While dialing.
environments-connecting = 接続中…
# After a successful connection: the save button.
environments-save = 追加
# Save after editing.
environments-save-edit = 保存
# Try again after a failure.
environments-try-again = 再試行
# The failure's title.
environments-failed = 接続できませんでした
# What a form problem says.
environments-problem-host = ホスト名またはアドレスを入力してください。
# A host that ssh would read as an option.
environments-problem-host-dash = ホストの先頭にハイフンは使えません。
# A bad port.
environments-problem-port = ポートには 1 から 65535 までの数値を指定してください。
# A user that ssh would read as an option.
environments-problem-user = ユーザーの先頭にハイフンは使えません。
# Their note.
environments-secret-note = Ensemblr は ssh に渡すだけで、指定しない限り何も保存しません。Ensemblr が別のコンピューターに送るものはありません。
# The remember switch.
environments-remember = キーチェーンに保存
# The field's placeholder.
environments-secret-placeholder = パスワード
# The passphrase's.
environments-passphrase-placeholder = パスフレーズ
# Submit.
environments-submit = 続行
# A new host's title.
environments-host-key-title = このコンピューターを信頼しますか？
# What it says above ssh's text.
environments-host-key-body = このコンピューターに接続するのは初めてです。フィンガープリントが正しいものか確認してください。
# Its button.
environments-host-key-ok = 接続
# Other questions.
environments-other-title = ssh からの質問
# Their field.
environments-other-placeholder = 回答
# The mismatch screen's title.
environments-mismatch-title = バージョンが一致しません
# Its action.
environments-mismatch-retry = もう一度確認
# The switcher's tooltip; its label is the Environment's name.
environments-switch-tip = 設定を表示するコンピューターを選択
# A greyed switcher entry's tip.
environments-switch-offline = 接続されていません
# The Copy button's tooltip, beside the switcher.
environments-copy-tip = この設定を別のコンピューターにコピー
# The tooltip of a control that picks a file or folder on this computer,
# off while Settings edits another.
environments-pick-elsewhere = そのコンピューター上のパスを入力してください。このダイアログで参照できるのは、このコンピューターだけです。
# The Environments section of the sidebar.
environments-section = 環境
# A greyed row's line.
environments-cant-reach = 接続できません
# Its click.
environments-retry-now = 今すぐ再試行

## Sentences with names and counts.

# The row's Details disclosure, first part: the version, as in "Version 0.3.0 · 4 addresses · What ssh said". `$version` is the Environment's version.
environments-details-version = バージョン { $version }
# The row's Details disclosure, last part: a link to what ssh printed.
environments-details-said = ssh の出力
# How many network addresses a Machine has, as in "1 address", "4 addresses".
environments-addresses = { $count ->
   *[other] アドレス { $count }件
}
# What the Remove dialog asks. `$name` is the Environment's name.
environments-remove-title = { $name } を削除しますか？
# The Duplicate state's chip. `$of` is the name of the Environment it repeats.
environments-state-duplicate = { $of } と同じ環境
# The line after a good connection: what answered. `$machine` is its name, `$version` Ensemblr's version there.
environments-connected-line = { $machine } に接続しました。Ensemblr { $version } が動作しています。
# A password prompt's title. `$host` is the computer asking.
environments-password-title = { $host } のパスワード
# A passphrase prompt's title. `$file` is the key file.
environments-passphrase-title = { $file } のパスフレーズ

## The version-mismatch message, naming the older side.

# The other computer runs the older Ensemblr. `$machine` is its name.
environments-mismatch-environment = { $machine } では古い Ensemblr が動作しています。そちらの Ensemblr を更新してください。
# This app is the older side. `$machine` is the other computer's name.
environments-mismatch-app = このアプリは { $machine } の Ensemblr より古いバージョンです。このアプリを更新してください。
# The other side said nothing about its version. `$machine` is its name.
environments-mismatch-unknown = { $machine } では別のバージョンの Ensemblr が動作しています。古いほうを更新してください。

## What a failed dial says, in words; ssh's own text goes under it verbatim.

# The other computer's Ensemblr is older than this app. `$machine` is its name.
environments-dial-no-pipe = { $machine } の Ensemblr はこのアプリより古いバージョンです。そちらの Ensemblr を更新してください。
# The two sides are on different release channels. `$theirs` and `$ours` are channel names.
environments-dial-channel = { $machine } は Ensemblr の { $theirs } チャンネルで動作していますが、このアプリは { $ours } です。各チャンネルは同じチャンネルにしか接続できません。
# ssh could not reach the computer. `$machine` is its name.
environments-dial-ssh = ssh で { $machine } に接続できませんでした。
# Ensemblr would not start on the computer. `$machine` is its name.
environments-dial-pipe = { $machine } で Ensemblr を起動できませんでした。
# Nothing listens on the computer's socket. `$machine` is its name.
environments-dial-socket = { $machine } から応答がありません。

## Settings' header and panes.

# In place of a pane while another Environment's settings are on their way. `$machine` is its name.
environments-reading = { $machine } の設定を読み込み中…
# In place of a pane while that Environment can't be reached. `$machine` is its name.
environments-unreachable = { $machine } に接続できません。接続されると、その設定がここに表示されます。

## Fallbacks.

# The name of a Machine that has none yet.
environments-another-machine = 別のマシン
# The tooltip of the key file's clear button in the Add dialog.
environments-key-clear-tip = 既定の鍵を使う
