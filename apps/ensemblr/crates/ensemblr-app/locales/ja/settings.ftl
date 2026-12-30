## Phase 15's command labels, Settings pane names, theme names, and what a
## settings refusal or notice says.

# Menu and palette label: opens the Settings window.
settings-command-open-settings = 設定…
# Menu and palette label: closes the Settings window.
settings-command-close-settings = 設定を閉じる
# Menu and palette label: opens Repository Settings.
settings-command-open-repo-settings = リポジトリ設定…
# Menu and palette label: opens the command palette.
settings-command-show-palette = コマンドパレット…
# Menu and palette label: runs the setup wizard.
settings-command-run-setup-wizard = セットアップウィザード…
# Menu and palette label: checks the setup again.
settings-command-recheck-setup = セットアップを再チェック
# Menu and palette label: copies the diagnostics bundle to the clipboard.
settings-command-copy-diagnostics = 診断バンドルをコピー
# Menu and palette label: opens the file config.json; keep config.json as it is.
settings-command-open-config-file = config.json を開く
# Menu and palette label: opens the Workspace in the user's primary editor.
settings-command-open-in-primary = エディタで開く
# Menu and palette label: opens the Open in menu.
settings-command-open-in-menu = 別のアプリで開く…
# Palette label for opening in a specific app.
settings-command-open-in-target = 次で開く
# Menu and palette label: copies the Workspace's path.
settings-command-copy-path = パスをコピー
# Menu and palette label: opens a repository from GitHub, GitLab or any git address as a Project.
settings-command-open-hosted-project = リポジトリを開く…
# Menu and palette label: starts a Quick Start Project.
settings-command-quick-start = クイックスタート…

# View's submenu of Settings panes.
settings-submenu-settings = 設定
# View's submenu of themes.
settings-submenu-appearance = 外観

# A Settings pane's name, in the nav and after "Settings:" in the palette.
settings-pane-about = 情報
settings-pane-general = 一般
settings-pane-models = モデル
settings-pane-harnesses = ハーネス
# The panes of environment variables. Not "Environments", so they don't read as the Environments pane of Machines.
settings-pane-variables = 変数
# Same as English.
settings-pane-git = Git
settings-pane-appearance = 外観
settings-pane-integrations = 連携
# The app menu's item that opens the Integrations pane.
settings-pane-integrations-menu = 連携…
# The pane of Machines (Environments).
settings-pane-environments = 環境
settings-pane-diagnostics = 診断
settings-pane-shortcuts = ショートカット
settings-pane-experimental = 試験的機能
settings-pane-secrets = シークレット

# The Repository pane that says which Linear and Kaneo issues belong to the repository.
settings-pane-issues = 課題
settings-pane-scripts = スクリプト
settings-pane-settings-file = 設定ファイル
settings-pane-actions = アクション
settings-pane-security = セキュリティ

# A theme's name. "Match System" follows the operating system's light or dark setting.
settings-theme-system = システムに合わせる
settings-theme-light = ライト
settings-theme-dark = ダーク

# A refusal, shown in a toast or under the row it is about.
settings-failure-locked = この設定は管理されているため、ここでは変更できません。
settings-failure-invalid = この設定には使えない値のため、以前の値を保持しました。
settings-failure-not-writable = エージェントはこの設定を変更できません。設定画面からご自身で変更できます。
settings-failure-config-changed = Ensemblr の保存中に config.json が変更され続けたため、何も保存されませんでした。もう一度お試しください。
# $variable is the name of an environment variable.
settings-failure-root-from-environment = { $variable } がルートフォルダを指定しているため、ここでは変更できません。
settings-failure-unknown-open-target = そのアプリはもうありません。一覧を更新して、別のアプリを選んでください。
settings-failure-launch-failed = アプリを起動できませんでした。
# $status is the exit status number.
settings-failure-launch-exited = アプリを起動できませんでした。ステータス { $status } で終了しました。
settings-failure-preview-stale = プレビューの後に設定が変わりました。もう一度マージをプレビューしてください。
# $count is the number of conflicts.
settings-failure-merge-conflicted = { $count ->
   *[other] マージに { $count }件の競合があるため、どちらのファイルも変更されませんでした。手動で解消してください。
}
settings-failure-root-settings-staged = プロジェクトの settings.toml にステージ済みまたは競合中の変更があるため、復元しませんでした。
# $forge is github, gitlab or other: the forge of the owner the repository was created under.
settings-failure-publish-failed = { $forge ->
    [github] GitHub がリポジトリを作成しなかったため、何も作成されませんでした。
    [gitlab] GitLab がリポジトリを作成しなかったため、何も作成されませんでした。
   *[other] ホスティングサービスがリポジトリを作成しなかったため、何も作成されませんでした。
}

# Why a file wasn't written. $path is the file's path.
settings-write-permission-denied = Ensemblr には { $path } への書き込み権限がありません。
settings-write-no-space = ディスクがいっぱいのため、{ $path } を書き込めませんでした。
settings-write-read-only = { $path } は読み取り専用のディスク上にあります。
settings-write-other = Ensemblr は { $path } を書き込めませんでした。理由はログに記録されています。

# Why a folder can't be the root.
settings-root-relative = フォルダはフルパスで指定してください。
settings-root-not-a-directory = これはフォルダではなくファイルです。
settings-root-not-writable = Ensemblr はそのフォルダに書き込めません。
# $entries is the number of other items in the folder.
settings-root-unmanaged-content = { $entries ->
   *[other] そのフォルダには、すでに他の項目が { $entries }個あります。空のフォルダか、以前 Ensemblr が使ったフォルダを選んでください。
}
settings-root-forbidden = そのフォルダは Concierge など、別のアプリのものです。別のフォルダを選んでください。

# A notice: why a new Project wasn't published to GitHub.
settings-notice-publish-gh-missing = プロジェクトは今のところこのコンピューターに残ります。gh がインストールされていません。
settings-notice-publish-gh-signed-out = プロジェクトは今のところこのコンピューターに残ります。gh にサインインしていません。
settings-notice-publish-owner-refused = プロジェクトは今のところこのコンピューターに残ります。そのオーナーは新しいリポジトリを受け付けていません。
# $forge is github, gitlab or other: the forge of the owner the repository was created under.
settings-notice-publish-failed = { $forge ->
    [github] プロジェクトは今のところこのコンピューターに残ります。GitHub が作成を拒否しました。
    [gitlab] プロジェクトは今のところこのコンピューターに残ります。GitLab への公開を完了できませんでした。リポジトリがすでに存在する可能性があります。再試行する前に確認してください。
   *[other] プロジェクトは今のところこのコンピューターに残ります。ホスティングサービスが作成を拒否しました。
}
# A notice after the root moved. $count is the number of repositories in the new root's repos folder that aren't Projects yet.
settings-notice-unregistered-clones = { $count ->
   *[other] 新しいルートの repos フォルダにある { $count }個のリポジトリは、まだプロジェクトではありません。「プロジェクトを開く…」で追加してください。
}
# Open repository's title.
settings-open-title = リポジトリを開く
# The label above its address field.
settings-open-address = リポジトリのアドレス
# Its address field's placeholder. Say that owner/name, a group path, a host path or any git URL all work.
settings-open-filter = リポジトリを検索、またはアドレスを貼り付け
# The label above its list, which holds the repositories of every forge the user is signed in to.
settings-open-recent = 自分のリポジトリ
# What the list says while the forges answer.
settings-open-loading = リポジトリを読み込んでいます…
# What the list says when nothing matches the address.
settings-open-no-results = 一致するリポジトリはありません。アドレスを貼り付けるとクローンできます。

# A notice: why a new Project wasn't published to GitLab.
settings-notice-publish-glab-missing = glab がインストールされていないため、プロジェクトは当面このコンピューターに留まります。

settings-notice-publish-glab-signed-out = glab にサインインしていないため、プロジェクトは当面このコンピューターに留まります。

# The pill of a project only the host's signed-in users see. Keep it short.
settings-gitlab-internal = 内部
# What the list says when the user isn't signed in to any forge. Calm, never an error: gh and glab are the tools.
settings-open-signed-out = gh または glab でサインインするとリポジトリを一覧できます。アドレスを貼り付けてクローンすることもできます。
# Quick start: the label above the owner select, which lists the owners of every forge the user is signed in to.
settings-quick-start-owner = オーナー

# Same as English.
settings-forge-mark = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] Git
} · { $host }
# The owner select while a forge is asked for its owners. $forge is `github` or `gitlab`.
settings-quick-start-loading = { $forge ->
    [gitlab] GitLab にグループを問い合わせています…
   *[github] GitHub にアカウントを問い合わせています…
}
# The owner select's only choice when no forge is signed in.
settings-quick-start-this-computer = このコンピューターのみ
# Quick start's note under it. Neither forge is signed in; `gh` and `glab` are the commands.
settings-quick-start-local-only = gh または glab でサインインすると、クイックスタートでプロジェクトを公開することもできます。

# A GitLab namespace the user owns, among the owners. $path is the namespace.
settings-quick-start-gitlab-you = { $path }（自分）
settings-command-open-repo-automations = リポジトリのオートメーション…

# A Settings page: what agents remember.
settings-pane-memory = メモリ
