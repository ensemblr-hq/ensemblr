## The shell's words: the title band, History, the empty and error states (phase 7, Builder A).

# The product's name, beside its mark when nothing else is named.
# Same as English.
shell-product = Ensemblr
# What the breadcrumb calls a view that isn't one Workspace. Case: workspace.
shell-view-workspace = ワークスペース
# What the breadcrumb calls a view that isn't one Workspace. Case: board.
shell-view-board = ボード
# What the breadcrumb calls a view that isn't one Workspace. Case: history.
shell-view-history = 履歴
# What the breadcrumb calls a view that isn't one Workspace. Case: linear.
# Same as English.
shell-view-linear = Linear
# What the breadcrumb calls a view that isn't one Workspace. Case: cutover.
shell-view-cutover = 確認
# What the breadcrumb calls a view that isn't one Workspace. Case: settings.
shell-view-settings = 設定
# What the breadcrumb calls a view that isn't one Workspace. Case: onboarding.
shell-view-onboarding = セットアップ
# A disabled command's tooltip: what it is, and why it can't run now.
shell-disabled = { $label }：{ $reason }
# The Linux title band's menu button.
shell-main-menu = メニュー
# The welcome screen's line under the wordmark, with no Project yet.
shell-welcome-first = コーディングエージェントを、それぞれ専用のワークツリーで並べて実行できます。
# The line with Projects but no Workspace shown.
shell-welcome-again = サイドバーでワークスペースを選ぶか、別のプロジェクトを追加してください。
# The failure's action: connect again now.
shell-retry = 再試行
# The centre when the daemon can't be reached; the app keeps trying.
shell-unreachable = Ensemblr デーモンに接続できません。
# Unreachable next.
shell-unreachable-next = Ensemblr は接続を試み続けます。状況が変わらない間は、試行の間隔を延ばします。
# The button that copies the path a refusal shows, and what it says once it has.
shell-copy-path = パスをコピー
# Path copied.
shell-path-copied = コピーしました。
# Said once a command is copied.
shell-copied = コピーしました
# The local history couldn't be opened: what the screen says.
shell-history-unreadable = Ensemblr はローカルの履歴を開けません。
# History unreadable next.
shell-history-unreadable-next = データベースファイルが壊れているか、読み取れません。「復旧のヘルプ」でファイルを表示します。ファイルを移動してから再試行すると、Ensemblr は新しい空の履歴を作ります。リポジトリとワークツリーはそのままです。
# Shows the database file in the file manager.
shell-recovery-help = 復旧のヘルプ
# The disclosure over the log's last lines.
shell-details = 詳細
# Hide details.
shell-hide-details = 詳細を隠す
# The buttons beside Retry when the daemon left a log: open it, and copy what the screen says with the log's end, to paste in a report.
shell-open-log = ログを開く
# Copy diagnostics.
shell-copy-diagnostics = 診断情報をコピー
# Diagnostics copied.
shell-diagnostics-copied = コピーしました。
# The no-daemon screen as text: what it says, the log's path and end.
shell-diagnostics = ログ：{ $display }
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-reason = デーモンのメッセージ：{ $why }。解決してから再試行してください。
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-forbidden-place-next = Ensemblr を終了し、{ $dirs } を専用のフォルダに設定するか設定を解除してから、もう一度 Ensemblr を開いてください。
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-places-next = HOME が設定されていて、{ $dirs } が絶対パスであることを確認し、Ensemblr を終了してからもう一度開いてください。
# The centre when the daemon speaks another protocol version.
shell-incompatible = 実行中のデーモンは、別のバージョンの Ensemblr のものです。
# Incompatible next.
shell-incompatible-next = ターミナルで次を実行して停止し、再試行してください。Ensemblr が対応するデーモンを起動します。
# The command that stops it. The app can't ask it to stop: it refuses this version's handshake.
# Same as English.
shell-stop-old-daemon = pkill -x ensemblr-daemon
# An archived Workspace's changes when it changed nothing.
shell-no-changes = 変更なし
# The button that widens History back to every Project.
shell-every-project = すべてのプロジェクトを表示
# History with nothing archived.
shell-nothing-archived = アーカイブはまだありません
# Nothing archived line.
shell-nothing-archived-line = アーカイブしたワークスペースはブランチと作業を保持し、ここから元に戻せます。
shell-lock = 一括削除を防ぐロック
shell-unlock = ロックを解除
shell-locked-no-tick = 一括削除できないようロックされています。選択するにはロックを解除してください。
# The box over History's rows, with none ticked.
shell-select-all = すべて選択
# The same box once some are ticked.
shell-selected = { $count }件を選択中
# The button that deletes the ticked Workspaces, after asking.
shell-delete-selected = { $count }件を削除
# Its dialog's title, for more than one; one alone asks as its row's Delete does.
shell-delete-many-title = { $count }件のワークスペースを削除しますか？
# Its body.
shell-delete-many-body = アーカイブした作業、ワークツリー、作成したブランチは完全に削除されます。

# The right panel's tab for the agents; keep it short.
shell-right-panel-tab-agents = エージェント
# The right panel's tab for every file in the Workspace; keep it short.
shell-right-panel-tab-all-files = すべてのファイル
# The right panel's tab for the changes; keep it short.
shell-right-panel-tab-changes = 変更
# The right panel's tab for the pull request's checks; keep it short.
shell-right-panel-tab-checks = チェック
# The dock's tab that runs the setup script; keep it short.
shell-dock-tab-setup = セットアップ
# The dock's tab that runs the run script; keep it short.
shell-dock-tab-run = 実行
# The dock's tab for a terminal; keep it short.
shell-dock-tab-terminal = ターミナル

# Why the daemon is down, in the no-daemon screen: it is the generic next step.
shell-down-log-says = 理由はログに記録されています。解決してから再試行してください。
# The no-daemon screen's headline when the daemon stopped as it started.
shell-down-stopped = Ensemblr デーモンは起動直後に停止しました。
# What to do when Ensemblr couldn't run the daemon at all.
shell-down-not-run = Ensemblr はデーモンを実行できませんでした。インストールされているか確認してから再試行してください。
# The no-daemon screen's headline when the daemon refused the folder it was given.
shell-down-forbidden-place = デーモンはこのフォルダを使いません。別の Ensemblr チャンネル、Ensemblr 0.2、または Concierge のフォルダです。
# The no-daemon screen's headline when something else sits where the daemon's socket goes.
shell-down-socket-occupied = デーモンのソケットを置く場所に、ソケット以外のものがあります。
# What to do when something else sits where the daemon's socket goes.
shell-down-socket-occupied-next = 移動または削除してから、再試行してください。
# The no-daemon screen's headline when the daemon couldn't listen on its socket.
shell-down-listen = デーモンがソケットで待ち受けできませんでした。
# The no-daemon screen's headline when the daemon couldn't prepare one of its folders.
shell-down-directory = デーモンがフォルダの 1 つを準備できませんでした。
# What to do when the daemon couldn't prepare one of its folders.
shell-down-directory-next = ログにフォルダとエラーが記録されています。解決してから再試行してください。
# The no-daemon screen's headline when the daemon couldn't start watching files.
shell-down-watch = デーモンがファイルの監視を開始できませんでした。
# The no-daemon screen's headline when the daemon couldn't read an environment variable.
shell-down-environment = デーモンが環境変数の 1 つを読み取れませんでした。
# What to do when the daemon couldn't read an environment variable.
shell-down-environment-next = ログに変数名が記録されています。修正または設定を解除し、Ensemblr を終了してからもう一度開いてください。
# The no-daemon screen's headline when the daemon couldn't work out where to keep its files.
shell-down-places = デーモンがファイルの保存場所を決められませんでした。

# A Workspace with no changes against its Base branch, in the title band.
shell-changes-none = まだ変更なし
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-files = { $files ->
       *[other] { $files } ファイル
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added = +{ $added } · { $files ->
       *[other] { $files } ファイル
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-removed = −{ $removed } · { $files ->
       *[other] { $files } ファイル
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added-removed = +{ $added } −{ $removed } · { $files ->
       *[other] { $files } ファイル
    }
# History's title line: how many Workspaces are archived.
shell-archived = { $count ->
       *[other] アーカイブ済みワークスペース { $count }件
    }
# History's title line narrowed to one Project.
shell-archived-in = { $count ->
       *[other] { $project } のアーカイブ済みワークスペース { $count }件
    }
