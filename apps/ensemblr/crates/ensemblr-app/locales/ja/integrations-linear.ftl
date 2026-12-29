## Linear's view, account and failure words.

# What `failure` says. Case: linear-client-id-missing.
integrations-linear-failure-linear-client-id-missing = このビルドには Linear アプリが設定されていません。
# What `failure` says. Case: linear-not-connected.
integrations-linear-failure-linear-not-connected = 課題を見るには Linear に接続してください。
# What `failure` says. Case: linear-reconnect-required.
integrations-linear-failure-linear-reconnect-required = この Linear アカウントに再度サインインしてください。
# What `failure` says. Case: linear-ambiguous-account.
integrations-linear-failure-linear-ambiguous-account = 複数の組織にその課題があります。組織を選択してください。
# What `failure` says.
integrations-linear-failure-linear-not-found = Linear に課題 { $issue } はありません。
# What `failure` says. Case: linear-rate-limited.
integrations-linear-failure-linear-rate-limited = Linear がリクエストを制限しています。しばらくしてからもう一度お試しください。
# What `failure` says. Case: linear-permission-denied.
integrations-linear-failure-linear-permission-denied = Linear はその変更を許可しませんでした。
# What `failure` says. Case: linear-unreachable.
integrations-linear-failure-linear-unreachable = Linear に接続できませんでした。
# What `failure` says. Case: linear-sign-in-timed-out.
integrations-linear-failure-linear-sign-in-timed-out = Linear のサインインがタイムアウトしました。
# What `failure` says. Case: linear-sign-in-denied.
integrations-linear-failure-linear-sign-in-denied = Linear のサインインが拒否されました。
# What `failure` says. Case: linear-sign-in-canceled.
integrations-linear-failure-linear-sign-in-canceled = Linear のサインインがキャンセルされました。
# What `failure` says. Case: linear-sign-in-ports-busy.
integrations-linear-failure-linear-sign-in-ports-busy = Linear のサインインに使える、空いているローカルのコールバックポートがありません。
# What `failure` says. Case: linear-asset-host-refused.
integrations-linear-failure-linear-asset-host-refused = その画像は Linear のアップロードホストのものではありません。
# Why an organization's issues didn't load, as the clause after its name. Case: reconnect-required.
integrations-linear-why-reconnect-required = 設定で再サインインしてください
# Why an organization's issues didn't load, as the clause after its name. Case: rate-limited.
integrations-linear-why-rate-limited = Linear がリクエストを制限しています
# Why an organization's issues didn't load, as the clause after its name. Case: permission-denied.
integrations-linear-why-permission-denied = Linear がアクセスを拒否しました
# Why an organization's issues didn't load, as the clause after its name. Case: unreachable.
integrations-linear-why-unreachable = Linear に接続できませんでした
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
integrations-linear-narrowed-account = { $organization }（{ $why }）
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
integrations-linear-narrowed = { $who } から新しい課題を読み込めませんでした。以前に読み込んだ課題を表示しています。
# Loads the list again after some organizations failed.
integrations-linear-retry = 再試行
# What `notice` says. Case: linear-narrowed.
integrations-linear-notice-linear-narrowed = 一部の組織から新しい課題を読み込めませんでした。以前に読み込んだ課題を表示しています。
# What `notice` says. Case: linear-revoke-failed.
integrations-linear-notice-linear-revoke-failed = アカウントはここから削除されましたが、Linear でのアクセス取り消しは確認されていません。
# What `notice` says. Case: linear-close-out-skipped.
integrations-linear-notice-linear-close-out-skipped = リンクした課題の組織がここに接続されていないため、課題は移動しませんでした。
# Issues.
integrations-linear-issues = 課題
# Reset filters.
integrations-linear-reset-filters = フィルターをリセット
# Refresh's tooltip: what it reloads.
integrations-linear-refresh = 課題を再読み込み
# The search box's placeholder: what it searches.
integrations-linear-search = タイトルまたは番号で検索
# While Linear's search answers and the loaded issues hold no match.
integrations-linear-searching = 課題を検索中…
# The empty search's way out.
integrations-linear-clear-search = 検索をクリア
# The list's words when `query` matches no issue.
integrations-linear-no-match = 「{ $query }」に一致する課題はありません。
# Connect.
integrations-linear-connect = Linear に接続
# Disconnect.
integrations-linear-disconnect = 接続を解除
# The question before a Linear organization is disconnected.
integrations-linear-disconnect-title = この Linear 組織との接続を解除しますか？
# What disconnecting removes.
integrations-linear-disconnect-body = そのトークンとキャッシュした課題が、このコンピューターから削除されます。
# Reconnect.
integrations-linear-reconnect = 再接続
# The open issue's Edit, beside its title.
integrations-linear-edit-issue = 課題を編集
# The open issue's way to its page on Linear, beside Edit.
integrations-linear-open-in-linear = Linear で開く
# Loading.
integrations-linear-loading = 課題を読み込み中…
# Empty.
integrations-linear-empty = これらのフィルターに一致する課題はありません。
# Above the open issue when it replaces the list in a narrow window.
integrations-linear-back = 課題一覧に戻る
# Pick.
integrations-linear-pick = 課題を選ぶと詳細が表示されます。
# Comments.
integrations-linear-comments = コメント
# Description.
integrations-linear-description = 説明
# Priority.
integrations-linear-priority = 優先度
# Accounts.
# Same as English.
integrations-linear-accounts = Linear
# Accounts line.
integrations-linear-accounts-line = 接続している組織です。リポジトリに属する課題は、{ settings-rows-repository } › { settings-pane-issues } で選びます。
# The connect row's name while no account is listed.
integrations-linear-not-connected = 接続している Linear アカウントはありません
# All organizations.
integrations-linear-all-organizations = すべての組織
# Organization.
# All teams.
integrations-linear-all-teams = すべてのチーム
# Team.
integrations-linear-team = チーム
# Any assignee.
integrations-linear-any-assignee = すべての担当者
# Assigned to me.
integrations-linear-assigned-to-me = 自分が担当
# Unassigned.
integrations-linear-unassigned = 未割り当て
# State.
integrations-linear-state = 状態
# The state filter with none chosen.
integrations-linear-all-states = すべての状態
# A workflow type's name, where Linear's own state name isn't known. Case: triage.
integrations-linear-state-triage = トリアージ
# A workflow type's name, where Linear's own state name isn't known. Case: backlog.
integrations-linear-state-backlog = バックログ
# A workflow type's name, where Linear's own state name isn't known. Case: unstarted.
integrations-linear-state-unstarted = 未着手
# A workflow type's name, where Linear's own state name isn't known. Case: started.
integrations-linear-state-started = 進行中
# A workflow type's name, where Linear's own state name isn't known. Case: completed.
integrations-linear-state-completed = 完了
# A workflow type's name, where Linear's own state name isn't known. Case: canceled.
integrations-linear-state-canceled = キャンセル済み
# A workflow type's name, where Linear's own state name isn't known. Case: open.
integrations-linear-state-open = オープン
# Assignee.
integrations-linear-assignee = 担当者
# No states.
integrations-linear-no-states = 既知の状態はありません
# Title.
integrations-linear-title = タイトル
# Writes the title and the description, then leaves editing.
integrations-linear-save = 保存
# Leaves editing, dropping what wasn't saved.
integrations-linear-cancel = キャンセル
# The issue window's label. Case: window.
integrations-linear-scope-window = 最近
# The issue window's label. Case: started.
integrations-linear-scope-started = 進行中
# The issue window's label. Case: unstarted.
integrations-linear-scope-unstarted = 未着手
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-urgent = 緊急
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-high = 高
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-medium = 中
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-low = 低
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-no-priority = 優先度なし
# An issue with no description.
integrations-linear-no-description = 説明はありません。
# No comments.
integrations-linear-no-comments = コメントはまだありません。
# An issue in no Linear project.
integrations-linear-no-project = Linear プロジェクトなし
# Why Connect Linear is off with no OAuth app.
integrations-linear-no-client-id = このビルドには、サインインに使う Linear アプリがありません。Linear OAuth アプリのクライアント ID を config.json の app.linear.clientId に追加してください。
# The Connect button while the sign-in starts.
integrations-linear-starting = 開始中…
# Why Connect Linear is off with no secret store.
integrations-linear-store-first = 先に上でシークレットストアを選択してください。
# An organization whose token lapsed.
integrations-linear-reconnect-required = 再接続が必要
# An account that signs in fine.
integrations-linear-connected = 接続済み
# Stops a sign-in under way.
integrations-linear-cancel-sign-in = サインインをキャンセル
# An organization's line: who is signed in, and its state.
integrations-linear-signed-in-as = { $viewer } としてサインイン中 · { $state }
# An account row's line: who signed in, its state, and why Reconnect is off when it is.
integrations-linear-account-line-blocked = { $viewer } としてサインイン中 · { $state }。{ $why }
# The Settings row's title: Linear's Work on issue → Custom script opening an issue here.
integrations-linear-script-title = Linear から課題に取り組む
# The row's words while Linear's coding tools file is read.
integrations-linear-script-checking = Linear のコーディングツールのファイルを読み込み中…
# The row's words when Linear's file has no Work on issue command.
integrations-linear-script-missing = Linear の Work on issue → Custom script を設定すると、課題を新しいワークスペースで開き、課題を下書きに入れます。
# The row's words when Linear's file runs this install.
integrations-linear-script-ensemblr = スクリプトをインストールしました。
# The row's words when Linear's file runs an Ensemblr at another path.
integrations-linear-script-other-ensemblr = Linear の Custom script は、{ $path } にある Ensemblr を実行します。このインストールを実行するよう更新してください。
# The row's words when Linear's file runs another program's command.
integrations-linear-script-other = Linear の Custom script は { $path } を実行します。ここで課題を開くには置き換えてください。
# The row's words when Linear's file can't be read as JSON.
integrations-linear-script-unreadable = { $path } にある Linear のコーディングツールのファイルを JSON として読めないため、Ensemblr はそのままにしています。修正または削除してから、設定をもう一度開いてください。
# The note that Custom script is also a switch in Linear's settings.
integrations-linear-script-turn-on = Linear の設定で Custom script を有効にしてください。
# The link to Linear's coding tools settings.
integrations-linear-script-open-linear = Linear の設定を開く
# The row's button when Linear's file has no entry.
integrations-linear-script-set-up = 設定
# The row's button when the entry runs an Ensemblr at another path.
integrations-linear-script-update = 更新
# The row's button when the entry runs another command, and the confirmation's button.
integrations-linear-script-replace = 置き換え
# The row's button while the file is written.
integrations-linear-script-working = 書き込み中…
# The question before another command is replaced.
integrations-linear-script-replace-title = Linear の Custom script を置き換えますか？
# What replacing copies first and what it keeps.
integrations-linear-script-replace-body = Linear の Custom script は { $path } を実行します。Ensemblr は先に Linear のファイルを coding-tools.json.bak にコピーし、Work on issue のコマンドだけを置き換えます。ファイルのほかの内容はそのままです。
# A toast: no connected organization has the issue Linear passed.
integrations-linear-script-refused-not-found = 接続済みの Linear 組織に { $identifier } はありません。
# A toast: the issue is in more than one connected organization.
integrations-linear-script-refused-ambiguous = 接続済みの複数の Linear 組織に { $identifier } があります。課題ビューで課題の組織を選び、「{ integrations-linear-new-workspace }」を押してください。
# A toast: no Project fits the issue.
integrations-linear-script-refused-no-project = { $identifier } に合うプロジェクトがありません。Linear で課題を受け付けるプロジェクトのフォルダを選ぶか、設定 › { settings-rows-repository } › { settings-pane-issues } で課題のチームかプロジェクトを追加してください。
# A toast: several Projects fit the issue, named.
integrations-linear-script-refused-several-projects = { $identifier } は複数のプロジェクトに当てはまります: { $projects }。Linear でそのうち 1 つのフォルダを選んでください。
# A toast: several Projects fit the issue.
integrations-linear-script-refused-several-projects-unnamed = { $identifier } は複数のプロジェクトに当てはまります。Linear でそのうち 1 つのフォルダを選んでください。
# A toast: Linear's coding tools file can't be read and was left alone.
integrations-linear-script-refused-unreadable = Ensemblr は { $path } にある Linear のコーディングツールのファイルを読めないため、そのままにしました。
# A toast: another program's command is in Linear's file and was left alone.
integrations-linear-script-refused-other-command = Linear の Custom script は { $path } を実行するため、Ensemblr はそのままにしました。設定 › 連携 › Linear から置き換えてください。

integrations-linear-open-integrations = 連携設定を開く
integrations-linear-new-workspace = 新規ワークスペース
# The Issues view's button when a live Workspace already holds the issue.
integrations-linear-open-workspace = ワークスペースを開く
integrations-linear-apply-immediately = 変更はすぐに適用されます
integrations-linear-open-in-view = 課題ビューで開く
integrations-linear-open-in-browser = ブラウザーで開く
integrations-linear-another-organization = 別の組織
integrations-linear-waiting-for-organization = 再接続するには、ブラウザーで { $organization } を選択してください。
integrations-issues-view-refused-project = { $identifier } を受け付けるプロジェクトのワークスペースを選び、ここでもう一度お試しください。プロジェクトが受け付ける課題は、設定 › { settings-rows-repository } › { settings-pane-issues } で選べます。
integrations-issues-view-refused-several-projects = { $identifier } は複数のプロジェクトに当てはまります: { $projects }。そのいずれかのワークスペースを選び、ここでもう一度お試しください。

integrations-linear-waiting = フリートを待っています

integrations-linear-waiting-line = Linear がこのサインインを拒否しました。より新しいサインインを持つ可能性があるフリート内のマシンから、まだ応答がありません。

integrations-linear-connect-again = もう一度接続

integrations-linear-why-waiting = フリートを待っています

integrations-linear-disconnect-body-fleet = そのトークンとキャッシュした課題が、フリート内のすべてのマシンから削除されます。
integrations-linear-state-closed = クローズ
integrations-issues-all-repositories = すべてのリポジトリ
integrations-issues-all-containers = すべてのチームとリポジトリ
integrations-issues-capped-one = { $repository } は、更新が新しいオープンの課題 100 件を表示しています。ほかは検索で見つかります。
integrations-issues-capped-many = { $count ->
   *[other] { $count } 個のリポジトリは、更新が新しいオープンの課題 100 件だけを表示しています。ほかは検索で見つかります。
}
integrations-issues-read-only = この課題は変更できません。
integrations-issues-picture = 画像
integrations-issues-repositories = { $count ->
   *[other] { $count } 個のリポジトリ
}
integrations-issues-saving = 保存中…
integrations-issues-stale = 接続が切れたため、この課題は読み込み直すまで変更できません。入力した内容は残っています。
integrations-issues-replaced = このアドレスには今は別の課題があるため、この課題はここで開くことも変更することもできません。
integrations-issues-switched = この課題を開いたあとで、アカウントが切り替わりました。変更するには元のアカウントに戻すか、課題を開き直してください。
integrations-issues-switched-editing = この課題を開いたあとで、アカウントが切り替わりました。下書きを保存するには元のアカウントに戻してください。最初からやり直すには「キャンセル」を押してください。
integrations-issues-search-capped-one = { $repository } には、表示している以外にも一致する課題があります。語を追加して絞り込んでください。
integrations-issues-search-capped-many = { $count ->
   *[other] { $count } 個のリポジトリには、表示している以外にも一致する課題があります。語を追加して絞り込んでください。
}
integrations-issues-conflict-title = ほかの人がタイトルを変更しました。下書きは残っています。もう一度保存すると相手の変更を置き換えます。
integrations-issues-conflict-description = ほかの人が説明を変更しました。下書きは残っています。もう一度保存すると相手の変更を置き換えます。
integrations-issues-conflict-both = ほかの人がタイトルと説明を変更しました。下書きは残っています。もう一度保存すると相手の変更を置き換えます。
integrations-issues-current-title = { $forge ->
    [gitlab] 現在の GitLab のタイトル
   *[other] 現在の GitHub のタイトル
}
integrations-issues-current-description = { $forge ->
    [gitlab] 現在の GitLab の説明
   *[other] 現在の GitHub の説明
}
integrations-issues-dropped = { $field ->
    [title] 新しいタイトルは受け付けられませんでした。
    [description] 新しい説明は受け付けられませんでした。
    [state] 状態の変更は受け付けられませんでした。
   *[assignee] 担当者の変更は受け付けられませんでした。
}
integrations-issues-failure-unknown-repository = この課題は、ここのどのプロジェクトのリポジトリにもありません。
integrations-issues-failure-not-found = この課題はもうありません。
integrations-issues-failure-not-an-issue = これは課題ではありません。
integrations-issues-failure-denied = この課題を変更する権限がありません。
integrations-issues-failure-sign-in-changed = この課題を開いたあとで、アカウントが切り替わりました。
integrations-issues-failure-unread-missing = { $forge ->
    [gitlab] glab がインストールされていません。
   *[other] gh がインストールされていません。
}
integrations-issues-failure-unread-signed-out = { $forge ->
    [gitlab] glab にサインインしていません。
   *[other] gh にサインインしていません。
}
integrations-issues-failure-unread-limited = { $forge ->
    [gitlab] GitLab がリクエストを制限しています。しばらくしてからもう一度お試しください。
   *[other] GitHub がリクエストを制限しています。しばらくしてからもう一度お試しください。
}
integrations-issues-failure-unread-failed = { $forge ->
    [gitlab] glab が失敗しました。理由はログにあります。
   *[other] gh が失敗しました。理由はログにあります。
}
