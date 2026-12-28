## The app shell: the tray icon, and the notices the app raises when a request fails.

# The tray menu's first item: brings the Main window forward.
app-tray-open = Concierge を開く
# The tray menu's item that opens the Quick panel.
app-tray-quick-panel = クイックパネル
# The tray menu's item that starts a new Chat.
app-tray-new-chat = 新規チャット
# The tray menu's item that opens Settings.
app-tray-settings = 設定…
# The tray menu's last item: the only way to end the app (it keeps running with its windows closed).
app-tray-quit = 終了
# The tray icon's tooltip while Tasks wait for the user to allow something or answer.
app-tray-waiting = { $count ->
   *[other] 要対応のタスク：{ $count }件
}

# The error notice or empty-state line when a request has no daemon to go to.
app-cant-reach-concierge-in-the-background = バックグラウンドの Concierge に接続できません。

# The notice when a Task is started while another is still being started.
app-concierge-is-already-starting-a-task = Concierge はすでにタスクを開始しています。

# The start of a failure notice: starting a new Chat failed. A reason follows it.
app-couldnt-start-a-chat = チャットを開始できませんでした

# The start of a failure notice: starting a Cowork task failed. A reason follows it.
app-couldnt-start-a-cowork-task = 共同作業タスクを開始できませんでした

# The start of a failure notice: starting a Task in a Project failed. A reason follows it.
app-couldnt-start-a-task = タスクを開始できませんでした

# A failure notice: what failed (a sentence without its full stop, one of the "Couldn't ..." messages), then the reason from the daemon.
app-failed-try-again = { $failure }。もう一度お試しください。（{ $error }）

# The start of a failure notice: saving an Automation failed. A reason follows it.
app-couldnt-save-the-automation = オートメーションを保存できませんでした

# The start of a failure notice: turning an Automation on failed. A reason follows it.
app-couldnt-enable-the-automation = オートメーションを有効にできませんでした

# The start of a failure notice: turning an Automation off failed. A reason follows it.
app-couldnt-disable-the-automation = オートメーションを無効にできませんでした

# The start of a failure notice: renaming an Automation failed. A reason follows it.
app-couldnt-rename-the-automation = オートメーションの名前を変更できませんでした

# The start of a failure notice: moving an Automation failed. A reason follows it.
app-couldnt-move-the-automation = オートメーションを移動できませんでした

# The start of a failure notice: deleting an Automation failed. A reason follows it.
app-couldnt-delete-the-automation = オートメーションを削除できませんでした

# The start of a failure notice: starting a Run of an Automation failed. A reason follows it.
app-couldnt-start-a-run = 実行を開始できませんでした

# The start of a failure notice: making a new secret for an Automation's trigger failed. A reason follows it.
app-couldnt-make-a-new-secret = 新しいシークレットを作成できませんでした

# The notice when the Task's Project is gone from the daemon, so its folder can't be opened.
app-this-task-isnt-in-a-project-any = このタスクは、もうプロジェクトに属していません。

# The start of a failure notice: opening a folder in the file manager failed. A reason follows it.
app-couldnt-open-the-file-manager = ファイルマネージャーを開けませんでした

# The start of a failure notice: opening a file failed. A reason follows it.
app-couldnt-open-the-file = ファイルを開けませんでした

# The start of a failure notice: showing a file in its folder failed. A reason follows it.
app-couldnt-show-the-file-in-its-folder = ファイルをフォルダ内で表示できませんでした

# The notice when a file the user asked to open is gone. `name` is its file name.
app-file-gone = { $name } はディスク上にありません。移動または削除された可能性があります。

# What the picker says about a Share for a Task the daemon doesn't have. `task` is its id.
app-no-such-task = Concierge にタスク { $task } はありません。別のタスクを選択してください。

# The reason shown when Settings can't open the global shortcuts' settings because the shortcut service isn't running. Lowercase: it follows a lead-in.
app-global-shortcuts-not-running = グローバルショートカットが実行されていません

# The start of a failure notice: restarting the daemon's service failed. A reason follows it.
app-couldnt-restart-the-service = サービスを再起動できませんでした

# The notice when a file chosen as a Skill couldn't be added. `name` is its file name, `reason` why.
app-couldnt-add-skill = { $name } をスキルに追加できませんでした。（{ $reason }）

# Why a chosen file isn't added as a Skill. Lowercase: it follows a lead-in.
app-skill-too-big = スキルにするにはサイズが大きすぎます

# The start of a failure notice: renaming a Task failed. A reason follows it.
app-couldnt-rename-the-task = タスクの名前を変更できませんでした

# The start of a failure notice: pinning a Task failed. A reason follows it.
app-couldnt-pin-the-task = タスクをピン留めできませんでした

# The start of a failure notice: unpinning a Task failed. A reason follows it.
app-couldnt-unpin-the-task = タスクのピン留めを解除できませんでした

# The start of a failure notice: moving a Task failed. A reason follows it.
app-couldnt-move-the-task = タスクを移動できませんでした

# The start of a failure notice: deleting a Task failed. A reason follows it.
app-couldnt-delete-the-task = タスクを削除できませんでした

# The start of a failure notice: creating a Project failed. A reason follows it.
app-couldnt-create-the-project = プロジェクトを作成できませんでした

# The start of a failure notice: renaming a Project failed. A reason follows it.
app-couldnt-rename-the-project = プロジェクトの名前を変更できませんでした

# The start of a failure notice: deleting a Project failed. A reason follows it.
app-couldnt-delete-the-project = プロジェクトを削除できませんでした

# The start of a failure notice: moving a Project failed. A reason follows it.
app-couldnt-move-the-project = プロジェクトを移動できませんでした

# The start of a failure notice: attaching a Folder to a Project failed. A reason follows it.
app-couldnt-attach-the-folder = フォルダを添付できませんでした

# The start of a failure notice: detaching a Folder from a Project failed. A reason follows it.
app-couldnt-detach-the-folder = フォルダを外せませんでした

# The start of a failure notice: mapping a Folder to a place on this computer failed. A reason follows it.
app-couldnt-map-the-folder = フォルダを割り当てられませんでした

# The start of a failure notice: forgetting where a Folder is on this computer failed. A reason follows it.
app-couldnt-forget-where-the-folder-is = フォルダの場所の割り当てを解除できませんでした

# The start of a failure notice: opening a Project's Instructions failed. A reason follows it.
app-couldnt-open-the-instructions = 指示を開けませんでした

# The notice when something is asked of Concierge before its setup is finished.
app-concierge-isnt-set-up-yet-finish-on = Concierge はまだセットアップされていません。先にセットアップ画面で設定を完了してください。

# The start of a failure notice: starting the install of Claude Code failed. A reason follows it.
app-couldnt-start-installing = インストールを開始できませんでした

# The start of a failure notice: stopping the install of Claude Code failed. A reason follows it.
app-couldnt-stop-installing = インストールを停止できませんでした

# The start of a failure notice: starting Claude's sign-in failed. A reason follows it.
app-couldnt-start-signing-in = サインインを開始できませんでした

# The start of a failure notice: cancelling Claude's sign-in failed. A reason follows it.
app-couldnt-cancel-signing-in = サインインをキャンセルできませんでした

# The name of the global shortcut that opens or closes the Quick panel, in the desktop's own shortcut settings.
app-open-or-close-the-concierge-quick-panel = Concierge のクイックパネルを開く/閉じる

# The name of the global shortcut that sends the copied text to Concierge (macOS), in the desktop's shortcut settings.
app-send-copied-text-to-concierge = コピーしたテキストを Concierge に送信

# The name of the global shortcut that sends the selected text to Concierge (Linux), in the desktop's shortcut settings.
app-send-selection-to-concierge = 選択範囲を Concierge に送信

# Why the daemon can't start: the app's code signature was refused. Shown in Settings after a lead-in.
app-bad-signature = macOS がこのコピーの署名を受け付けません。Concierge を再インストールしてください

# A refusal from macOS's background-service manager. `said` is the system's description, `code` its error code to look up.
app-service-error = { $said }（SMAppService エラー { $code }）

# Why the daemon can't start from an app without its launch agent. Shown in Settings after a lead-in.
app-missing-part = この Concierge には必要な部品が欠けています。再インストールしてください

# Why the daemon doesn't start while the user has its launch agent turned off. `where` names the macOS settings page.
app-agent-turned-off = Concierge はバックグラウンドでの実行を許可されていません。{ $where } でオンにしてください

# Shown when a pasted picture can't be kept (Linux). The two names are environment variables and stay as written.
app-nowhere-for-pictures-linux = XDG_CACHE_HOME も HOME も設定されていないため、貼り付けた画像の保存先がありません。

# Shown when a pasted picture can't be kept (macOS). HOME is an environment variable and stays as written.
app-nowhere-for-pictures-macos = HOME が設定されていないため、貼り付けた画像の保存先がありません。

# Shown when a picture can't be copied because the desktop has no clipboard Concierge can reach.
app-no-clipboard = 画像のコピー先となるクリップボードがありません。このデスクトップには、Wayland のデータコントロールも X11 もありません。

# What the Automation form says once a save went through.
app-saved = 保存しました。

# What the Automation form says once Run now started a Run on this computer.
app-started-a-run-it-shows-under-runs = 実行を開始しました。「実行履歴」に表示されます。

# What the Automation form says once its trigger's secret was replaced.
app-made-a-new-secret-the-old-one = 新しいシークレットを作成しました。古いものは使えなくなります。

# What the Automation editor says when there is nowhere to write the prompt file.
app-concierge-cant-find-your-cache-directory-so = Concierge がキャッシュディレクトリを見つけられないため、プロンプトをエディタで開けません。

# The start of a failure notice: opening an Automation's prompt in the user's editor failed. A reason follows it.
app-couldnt-open-the-prompt-in-your-editor = プロンプトをエディタで開けませんでした

# What the Automation editor says once it took in a save from the user's editor.
app-took-in-the-prompt-you-saved-in = エディタで保存したプロンプトを取り込みました。「保存」で確定します。

app-couldnt-read-the-prompt-you-saved = エディタで保存したプロンプトを読み込めませんでした

# The notice when the composer's @ file search failed. `error` says why.
app-couldnt-look-for-files = ファイルを検索できませんでした。（{ $error }）

# The start of a failure notice: sending the user's answer to a Computer use request failed. A reason follows it.
app-couldnt-send-your-answer = 回答を送信できませんでした

# The start of a failure notice: stopping a Computer use session failed. A reason follows it.
app-couldnt-stop-computer-use = コンピューター操作を停止できませんでした

# The start of a failure notice: starting a Computer use session failed. A reason follows it.
app-couldnt-start-computer-use = コンピューター操作を開始できませんでした

# What "Couldn't change ..." names when several Connectors were changed at once. Lowercase: it sits inside a sentence.
app-the-connectors = コネクタ

# The notice when saving a Connector's setting failed. `subject` is the Connector's name, or "the Connectors"; `error` says why.
app-couldnt-change-connectors = { $subject }を変更できませんでした。もう一度お試しください。（{ $error }）

# The notice when reading Ensemblr's Projects failed. `what` is the sentence saying it, `error` why.
app-links-read-failed = { $what }。（{ $error }）

# The folder chooser's confirm button (it attaches the chosen Folder).
app-attach = 添付

# What the UI says when the folder chooser can't open on Linux. The portal package names stay as written.
app-no-file-chooser-linux = Concierge はファイル選択ダイアログを開けませんでした。xdg-desktop-portal-gtk や xdg-desktop-portal-kde など、ファイル選択に対応した XDG デスクトップポータルをインストールしてください。

# What the UI says when the folder chooser can't open on macOS.
app-no-file-chooser-macos = Concierge はファイル選択ダイアログを開けませんでした。

# What a picture's placeholder says when the daemon couldn't be asked about it.
app-couldnt-ask-for-it-it-shows-once = 取得を依頼できませんでした。Concierge が復帰すると表示されます。

# Why a picture isn't shown: it is outside the Task's Folders.
app-picture-its-outside-this-tasks-folders = このタスクのフォルダの外にあります。

# Why a picture isn't shown: loading pictures from the web is off.
app-picture-pictures-from-the-web-are-off-in = 設定で、Web 上の画像の読み込みがオフになっています。

# Why a picture isn't shown: its web address isn't https.
app-picture-its-address-isnt-secure-so-it-wasnt = アドレスが安全ではないため、読み込まれませんでした。

# Why a picture isn't shown: the Task's Access level can't reach the web.
app-picture-this-tasks-access-level-doesnt-reach-the = このタスクのアクセスレベルでは、Web にアクセスできません。

# Why a picture isn't shown: the file doesn't exist.
app-picture-theres-no-such-file = そのようなファイルはありません。

# Why a picture isn't shown: the file is over the size limit.
app-picture-its-larger-than-10-mb = 10 MB を超えています。

# Why a picture isn't shown: the file isn't an image.
app-picture-it-isnt-a-picture = 画像ではありません。

# Why a picture isn't shown: the address didn't answer.
app-picture-couldnt-reach-it = 接続できませんでした。

# Why a picture isn't shown: its address is on the local network, which answers can't reach.
app-picture-local-address = このコンピューターのネットワーク上にあるため、回答からは読み込めません。

# What the dialog says when the Accounts pane was busy at its last step.
app-another-request-about-the-accounts-is-running = アカウントに関する別のリクエストを実行中です。少し待ってからもう一度お試しください。

# The notice when deleting a Memory file failed. `name` is the file's name, `error` why.
app-couldnt-delete-memory-file = { $name } を削除できませんでした。もう一度お試しください。（{ $error }）

# The start of a failure notice: changing the Task's model failed. A reason follows it.
app-couldnt-change-the-model = モデルを変更できませんでした

# The start of a failure notice: changing the Task's thinking level failed. A reason follows it.
app-couldnt-change-the-thinking-level = 思考レベルを変更できませんでした

# The start of a failure notice: changing the Task's agent (Harness) failed. A reason follows it.
app-couldnt-change-the-agent-for-this-task = このタスクのエージェントを変更できませんでした

# The start of a failure notice: changing which Account a Task syncs to failed. A reason follows it.
app-couldnt-change-where-this-task-syncs = このタスクの同期先を変更できませんでした

# The start of a failure notice: changing the Task's Access level; `access` is the level's name failed. A reason follows it.
app-couldnt-change-access = アクセスレベルを { $access } に変更できませんでした

# The start of a failure notice: turning a Grant on for a Task failed. A reason follows it.
app-couldnt-switch-grant-on = { $grant } をオンにできませんでした

# The start of a failure notice: turning a Grant off for a Task failed. A reason follows it.
app-couldnt-switch-grant-off = { $grant } をオフにできませんでした

# The open panel's button when Open with… asks which app to use.
app-open = 開く

# What the Share picker says when there is nothing to send.
app-theres-nothing-to-share = 共有するものがありません。

# What the Share picker says when the shortcut found no selected text and the clipboard is empty.
app-no-text-is-selected-and-the-clipboard = テキストが選択されておらず、クリップボードにもありません。

# Notice when the AppImage couldn't install itself as the app started. { $reason } is the system's own error, in English.
app-couldnt-set-up-start-at-login = Concierge をログイン時に開くように設定できませんでした。もう一度試すには、ターミナルで AppImage を --install 付きで実行してください。（{ $reason }）
