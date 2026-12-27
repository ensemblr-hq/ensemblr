## What each daemon failure code says to the user, in a toast or beside the
## control that failed. One message per code.

# What a code a group doesn't expect says; it never shows while the codes are sorted right.
failures-any = Ensemblr のデーモンがその操作を拒否しました。

# Toast: the connection to Ensemblr's own daemon dropped.
failures-lost-daemon = Ensemblr がデーモンとの接続を失いました。再接続中です。しばらくしてからもう一度お試しください。
# Toast: a request to another computer could not be routed. "Its entry in the sidebar" is that computer's row.
failures-unroutable = Ensemblr はそのコンピューターに接続できませんでした。理由はサイドバーのその項目に表示されています。
# Toast: the running daemon's version differs from the app's.
failures-incompatible = 実行中のデーモンは別のバージョンです。Ensemblr を終了してデーモンを停止すると、対応するデーモンが起動します。
# Toast: an agent's process started Ensemblr, which turns it away from the daemon's socket.
failures-agent-process = エージェントが Ensemblr を起動しました。エージェントはソケットではなく、制御ツールを通じて Ensemblr を操作します。
# Toast: the daemon could not be started.
failures-daemon-start = Ensemblr はデーモンを起動できませんでした。理由はログに記録されています。

# Toast: the Harness refused a request.
failures-refused = ハーネスがリクエストを拒否しました。
failures-command-unavailable = このセッションではハーネスが Ensemblr の { $command } を読み込まなかったため、メッセージは送信されませんでした。
# Toast: a background run's output was cleaned up.
failures-background-run-gone = この実行の出力は利用できなくなりました。
# Toast: clearing a Goal needs the turn to stop first, and it did not in time.
failures-goal-clear-timed-out = 中断したターンが時間内に終わらなかったため、ゴールをクリアできませんでした。

# Toast: why a read of a file on another computer was refused.
failures-blob-not-found = そのファイルはもうありません。
failures-blob-outside-reach = Ensemblr はそのファイルを開けません。
failures-blob-changed = 読み取り中にそのファイルが変更されました。もう一度お試しください。
failures-blob-too-large = そのファイルは大きすぎて、ここでは開けません。

# Toast: why an upload to another computer was refused. $max is the limit in megabytes.
failures-upload-too-large = そのファイルは、添付できる上限の { $max } MB を超えています。
failures-upload-unknown = そのアップロードはありません。ファイルをもう一度添付してください。
failures-upload-garbled = ファイルが正しく届きませんでした。もう一度添付してください。
failures-upload-disk = 相手のコンピューターがファイルを保存できませんでした。

# Toast: why a folder on another computer couldn't be listed.
failures-folder-not-found = そのフォルダはありません。
failures-folder-not-a-folder = フォルダではありません。
failures-folder-denied = Ensemblr はそのフォルダを読み取れません。

# Why the one-time move from Ensemblr 0.2 was refused.
failures-cutover-wrong-channel = この操作は、インストール済みの Ensemblr でのみ行えます。
failures-cutover-legacy-running = Ensemblr 0.2 を終了してから、もう一度確認してください。
failures-cutover-stale-plan = 確認後に Ensemblr 0.2 のファイルが変更されました。適用する前にもう一度確認してください。
failures-cutover-unsafe-source = Ensemblr 0.2 のフォルダのパスは安全ではありません。別のフォルダを選んでください。
failures-cutover-scan = Ensemblr は 0.2 のインストールを確認できませんでした。理由はデーモンのログに記録されています。
failures-cutover-apply = Ensemblr は追加を完了できませんでした。0.2 のファイルは元の場所にあります。詳しくはデーモンのログを確認してください。

# Toast: a request the daemon couldn't take.
failures-request-invalid = Ensemblr のデーモンがそのリクエストを受け付けませんでした。アプリとデーモンを一緒に更新してください。
failures-internal = デーモンで問題が発生しました。内容はログに記録されています。
failures-unknown-project = そのプロジェクトはもうありません。
failures-unknown-workspace = そのワークスペースはもうありません。
failures-workspace-busy = そのワークスペースは別の処理中です。終わってからもう一度お試しください。
failures-no-live-workspace = そのワークスペースにワークツリーはありません。
failures-already-archived = そのワークスペースはすでにアーカイブされています。
failures-not-archived = そのワークスペースはアーカイブされていません。
failures-not-merged = そのワークスペースのプルリクエストまたはマージリクエストはマージされていないため、続きから作業できません。
# Toast: $files names up to three files, then how many more.
failures-uncommitted-overwrite = 続行すると、{ $files } の未コミットの変更が上書きされます。コミットするか破棄してから、もう一度続行してください。
failures-capture-failed = ワークスペースの作業内容を保持できなかったため、何も削除していません。
failures-project-has-locked-workspaces = プロジェクトにロックされたアーカイブ済みワークスペースが { $count } 件残っています。
failures-workspace-locked = このアーカイブ済みワークスペースはロックされています。
failures-project-has-workspaces = { $count ->
   *[other] このプロジェクトにはまだ { $count }個の有効なワークスペースがあります。
}

# Part of a sentence naming changed files, when none are known.
failures-files-none = いくつかのファイル
# Two or three files: $first is the comma-joined leading files, $last the final one.
failures-files-and = { $first } と { $last }
# More files than are named: $shown is the comma-joined files, $rest how many more.
failures-files-more = { $shown }、ほか { $rest }個

# Toast: a place on disk that doesn't suit. $path is a path.
failures-not-a-repository = { $path } は git リポジトリではありません。
failures-not-repository-root = 代わりにチェックアウトのルートを開いてください：{ $root }。
failures-path-exists = { $path } はすでに存在します。
failures-settings-unparseable = { $path } を解析できません。
failures-forbidden-place = { $path } は Ensemblr 0.2 または Concierge のものです。

failures-git-failed = git が失敗しました。出力はデーモンのログにあります。
failures-branch-not-found = ブランチ { $branch } はありません。
failures-branch-checked-out-workspace = { $branch } は別のワークスペースでチェックアウトされています。
failures-branch-checked-out-root = { $branch } はプロジェクト自身のフォルダでチェックアウトされています。そのフォルダを別のブランチに切り替えるか、そこから新しいブランチを始めてください。
failures-branch-checked-out-elsewhere = { $branch } は { $path } でチェックアウトされています。そのフォルダを別のブランチに切り替えるかワークツリーを削除するか、そこから新しいブランチを始めてください。
failures-branch-exists = ブランチ { $branch } はすでに存在します。
failures-branch-pinned = { $branch } はこのワークスペースが作成したものではないため、名前は変わりません。
failures-invalid-branch-name = { $branch } はブランチ名として無効です。
failures-base-branch-missing = このプロジェクトには、開始元にするベースブランチがありません。
failures-pull-request-not-found = プルリクエストまたはマージリクエスト #{ $number } はありません。
failures-fork-asks = このリクエストは、あなたのものではないリポジトリから来ています。Ensemblr はそのコードを実行する前に確認します。
failures-issue-not-found = 課題 #{ $number } はありません。
failures-issue-not-open = このリポジトリでは、課題 #{ $number } はすでにオープンかつ未割り当てではありません。
failures-not-nameable = そのワークスペースには自分で名前を付けたため、エージェントは名前を変更しません。

# Toast: why a name was refused.
failures-name-empty = 名前を空にはできません。
failures-name-too-long = 名前が長すぎます。最大 64 文字です。
failures-name-leading-dot = 名前の先頭にドットは使えません。
failures-name-disallowed = 名前には、英字、数字、スペース、ドット、ハイフン、アンダースコアを使ってください。

# Toast: agents and their chats.
failures-chat-closed = そのチャットは閉じられています。
# $model is a model name.
failures-unknown-model = モデル { $model } を実行するエージェントはありません。
# $harness is a Harness's name.
failures-harness-unavailable = { $harness } は利用できません。
failures-chat-not-running = そのチャットは実行されていません。
failures-model-on-other-harness = { $model } は { $harness } で動作します。
failures-branch-unsupported = { $harness } ではチャットを分岐できません。
failures-branch-point-missing = 分岐できるプロンプトがそこにありません。
failures-harness-timed-out = { $harness } が時間内に応答しませんでした。もう一度お試しください。
failures-no-reset-waiting = そのレート制限はリセット時刻が不明なため、待機できません。
failures-update-in-progress = Ensemblr はアップデートをインストールしています。少し待ってからもう一度送信してください。
failures-turn-running = エージェントがターンを終えるまでお待ちください。
failures-unknown-prompt = その質問はすでに回答済みです。
failures-invalid-reply = その回答は質問に合っていません。

# The composer's strip when a Harness refused a change to a Session setting, with the value asked for.
failures-change-refused-value = { $harness } は { $setting ->
    [model] モデル
   *[thinking] 思考レベル
}「{ $value }」を受け付けませんでした。
# The same, when the value isn't known.
failures-change-refused = { $harness } は { $setting ->
    [model] モデル
   *[thinking] 思考レベル
}の変更を受け付けませんでした。

# Toast: git, GitHub, branches and names.
# $forge is the forge whose CLI failed: github, gitlab or other.
failures-forge-cli-unavailable = { $forge ->
    [gitlab] GitLab CLI（glab）がインストールされていないか、サインインしていません。
   *[other] GitHub CLI（gh）がインストールされていないか、サインインしていません。
}

# $forge is the forge whose CLI failed: github, gitlab or other.
failures-forge-cli-failed = { $forge ->
    [gitlab] GitLab CLI が失敗しました。理由は glab auth status で確認してください。
   *[other] GitHub CLI が失敗しました。理由は gh auth status で確認してください。
}

failures-move-moving = この Workspace は移動中です。
failures-move-refused = Workspace を移動できませんでした。
failures-fleet-not-joined = このコンピュータは Fleet に参加していません。
failures-fleet-keyring = このコンピュータのキーリングは Fleet 鍵を保存できません。
failures-fleet-unknown-member = Fleet にそのメンバーはいません。
