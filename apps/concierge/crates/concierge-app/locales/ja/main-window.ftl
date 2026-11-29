## The main window: its sidebar, title bar, welcome screen, confirmations, notices, and the words the composer's meter and Harness-specific lines use.

# The composer's context meter, to a screen reader and in its tooltip. $percent is a whole number.
main-window-context-window-full = コンテキストウィンドウは{ $percent }%使用済み
# The context panel once the window is mostly full. $harness is the Harness's name.
main-window-context-window-compacts = ウィンドウがいっぱいになると、{ $harness } が会話を圧縮します。

# Above the composer when this Machine lacks the Task's Harness: the history reads, nothing can be sent. $harness is the Harness's name.
main-window-harness-missing = このタスクは { $harness } で実行されますが、このコンピューターにはインストールされていません。ここで続けるには、{ $harness } をインストールしてください。
# Under a Harness in a picker. $program is the command's name.
main-window-harness-pick-detail = このコンピューターで { $program } コマンドを実行します。
# How the history names a Harness's own pick of a model or thinking level. $harness is the Harness's name.
main-window-harness-default = { $harness } のデフォルト
# The composer's placeholder. $agent is the agent's name.
main-window-harness-ask-anything = { $agent } に何でも聞いてください…
# The question card's note field. $agent is the agent's name.
main-window-harness-note-placeholder = { $agent } へのメモを追加
# The welcome line. $agent is the agent's name.
main-window-harness-welcome-question = { $agent } に何を任せますか？
# The Connectors button's tooltip. $count is already worded, such as "2 Connectors"; $agent is the agent's name.
main-window-harness-connectors-tooltip = このタスクの { $agent } が使用可能：{ $count }
# The Outputs panel's Work files heading tooltip. $agent is the agent's name.
main-window-harness-work-files-tooltip = スナップショットやログなど、{ $agent } が自分用に保持しているファイル
# The tooltip of "Send without it" in the composer's strip. $agent is the agent's name.
main-window-harness-wont-reach-folder = { $agent } は、このメッセージのフォルダにアクセスできません
# The tooltip of "Send without it" under a message the daemon refused. $agent is the agent's name.
main-window-harness-wont-reach-unmapped = { $agent } は、このマシンに割り当てられていないフォルダにアクセスできません

## Notices about the daemon, Claude Code, the tray icon and the keyboard shortcut.

# The reason shown when nothing answers on the daemon's socket. $socket is its path.
main-window-status-nothing-answers = { $socket } から応答がありません
# A notice's headline when the Mac has no menu-bar icon.
main-window-status-menu-bar-missing = Concierge はメニューバーのアイコンを追加できませんでした。
# A notice's headline when the desktop has no tray icon.
main-window-status-tray-missing = Concierge はトレイアイコンを追加できませんでした。
# What a missing menu-bar icon means for closing the window, when the Dock icon brings the app back.
main-window-status-tray-mac-returns = このウィンドウを閉じても、Concierge は実行されたままです。Dock のアイコンをクリックするとウィンドウが開き、Dock アイコンのメニューから終了できます。
# What a missing menu-bar icon means for closing the window, when nothing brings the app back.
main-window-status-tray-mac-quits = このウィンドウを閉じると、Concierge が終了します。
# What a missing tray icon means for closing the window on Linux, when the app can be started again.
main-window-status-tray-linux-returns = このウィンドウを閉じても、Concierge は実行されたままです。ウィンドウを開くには Concierge をもう一度起動し、終了は Ctrl+Q で行います。GNOME では、AppIndicator 拡張機能をインストールしてオンにすると、トレイアイコンが表示されます。
# What a missing tray icon means for closing the window on Linux, when nothing brings the app back.
main-window-status-tray-linux-quits = このウィンドウを閉じると、Concierge が終了します。GNOME では、AppIndicator 拡張機能をインストールしてオンにし、Concierge を起動し直してください。
# What to do when the global shortcut couldn't be bound, on the Mac.
main-window-status-hotkey-mac = クイックパネルは、引き続きメニューバーのアイコンから開けます。
# What to do when the global shortcut couldn't be bound, on Linux. Keep the quoted command as it is.
main-window-status-hotkey-linux = デスクトップのキーボード設定で、"concierge-app --quick-panel" をキーに割り当ててください。
# A notice's headline when the global keyboard shortcut couldn't be set up.
main-window-status-hotkey-failed = Concierge はキーボードショートカットを設定できませんでした。
# A notice's headline while the UI reaches the daemon for the first time.
main-window-status-connecting = 接続中…
# A notice's headline while the connection to the daemon is coming back.
main-window-status-reconnecting = 再接続中…
# A notice's headline when the daemon isn't running.
main-window-status-not-running = Concierge がバックグラウンドで実行されていません。
# The notice's detail when the daemon isn't running. $reason says why.
main-window-status-not-running-detail = 「再試行」を選ぶか、そのままお待ちください。Concierge は再試行を続けます。（{ $reason }）
# A notice's headline when the daemon doesn't answer.
main-window-status-not-responding = Concierge が応答していません。
# The notice's detail when the daemon doesn't answer. $reason says why.
main-window-status-not-responding-detail = サービスを再起動すると解消します。作業中のタスクは停止し、次のメッセージで再開します。（{ $reason }）
# A notice's headline when the daemon can't be reached for another reason.
main-window-status-cant-reach = バックグラウンドの Concierge に接続できません。
# A notice's headline when the check couldn't tell whether Claude Code is signed in.
main-window-status-claude-unknown = Concierge は、Claude Code がサインイン済みかどうかを確認できませんでした。
# A notice's headline when the installed Claude Code is too old and its version is unknown. $oldest is a version number.
main-window-status-claude-old = この Claude Code は、Concierge が対応する最も古いバージョン { $oldest } より古いバージョンです。
# A notice's headline when the installed Claude Code is too old. $version and $oldest are version numbers.
main-window-status-claude-old-version = Claude Code { $version } は、Concierge が対応する最も古いバージョン { $oldest } より古いバージョンです。
# The notice's detail for an old Claude Code. Keep the quoted command as it is.
main-window-status-claude-update = "claude update" か、インストールしたときの方法で更新してから、もう一度確認してください。
# A notice's headline when a Harness's check couldn't tell whether it is ready. $harness is its name.
main-window-status-harness-unknown = Concierge は、{ $harness } の準備ができているかどうかを確認できませんでした。
# A notice's headline when the daemon couldn't be asked about Claude Code.
main-window-status-claude-check-failed = Claude Code を確認できませんでした。

## The line under the Task header while changes wait for the turn at work to end.

# A waiting change, the first or a later one of the line below. $first is "yes" for the line's start, which takes a capital in English. $project is the Project's name.
main-window-waiting-moves = { $first ->
        [yes] { $project } へ移動
       *[no] { $project } へ移動
    }
# A waiting change when the Project's name isn't known yet. $first is "yes" for the line's start.
main-window-waiting-moves-unnamed = { $first ->
        [yes] 新しいプロジェクトへ移動
       *[no] 新しいプロジェクトへ移動
    }
# A waiting change. $first is "yes" for the line's start. $level is an Access level's name.
main-window-waiting-access-level = { $first ->
        [yes] { $level } に切り替え
       *[no] { $level } に切り替え
    }
# A waiting change. $first is "yes" for the line's start. $grant is a Grant's name.
main-window-waiting-grant = { $first ->
        [yes] { $grant } をオンに切り替え
       *[no] { $grant } をオンに切り替え
    }
# A waiting change. $first is "yes" for the line's start.
main-window-waiting-connectors = { $first ->
        [yes] 新しいコネクタ設定を適用
       *[no] 新しいコネクタ設定を適用
    }
# A waiting change. $first is "yes" for the line's start.
main-window-waiting-writable = { $first ->
        [yes] フォルダを読み書き可能に変更
       *[no] フォルダを読み書き可能に変更
    }
# Adds one more waiting change to the earlier ones of the line. $rest is what came before, $next the change.
main-window-waiting-comma = { $rest }、{ $next }
# Joins the waiting changes. $rest is the earlier ones, already joined, $last the final one.
main-window-waiting-and = { $rest }、{ $last }
# The line under the Task header. $changes lists what waits, as "Moves into Taxes and switches to Full access".
main-window-waiting-line = このターンの終了後に反映：{ $changes }

# What the sidebar calls a Task that has no title yet.
main-window-untitled-task = 新規タスク

## The Task rows: what a turn did and what the Task is doing now.

# What a turn did to its files, when it only changed some. $count is how many.
main-window-tally-changed = { $count ->
   *[other] ファイル{ $count }件を変更
}
# What a turn did to its files, when it only created some. $count is how many.
main-window-tally-created = { $count ->
   *[other] ファイル{ $count }件を作成
}
# What a turn did to its files, when it created some and changed others.
main-window-tally-created-changed = { $created ->
   *[other] ファイル{ $created }件を作成、{ $changed }件を変更
}
# What the Task is doing, in a word: its message is on its way.
main-window-activity-sending = 送信中
# What the Task is doing, in a phrase: it asked a question.
main-window-activity-waiting = 回答を待っています
# What the Task is doing, in a word: the agent is writing its answer.
main-window-activity-writing = 回答を作成中
# What the Task is doing when several tools run at once. $count is how many.
main-window-activity-running-tools = { $count ->
   *[other] ツール{ $count }個を実行中
}
# What the Task is doing, in a word: the agent is thinking.
main-window-activity-thinking = 考え中
# The name a failure gives a tool call whose tool has no name.
main-window-failed-last-tool = 直前のツール呼び出し
# What a failed turn says. $name is the tool's name.
main-window-tool-failed = { $name } が失敗しました
# What a failed turn says, with the reason. $name is the tool's name, $why the first line of its output.
main-window-tool-failed-why = { $name } が失敗しました：{ $why }

## The settings list's groups and sections.

# A heading over a group of settings sections.
main-window-group-app = アプリ
# A heading over a group of settings sections.
main-window-group-tasks = タスク
# A heading over a group of settings sections.
main-window-group-you = ユーザー
# A heading over a group of settings sections.
main-window-group-help = ヘルプ
# A settings section's name in the list; keep it short.
main-window-section-general = 一般
# A settings section's name in the list; keep it short.
main-window-section-hotkeys = ホットキー
# A settings section's name in the list; keep it short.
main-window-section-defaults = 新規タスクの初期設定
# A settings section's name in the list; keep it short.
main-window-section-account = アカウント
# A settings section's name in the list; keep it short.
main-window-section-connectors = コネクタ
# A settings section's name in the list; keep it short.
main-window-section-ensemblr = Ensemblr ブリッジ
# A settings section's name in the list; keep it short.
main-window-section-skills = スキル
# A settings section's name in the list; keep it short.
main-window-section-network = ネットワーク
# A settings section's name in the list; keep it short.
main-window-section-storage = タスクとストレージ
# A settings section's name in the list; keep it short.
main-window-section-diagnostics = 診断
# A settings section's name in the list; keep it short.
main-window-section-about = このアプリについて

## The sidebar's foot and the notice banner.

# A Task mark's tooltip while it works.
main-window-mark-working = 作業中
# A Task mark's tooltip while it waits for the user.
main-window-mark-needs-you = 要対応
# A Task mark's tooltip when its last turn failed.
main-window-mark-failed = 失敗
# At the foot of the sidebar while the connection to the daemon comes back; keep it short.
main-window-problem-reconnecting = 再接続中…
# At the foot of the sidebar when the daemon isn't running; keep it short.
main-window-problem-not-running = Concierge は停止中
# At the foot of the sidebar when the daemon doesn't answer; keep it short.
main-window-problem-not-responding = Concierge が応答しません
# At the foot of the sidebar when the daemon can't be reached; keep it short.
main-window-problem-cant-reach = Concierge に接続できません
# The Settings button's tooltip. $keys is its keyboard shortcut.
main-window-settings-tip = 設定（{ $keys }）
# The tooltip of a notice's close button.
main-window-dismiss = 閉じる
# A notice's button; keep it short.
main-window-remedy-try-again = 再試行
# A notice's button; keep it short.
main-window-remedy-check-again = 再確認
# A notice's button; keep it short.
main-window-remedy-got-it = 了解
# A notice's button; keep it short.
main-window-remedy-restart-when-idle = 作業終了後に再起動
# A notice's button; keep it short.
main-window-remedy-restart-now = 今すぐ再起動
# A notice's button; keep it short.
main-window-remedy-cancel = キャンセル
# A notice's button; keep it short.
main-window-remedy-restart-service = サービスを再起動

# A Task mark's label while it waits for the user's answer to a question.
main-window-mark-needs-your-answer = 回答が必要
# What a Task says while another Machine is at work on a message from another Account. $by is that Account, $machine the Machine.
main-window-elsewhere-working-on = { $machine } で { $by } のメッセージを処理中
# What a Task says while another Machine is at work on it. $machine is the Machine's name.
main-window-elsewhere-at-work = { $machine } で作業中
# The note under a long tool text that was cut. $count is how many characters are not shown.
main-window-more-characters = { $count ->
   *[other] … 残り{ $count }文字
}

## The sidebar's Automations and the row menus shared by Automations, Projects and Tasks.

# The question when the user leaves the Automation editor with unsaved edits.
main-window-automation-discard-question = このオートメーションの変更を保存しますか？
# A button in that question; keep it short.
main-window-automation-keep-editing = 編集を続ける
# A button in that question; keep it short.
main-window-automation-discard = 破棄
# A button in that question; keep it short.
main-window-automation-save = 保存
# The sidebar's placeholder when there are no Automations.
main-window-automations-none = オートメーションはまだありません
# The sidebar section's heading over the Automations.
main-window-automations-heading = オートメーション
# The sidebar row that starts a new Automation.
main-window-new-automation = 新規オートメーション
# A row menu's item that renames the row.
main-window-rename = 名前を変更
# A row menu's item that turns an Automation's Trigger off.
main-window-automation-disable = 無効にする
# A row menu's item that turns an Automation's Trigger on.
main-window-automation-enable = 有効にする
# A row menu's item that opens the dialog moving a thing to another Account.
main-window-move-to-account = アカウントへ移動…
# A row menu's item that deletes the row; the question follows.
main-window-delete = 削除…
# A row menu's submenu that moves a thing into a Project.
main-window-move-to-project = プロジェクトへ移動
# The submenu's item that takes a thing out of any Project.
main-window-no-project = プロジェクトなし

## The title bar's buttons.

# The tooltip of the title bar's button while the sidebar is shown.
main-window-title-hide-sidebar = サイドバーを隠す
# The tooltip of the title bar's button while the sidebar is hidden.
main-window-title-show-sidebar = サイドバーを表示
# The tooltip of the window's minimize button.
main-window-title-minimize = 最小化
# The tooltip of the window's restore button.
main-window-title-restore = 元に戻す
# The tooltip of the window's maximize button.
main-window-title-maximize = 最大化
# The tooltip of the window's close button.
main-window-title-close = 閉じる

## The sidebar's Projects.

# The label of the dialog button that confirms a deletion; keep it short.
main-window-confirm-delete = 削除
# The placeholder of the box a new Project is named in.
main-window-project-name-placeholder = プロジェクト名を入力
# The sidebar's placeholder when there are no Projects.
main-window-projects-none = プロジェクトはまだありません
# The sidebar section's heading over the Projects.
main-window-projects-heading = プロジェクト
# The tooltip of the button that starts a new Project.
main-window-project-new-tip = 新規プロジェクト
# The tooltip of the line under the naming box, which moves the new Project to the next Account. $account is that Account's name.
main-window-project-account-tip = クリックで { $account } に切り替え
# The tooltip of a Project row's button that starts a Task in it.
main-window-project-new-task-tip = このプロジェクトで新規タスク
# The tooltip of a Project row's menu button.
main-window-project-actions = プロジェクトの操作
# The tooltip of a folded Project's chevron.
main-window-project-show-tasks = タスクを表示
# The tooltip of an open Project's chevron.
main-window-project-fold-tasks = タスクを折りたたむ
# A Project menu's item that opens the Project.
main-window-project-open = プロジェクトを開く
# A Project menu's item that opens the Project's Connectors.
main-window-project-connectors = コネクタ…
# A Project menu's item that opens the Project's Instructions.
main-window-project-instructions = 指示
# A Project menu's item that attaches a Folder.
main-window-project-attach-folder = フォルダを添付
# A Project menu's item that attaches a Folder the agent can only read.
main-window-project-attach-folder-read-only = フォルダを読み取り専用で添付
# A Project menu's item that asks where the Project goes.
main-window-project-move-to = 移動…
# A Project row's tooltip when it has no Folders. $name is the Project's name; the name goes on the first line.
main-window-project-tooltip-no-folders = { $name }
    フォルダはまだありません
# The tooltip of the arrow beside New Chat.
main-window-new-menu-tip = ほかの開始方法
# An item of the menu beside New Chat.
main-window-new-cowork-task = 新規共同作業タスク
# An item of the menu beside New Chat.
main-window-new-project = 新規プロジェクト

## The sidebar's Tasks.

# The sidebar section's heading over the pinned Tasks.
main-window-tasks-pinned = ピン留め
# The sidebar's placeholder when there are no Tasks.
main-window-tasks-none = タスクがここに表示されます
# The sidebar section's heading over the Tasks.
main-window-tasks-heading = タスク
# A Task menu's item that unpins the Task.
main-window-task-unpin = ピン留めを解除
# A Task menu's item that pins the Task.
main-window-task-pin = ピン留め
# A Task menu's item that opens its Project's directory in the file manager.
main-window-task-open-project-directory = プロジェクトのディレクトリを開く
# The Move to Project submenu's disabled item when there are no Projects.
main-window-task-no-projects = プロジェクトはまだありません
# The Move to Project submenu's item that takes the Task out of its Project.
main-window-task-remove-from-project = プロジェクトから外す
# The question before deleting a Task. $title is the Task's title.
main-window-task-delete-question = 「{ $title }」を削除しますか？

## The Setup screen and the welcome screen.

# The Setup screen's title.
main-window-setup-title = Concierge をセットアップ
# The Setup screen's first paragraph.
main-window-setup-intro = Concierge には、このコンピューターにインストールしてサインインした Claude Code、Codex、Pi のいずれかが必要です。下で Claude Code または Codex をセットアップしてください。
# What the Setup screen says while the daemon restarts to use a Harness it found. $harness is the Harness's name.
main-window-setup-restarting = { $harness } が見つかりました。使用するため、Concierge がバックグラウンドサービスを再起動しています…
# The line beside the Pi documentation button.
main-window-setup-pi-works = Pi も使えます。ドキュメントを見てセットアップしてください。
# The button that opens Pi's documentation.
main-window-setup-pi-docs = Pi のドキュメント
# The Setup screen's button that checks the Harnesses again; keep it short.
main-window-setup-check-again = 再確認
# The welcome screen's hint under the question.
main-window-welcome-hint = チャットを始めるか、フォルダで作業するか、サイドバーからタスクを再開してください。
# The welcome screen's button that starts a Chat; keep it short.
main-window-welcome-new-chat = 新規チャット
# The welcome screen's button that starts a Cowork task; keep it short.
main-window-welcome-new-cowork = 新規共同作業タスク
# The title of the pane shown while nothing answers for the daemon.
main-window-offline-title = Concierge がバックグラウンドサービスに接続できません
# The line under that title.
main-window-offline-detail = 応答が戻り次第、チャット、タスク、オートメーションが復帰します。Concierge は再試行を続けます。
# The pane's button that reaches for the daemon again; keep it short.
main-window-offline-try-again = 再試行

## The sidebar's search.

# The placeholder of the sidebar's search box.
main-window-search-placeholder = すべてのタスクを検索
# The sidebar section's heading over the search hits.
main-window-search-results = 検索結果
# The sidebar's placeholder when a search matches nothing.
main-window-search-no-match = 一致するものはありません
# The sidebar's placeholder in an Account group with nothing in it.
main-window-nothing-here = まだ何もありません
# The tooltip over an Account's heading when the Account syncs. $name is the Account's name, $host the server it syncs through.
main-window-account-syncs-through = { $name }
    { $host } 経由で同期

# The line under the new Project's naming box. $account is the Account it will go in.
main-window-project-in-account = { $account } 内


# The notice's title when the background service is newer than the app.
main-window-skew-newer-title = 更新するには、Concierge を終了して開き直してください。

# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-newer-detail = アプリのバージョンは { $app }、バックグラウンドサービスは { $daemon } です。

# The notice's title when the app was updated under a running background service.
main-window-skew-older-title = Concierge を更新しました。バックグラウンドサービスを再起動すると更新が完了します。

# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-older-detail = アプリのバージョンは { $app } ですが、サービスはまだ { $daemon } です。「作業終了後に再起動」は実行中のタスクが終わるまで待ちます。「今すぐ再起動」はタスクを停止し、次のメッセージで再開します。

# The notice's title while the app asks the service to restart.
main-window-skew-asking = バックグラウンドサービスに再起動を要求中…

# Under the waiting title: when the restart happens.
main-window-skew-waiting-detail = タスクがすべて終わると、すぐに再起動します。

# The notice's title while the service restarts.
main-window-skew-restarting = バックグラウンドサービスを再起動中…

# The notice's title when the service couldn't be asked to restart.
main-window-skew-failed = バックグラウンドサービスに再起動を要求できませんでした。

# The notice's title while the restart waits for working Tasks. $busy is how many.
main-window-skew-waiting-title = 実行中のタスク{ $busy }件が終わり次第、再起動します…

# The notice's title when the app is older than a service that speaks another protocol.
main-window-skew-incompatible-newer-title = 作業を続けるには、Concierge を更新してください。

# Under that title. $app and $daemon are the two protocol versions.
main-window-skew-incompatible-newer-detail = 更新後に開き直してください。アプリのプロトコル（{ $app }）はバックグラウンドサービスのプロトコル（{ $daemon }）より古いバージョンです。

# The notice's title when the service speaks an older protocol than the app.
main-window-skew-incompatible-older-title = サービスを再起動して更新を完了してください。

# Under that title.
main-window-skew-incompatible-older-detail = 実行中のタスクは停止し、次のメッセージで再開します。

# The notice's title when the protocol versions are equal but the service refuses.
main-window-skew-incompatible-equal-title = バージョンを揃えるには、Concierge を再起動してください。

# The header's menu entry for the Task's own scratch folder.
main-window-place-scratch = 作業用領域

# The header's menu entry for the Project's own folder.
main-window-place-project-directory = プロジェクトのディレクトリ
