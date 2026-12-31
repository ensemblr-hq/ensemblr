## Settings > Diagnostics: the daemon, the agents, this machine, storage and logs.

# Line under the pane's top, beside the Refresh button.
diagnostics-intro = Concierge、ハーネス、このマシンが現在報告している内容です。

# Button that reads the diagnostics again; keep it short.
diagnostics-refresh = 更新

# Alert when the diagnostics couldn't be read. { $reason } is why.
diagnostics-read-failed = 診断情報を読み取れませんでした：{ $reason }

# Row label: the daemon (the background service) and, in Logs, where its log goes.
diagnostics-row-daemon = デーモン

# Row label: a version number.
diagnostics-row-version = バージョン

# Row label: how long the daemon has run.
diagnostics-row-running-for = 稼働時間

# Row label: the daemon's process.
diagnostics-row-process = プロセス

# Row value: the daemon's process id. { $pid } is the number.
# Same as English.
diagnostics-process-pid = pid { $pid }

# Row label: the daemon's socket path.
diagnostics-row-socket = ソケット

# Button that restarts the daemon's service; keep it short.
diagnostics-restart-service = サービスを再起動

# Button that cancels a restart waiting for working Tasks; keep it short.
diagnostics-cancel = キャンセル

# Note above the command that restarts the daemon from a terminal; it ends in a colon because the command follows.
diagnostics-restart-note = 作業中のタスクが終わるまで待ちます。ターミナルでの次のコマンドと同じ動作です：

# Row label: the program a Harness runs.
diagnostics-row-program = プログラム

# Row label: whether a Harness is signed in.
diagnostics-row-signed-in = サインイン済み

# Row label: a sign-in the daemon started.
diagnostics-row-sign-in = サインイン

# Status word when Claude Code isn't found; one or two words.
diagnostics-not-found = 見つかりません

# Reason under "Not found" for Claude Code. "claude" is the program's name.
diagnostics-not-found-reason = Claude Code をインストールするか、claude を PATH に追加してください。

# Row label: the sandbox that confines Tasks.
diagnostics-row-sandbox = サンドボックス

# Row label: the Wayland layer shell (Linux only).
diagnostics-row-layer-shell = レイヤーシェル

# Row label: the display server, Wayland or X11 (Linux only).
diagnostics-row-display-server = ディスプレイサーバー

# Row label for the global hotkey on macOS.
diagnostics-row-hotkey-macos = グローバルホットキー

# Row label for the global hotkey on Linux: the GlobalShortcuts portal.
diagnostics-row-hotkey-linux = GlobalShortcuts ポータル

# Section title: what this computer supports.
diagnostics-section-machine = このマシン

# Section title: the login shell's environment.
diagnostics-section-environment = 環境

# Line under the Environment title.
diagnostics-environment-line = どのエージェントも、ログインシェルの環境で実行されます。診断には PATH だけが表示されます。

# Row value when the daemon found no login shell PATH. PATH is the environment variable's name.
diagnostics-path-none = デーモン自身の PATH です。ログインシェルの PATH は見つかりませんでした。

# Section title: where Concierge keeps its data.
diagnostics-section-storage = ストレージ

# Size line under a storage path when the size couldn't be read.
diagnostics-storage-unmeasured = サイズを測定できませんでした

# Button that opens the folder holding Concierge's data in the file manager.
diagnostics-open-data-folder = データフォルダを開く

# Storage row label: the database.
diagnostics-storage-database = データベース

# Storage row label: the Projects folder.
diagnostics-storage-projects = プロジェクト

# Storage row label: the Scratch folder.
diagnostics-storage-scratch = 作業用領域

# Section title: where the logs go.
diagnostics-section-logs = ログ

# Tooltip on the button that copies the daemon's log path.
diagnostics-copy-path = パスをコピー

# Where the daemon's log goes when it writes to standard error.
diagnostics-log-stderr = 起動したプロセスの標準エラー出力です。

# Where the daemon's log goes before the daemon has answered.
diagnostics-log-pending = デーモンが応答すると表示されます。

# Row label: the app's own log.
diagnostics-row-this-app = このアプリ

# Where the app's log goes on Linux; it ends in a colon because a command follows.
diagnostics-app-log-journal = 標準エラー出力です。デスクトップから起動した場合は、通常セッションのジャーナルに記録されます：

# Where the app's log goes on macOS; it ends in a colon because a command follows.
diagnostics-app-log-macos = 標準エラー出力です。macOS では保存されません。読むには、Concierge を終了し、ターミナルから起動してください：

# Button that copies the whole diagnostics report to the clipboard.
diagnostics-copy-diagnostics = 診断情報をコピー

# Note beside the Copy diagnostics button after a copy.
diagnostics-copied-note = コピーしました。シークレットと、PATH 以外の環境値は含まれません。

# Note beside the Copy diagnostics button before a copy.
diagnostics-copy-note = 不具合の報告用です。シークレットと、PATH 以外の環境値は含まれません。

# Under the Restart button while the service restarts.
diagnostics-restart-asking = サービスを再起動しています…

# Under the Restart button while the daemon waits for working Tasks. { $count } is how many.
diagnostics-restart-waiting = { $count ->
   *[other] タスク{ $count }件の完了後に再起動します…
  }

# Under the Restart button while the daemon restarts.
diagnostics-restart-restarting = 再起動中…

# Under the Restart button when the restart failed. { $message } is why.
diagnostics-restart-failed = サービスを再起動できませんでした。{ $message }

## Status words: one or two words with a coloured dot.

# Status word: the daemon answers.
diagnostics-word-running = 稼働中

# Status word: the app is connecting to the daemon.
diagnostics-word-connecting = 接続中

# Status word: the daemon doesn't answer.
diagnostics-word-not-reachable = 接続できません

# Status word: nothing is known yet or the daemon said nothing.
diagnostics-word-unknown = 不明

# Status word: a Harness isn't installed on this Machine.
diagnostics-word-not-installed = 未インストール

# Status word: yes, signed in.
diagnostics-word-yes = はい

# Status word: no, not signed in.
diagnostics-word-no = いいえ

# Status word: a sign-in is waiting for the user in the browser.
diagnostics-word-waiting = 待機中

# Status word: a sign-in failed.
diagnostics-word-failed = 失敗

# Status word: something works.
diagnostics-word-available = 利用可能

# Status word: something doesn't work here.
diagnostics-word-unavailable = 利用不可

# Status word: still asking.
diagnostics-word-checking = 確認中

# Status word: the global hotkey is turned off.
diagnostics-word-off = オフ

## Status reasons: the sentence under a status word.

# Reason: the version of Claude Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-claude = Concierge が対応する最も古いバージョン { $oldest } より古いバージョンです。「claude update」か、インストールしたときの方法で更新してください

# Reason: the version of Codex, Pi or Muse Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-harness = Concierge が対応する最も古いバージョン { $oldest } より古いバージョンです。インストールしたときの方法で更新してください

# The same, where the update is offered below. $oldest is the oldest version that works.
diagnostics-too-old-updatable = Concierge が対応する最も古いバージョン { $oldest } より古いバージョンです

# Reason under "Not installed". { $program } is the program's name, such as codex.
diagnostics-not-installed-reason = { $program } が PATH に入ると、Concierge が検出します

# Reason under "Yes" for Pi: what signed in means for it.
diagnostics-pi-signed-in = プロバイダのモデルを利用できます

# Reason under "No": the sign-in button is above; the command follows after the colon.
diagnostics-sign-in-or-run = 下でサインインするか、ターミナルで次を実行してください：

# Reason when a Harness's program isn't installed. { $program } is its name.
diagnostics-program-missing = { $program } はインストールされていません

# Reason when Claude Code isn't installed. "claude" is the program's name.
diagnostics-claude-missing = claude はインストールされていません

# Reason under "Yes" for Claude Code. { $how } says how it is signed in.
diagnostics-signed-in-with = { $how } でサインイン中

# Reason while a sign-in waits. { $target } is the service signed in to.
diagnostics-sign-in-waiting = ブラウザで { $target } にサインイン中

# Reason under the portal's status when its keys can't be changed by the app.
diagnostics-portal-keys = キーはデスクトップの設定で変更します

# Reason under "Off". { $switch } is an environment variable's name.
diagnostics-hotkey-off = { $switch } によりオフになっています

# Reason when the compositor has no layer shell.
diagnostics-layer-missing = このコンポジタにはないため、クイックパネルは通常のウィンドウになります

# Reason when the display server is X11, which has no layer shell.
diagnostics-layer-x11 = X11 にはないため、クイックパネルは通常のウィンドウになります
