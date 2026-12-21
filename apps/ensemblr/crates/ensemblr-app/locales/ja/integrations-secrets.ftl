## The keyring's, Machine Identities' and Secret rows' words.

# The Secrets pane's line while the computer that holds its Project isn't connected, so nothing it asks can be read or saved.
integrations-secrets-not-connected = このプロジェクトを保持するコンピューターが接続されていないため、シークレットを読み取れず、保存もできません。
# Why one Machine Identity's projects are missing from a merged picker. Case: auth-failed.
integrations-secrets-narrowed-auth-failed = { $label } の Infisical プロジェクトの一覧を取得できませんでした。クライアント認証情報が拒否されました。
# Why one Machine Identity's projects are missing from a merged picker. Case: unreachable.
integrations-secrets-narrowed-unreachable = { $label } の Infisical プロジェクトの一覧を取得できませんでした。インスタンスに接続できませんでした。
# Why one Machine Identity's projects are missing from a merged picker. Case: keyring-unavailable.
integrations-secrets-narrowed-keyring-unavailable = { $label } の Infisical プロジェクトの一覧を取得できませんでした。キーリングからクライアントシークレットを取得できませんでした。
# Why one Machine Identity's projects are missing from a merged picker. Case: secret-missing.
integrations-secrets-narrowed-secret-missing = { $label } の Infisical プロジェクトの一覧を取得できませんでした。クライアントシークレットがキーリングにありません。
# What `failure` says. Case: keyring-unavailable.
integrations-secrets-failure-keyring-unavailable = 使えるキーリングがありません。シークレットを保存する前に、暗号化ファイルストアを選んでください。
# What `failure` says. Case: infisical-insecure-url.
integrations-secrets-failure-infisical-insecure-url = このコンピューター上のインスタンスを除き、Infisical には HTTPS を使ってください。
# What `failure` says. Case: infisical-auth-failed.
integrations-secrets-failure-infisical-auth-failed = Infisical がそのクライアント ID とクライアントシークレットを拒否しました。
# What `failure` says. Case: infisical-unreachable.
integrations-secrets-failure-infisical-unreachable = Infisical に接続できませんでした。
# What `failure` says. Case: unknown-infisical-account.
integrations-secrets-failure-unknown-infisical-account = そのマシンアイデンティティは、このコンピューターにもうありません。
# What `failure` says. Case: infisical-no-account.
integrations-secrets-failure-infisical-no-account = リンクされた Infisical インスタンスに接続できるマシンアイデンティティがありません。
# What `failure` says. Case: infisical-ambiguous-account.
integrations-secrets-failure-infisical-ambiguous-account = このシークレットのリンクを解決するマシンアイデンティティを選んでください。
# What `failure` says. Case: invalid-env-name.
integrations-secrets-failure-invalid-env-name = API_KEY のような環境変数名を使ってください。ENSEMBLR_ で始まる名前は予約されています。
# What `notice` says. Case: infisical-fallback-used.
integrations-secrets-notice-infisical-fallback-used = Infisical が応答しなかったため、今回の起動では最後に取得した値を使いました。
# What `notice` says. Case: infisical-unavailable.
integrations-secrets-notice-infisical-unavailable = Infisical が応答しませんでした。プロセスは変数なしで起動しました。
# What `notice` says. Case: infisical-no-account-for-link.
integrations-secrets-notice-infisical-no-account-for-link = このシークレットのリンクに合うマシンアイデンティティが、このコンピューターにありません。
# What `notice` says. Case: weak-secret-store-in-use.
integrations-secrets-notice-weak-secret-store-in-use = シークレットは、鍵を隣に置いた暗号化ファイルに保存されています。システムのキーリングより安全性が低くなります。
# A Secrets notice's fix, where a Workspace shows it.
integrations-secrets-open-secrets = シークレット設定を開く
# The tooltip of a Workspace's Secrets notice's ×.
integrations-secrets-hide-notice = Ensemblr を再起動するまで、このワークスペースでは非表示にする
# The Project's link that no Machine Identity here can read.
integrations-secrets-no-identity = このコンピューター上のどのマシンアイデンティティもこのリンクを読めないため、起動時にシークレットは渡されません。
# Keyring.
integrations-secrets-keyring = シークレットの保存先
# Keyring line.
integrations-secrets-keyring-line = このコンピューターが認証情報とシークレットを保管する場所です。
# The same inside a Fleet: it stands above the three account lists.
integrations-secrets-keyring-line-fleet = このコンピューターが認証情報とシークレットを保管する場所です。Linear、Kaneo、Infisical のアカウントは、フリート内のすべてのマシンで共有されます。
# The store's row in its card: where they are kept now.
integrations-secrets-stored-in = 保存先
# System keyring.
integrations-secrets-system-keyring = システムのキーリング
# Weak file.
integrations-secrets-weak-file = 暗号化ファイル（安全性は低め）
# Memory.
integrations-secrets-memory = メモリのみ
# Unavailable.
integrations-secrets-unavailable = 利用不可
# Accept weak.
integrations-secrets-accept-weak = 暗号化ファイルを使用
# Confirm weak.
integrations-secrets-confirm-weak = 暗号化ファイルを使用
# Weak question.
integrations-secrets-weak-question = シークレットを暗号化ファイルに保存しますか？
# Weak warning.
integrations-secrets-weak-warning = ファイルは暗号化されますが、鍵はその隣に保存されます。両方のファイルを読める人なら、シークレットを復元できます。
# Identities.
# Same as English.
integrations-secrets-identities = Infisical
# Identities line.
integrations-secrets-identities-line = 各アイデンティティは、許可された Infisical プロジェクトだけを読めます。
# Add identity.
integrations-secrets-add-identity = マシンアイデンティティを追加
# Recheck.
integrations-secrets-recheck = 再チェック
# Remove.
integrations-secrets-remove = 削除
# Remove line.
integrations-secrets-remove-line = これを経由してリンクしたプロジェクトは、再び追加するまでシークレットを受け取れなくなります。
# The question before removing a Machine Identity.
integrations-secrets-remove-question = { $label } を削除しますか？
# Connected.
integrations-secrets-connected = 接続済み
# Auth failed.
integrations-secrets-auth-failed = クライアント認証情報が拒否されました
# Unreachable.
integrations-secrets-unreachable = インスタンスに接続できません
# Keyring unavailable.
integrations-secrets-keyring-unavailable = キーリングが使えないため、クライアントシークレットを読み取れませんでした
# Secret missing.
integrations-secrets-secret-missing = クライアントシークレットがありません：マシンアイデンティティをもう一度追加してください
# Label.
integrations-secrets-label = 名前
# Site.
integrations-secrets-site = インスタンス
# The hint under the instance field. $us and $eu are the two cloud addresses.
integrations-secrets-site-hint = 米国：{ $us } · EU：{ $eu }

# Client id.
integrations-secrets-client-id = クライアント ID
# Client secret.
integrations-secrets-client-secret = クライアントシークレット
# The fields' placeholders: an example where a label would only repeat.
integrations-secrets-label-placeholder = 例：production
# Client id placeholder.
integrations-secrets-client-id-placeholder = アイデンティティの Universal Auth から取得
# Add.
integrations-secrets-add = 追加
# Cancel.
integrations-secrets-cancel = キャンセル
# Repo link.
integrations-secrets-repo-link = シークレットのリンク
# Repo link line.
integrations-secrets-repo-link-line = リンクは Infisical のプロジェクト、環境、パスを指定します。値は、ターミナルやスクリプトの起動時にだけ解決されます。
# Secret rows.
integrations-secrets-secret-rows = シークレット行
# Secret rows line.
integrations-secrets-secret-rows-line = 値は書き込み専用です。Ensemblr は名前と置き換え用の入力欄だけを表示し、保存済みの値は表示しません。
# Value.
integrations-secrets-value = 新しい値
# Delete.
integrations-secrets-delete = 削除
# Delete line.
integrations-secrets-delete-line = 値はこのコンピューターから消え、元に戻せません。
# The question before deleting a secret.
integrations-secrets-delete-question = { $name } を削除しますか？
# No link.
integrations-secrets-no-link = このリポジトリには Infisical のリンクが設定されていません。
# Loading.
integrations-secrets-loading = シークレットを読み込み中…
# App scope.
integrations-secrets-app-scope = アプリ
# Repository scope.
integrations-secrets-repository-scope = リポジトリ
# Workspace scope.
integrations-secrets-workspace-scope = ワークスペース
# Link project.
integrations-secrets-link-project = プロジェクト
# Link environment.
integrations-secrets-link-environment = 環境
# Link path.
integrations-secrets-link-path = パス
integrations-secrets-link-path-line = / は環境のルートフォルダーを読み取ります。
# Save link.
integrations-secrets-save-link = リンクを保存
# Save detected line.
integrations-secrets-save-detected-line = 保存すると、この選択が .ensemblr/settings.toml に書き込まれます。
# Detected.
integrations-secrets-detected = .infisical.json から検出
# Committed.
integrations-secrets-committed = .ensemblr/settings.toml に保存済み
# Dismiss.
integrations-secrets-dismiss = 閉じる
# Choose identity.
integrations-secrets-choose-identity = アイデンティティを選択
# Workspace.
integrations-secrets-workspace = ワークスペース経由で書き込む
# Site needs https.
integrations-secrets-site-needs-https = アドレスは https:// で始まる必要があります。
# Needs client id.
integrations-secrets-needs-client-id = アイデンティティのクライアント ID を入力してください。
# Needs secret.
integrations-secrets-needs-secret = アイデンティティのクライアントシークレットを入力してください。
# More than one Machine Identity matches the instance.
integrations-secrets-ambiguous-identity = このインスタンスに合うアイデンティティが複数あります。
# The heading over the names a Secret resolves to.
integrations-secrets-resolved-names = 解決された名前
# A stored Secret's line.
integrations-secrets-stored-here = このコンピューターに保存されています。値は非表示です。
# Under the new Secret's name.
integrations-secrets-name-replaces = 既存の名前を使うと、その値が置き換えられます。
# Secrets with no Project chosen.
integrations-secrets-choose-project = シークレットを編集するには、プロジェクトを選んでください。
# A link whose Machine Identity is gone.
integrations-secrets-unknown-identity = 不明なアイデンティティ
# What a computer-wide Secret reaches.
integrations-secrets-scope-everywhere = このコンピューター上のすべてのプロジェクトとワークスペース。
# What a Project's Secret reaches.
integrations-secrets-scope-project = このプロジェクトのすべてのワークスペース。
# What a Workspace's Secret reaches.
integrations-secrets-scope-workspace = 選択したワークスペースのみ。
# The empty list of machine identities.
integrations-secrets-no-identities = マシンアイデンティティはまだありません
# The add row's name once an identity is listed.
integrations-secrets-another-identity = 別のマシンアイデンティティ
# The add dialog's line: what a machine identity is for.
integrations-secrets-add-identity-line = マシンアイデンティティを使うと、ターミナルやスクリプトの起動時に、Ensemblr がこのコンピューター上でプロジェクトのシークレットを Infisical から読み取れます。
# Under the client secret field.
integrations-secrets-secret-once = 一度だけ送信され、再表示されることはありません。

integrations-secrets-remove-line-fleet = フリート内のすべてのマシンから削除されます。これを通じてリンクしたプロジェクトは、もう一度追加するまでシークレットを受け取れません。

integrations-secrets-delete-line-fleet = 値はフリート内のすべてのマシンから消え、元に戻せません。

integrations-secrets-stored-shared = フリートで共有されています。値は非表示です。

integrations-secrets-stored-only-here = このマシンのみ。値は非表示です。

integrations-secrets-only-here = このマシンのみ

integrations-secrets-share-question = { $name } をフリートで共有しますか？

integrations-secrets-share-line = フリートには同じ名前の項目がすでにあります。この値がすべてのマシンでそれを置き換えます。

integrations-secrets-share-ok = 共有
