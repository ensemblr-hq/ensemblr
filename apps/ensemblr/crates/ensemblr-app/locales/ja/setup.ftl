## Setup: each check's name, its pill and problem, its fix buttons, the footer's rollup, and the wizard's two project dialogs (Clone GitHub repo, Create Project).

# A setup check's name, in Setup, Diagnostics and the wizard.
# Same as English.
setup-name-config = config.json
setup-name-store = Ensemblr のストア
setup-name-root = ルートフォルダ
setup-name-shell = ログインシェル
setup-name-keyring = キーリング
# Same as English.
setup-name-git = Git
# Same as English.
setup-name-linear = Linear

# The name of Ensemblr's built-in test agent, shown where a Harness is named.
setup-harness-fake = テストエージェント

# A check's state, as its pill says it. Keep each pill short.
setup-state-pending = 未チェック
setup-state-running = チェック中
setup-state-passed = 準備完了
setup-state-failed = 要修正

# A check's problem in a pill's few words, the same in Setup, Diagnostics and the wizard. Keep each short.
setup-word-config-unparseable = 読み込めません
setup-word-root = 使用不可
setup-word-root-shared = フォルダ使用中
setup-word-shell-fallback = 既定の PATH
setup-word-low-disk = 空き容量が少ない
setup-word-keyring-unavailable = 応答なし
setup-word-keyring-fallback = ファイルに保存
setup-word-not-installed = 未インストール
setup-word-git-old = ワークツリーを使うには古すぎます
setup-word-not-signed-in = 未サインイン
setup-word-not-connected = 未接続
setup-word-linear-reconnect = 再サインインが必要
setup-word-timed-out = 応答なし
setup-word-exited = 失敗

# A Harness check's problem in a pill's few words. Keep each short.
setup-word-harness-not-executable = 実行できません
setup-word-harness-version-unreadable = バージョン不明
setup-word-harness-no-models = モデルなし

# A Harness that runs on a version older than any Ensemblr was tested with: muted, the same words in Setup, Diagnostics and Settings › Harnesses.
setup-untested = 動作します · 未検証のバージョン

# The tooltip of the small mark beside a Harness whose version is newer than any Ensemblr was tested with. Reassuring: the Harness is Ready.
setup-newer = このバージョンは、Ensemblr で検証済みのバージョンより新しいものです。通常どおり動作するはずですが、Ensemblr は一部の新機能に完全には対応していない可能性があります。

# A Harness that answered but whose models couldn't be read, under its name in Setup and on the onboarding card.
setup-models-unreadable = 応答はありましたが、Ensemblr はそのモデルを読み取れませんでした。
# The pill of that Harness: quiet, as the footer says it. Keep it short.
setup-models-unreadable-state = モデルを読み取れません
# What Check again does for it, the line after that sentence.
setup-models-unreadable-next = 「再チェック」を押すと、もう一度モデルを問い合わせます。

# The line over a sign-in command for a Workspace on another Environment, whose daemon this computer's Sign in can't reach. $environment is the Environment's name.
setup-run-on = { $environment } で次を実行してください：

# What a check that passed found, when it says nothing else.
setup-passed-config = 問題なく読み込めました。
setup-passed-store = 開いています。
setup-passed-root = Ensemblr はここにクローンとワークスペースを保存できます。
setup-passed-shell = ログインシェルの PATH がすべてのエージェントに渡されています。
setup-passed-keyring = シークレットはシステムのキーリングに保存されています。
setup-passed-installed = インストール済みです。
setup-passed-harness = インストールとサインインが済んでいます。
setup-passed-linear = 接続済みです。

# What a pending check waits for.
setup-pending-later = 今後のバージョンで対応します。
setup-pending-not-checked = まだチェックしていません。

# What a check that warns or fails found. $line and $column say where config.json stopped reading.
setup-problem-config-unparseable = config.json を { $line }行目 { $column } 列目で読み込めません。修正するまで、Ensemblr は直近の正常なコピーを使います。
# $dirs names the managed folders, such as "repos/ and workspaces/"; $count is how many there are.
setup-problem-root-shared = { $dirs } には{ $count ->
   *[other] すでに
}何かが入っています。別の Ensemblr がこのフォルダを使っている可能性があります。
setup-problem-shell-fallback = ログインシェルの PATH を読み取れなかったため、エージェントには Ensemblr 自身の PATH を渡します。
# $free is a size such as "1.5 GB".
setup-problem-low-disk = Ensemblr がストアを置く場所の空きは { $free } だけです。
setup-problem-keyring-unavailable = システムのキーリングが応答しません。
setup-problem-keyring-fallback = 選択のとおり、シークレットは Ensemblr 独自のファイルに保存されています。
# $version is the installed Git version; $major and $minor the oldest one that works.
setup-problem-git-old = Git { $version } は { $major }.{ $minor } より古いため、子ワークツリーをマージバックできません。
setup-problem-git-missing = Git がインストールされていません。Ensemblr はワークスペースに Git を必要とします。
setup-problem-linear-not-connected = Linear アカウントが接続されていません。
setup-problem-linear-reconnect = { $count ->
   *[other] { $count }件の Linear アカウントを再接続する必要があります。
}
setup-problem-timed-out = 10 秒以内に応答しませんでした。
# $status is the exit status of the check's command.
setup-problem-exited = チェックのコマンドがステータス { $status } で失敗しました。
setup-problem-exited-unknown = チェックを実行できませんでした。

# A Harness check's problem, as a sentence.
setup-harness-problem-not-installed = インストールされていません。
# $path is where Ensemblr looked for the program.
setup-harness-problem-not-executable = { $path } を実行できません。
setup-harness-problem-version-unreadable = 実行はできましたが、バージョンが分かりません。
setup-harness-problem-not-signed-in = サインインしていません。
setup-harness-problem-no-models = Ensemblr が実行できるモデルを提供していません。
setup-harness-problem-probe-timed-out = 時間内に応答しませんでした。
setup-harness-problem-untested = バージョン { $version } は、まだ Ensemblr で検証されていません。

# A Harness older than Ensemblr can run, under its name. version: the oldest that works.
setup-harness-problem-too-old = Ensemblr にはバージョン { $version } 以降が必要です。

# The managed folders, named, when there are none.
setup-managed-none = このフォルダ
# The managed folders, named, when there are two or more. $rest is the earlier names joined by commas, $last the final name.
setup-managed-list = { $rest }と{ $last }

# A fix's button: runs a command the user copies. Keep it short.
setup-fix-run-in-terminal = ターミナルで実行
# Says where a sign-in's terminal opened. $workspace is the Workspace's name.
setup-fix-terminal-started = ログインを完了するには、「{ $workspace }」のドックを開いてください。
# A fix's button: opens a page of instructions. Keep it short.
setup-fix-open-instructions = 手順を開く
# A fix's button; $pane is a Settings pane's name. Keep it short.
setup-fix-open-pane = { $pane } を開く
# A fix's button: opens config.json in the editor. Keep it short.
setup-fix-open-config = config.json を開く
# A fix's button: picks a program from disk. Keep it short.
setup-fix-choose-program = プログラムを選択
# A fix's button: picks another root folder. Keep it short.
setup-fix-choose-root = 別のフォルダを選択

# The toast after a fix's command was copied.
setup-copied = コピーしました。ターミナルで実行してから、もう一度チェックしてください。
# Runs one check again. Keep it short.
setup-retry = 再チェック
# Diagnostics' one button that runs every check again. Keep it short.
setup-check-all = すべて再チェック
# Under a command a fix offers.
setup-run-then-check = ターミナルで次を実行してから、「再チェック」を選んでください：

# A fact under a check: a version. $version is the version number.
setup-fact-version = バージョン { $version }
# A fact under a check: the account a tool is signed in as.
setup-fact-account = { $account } でサインイン中

# A size in bytes; $value is a whole number.
setup-bytes-plain = { $value } バイト
# A size in a larger unit; $value is a number such as 15 or 1.5, $unit is KB, MB, GB or TB.
setup-bytes-unit = { $value } { $unit }

# The footer popover's setup line while checks run.
setup-summary-checking = セットアップをチェックしています…
# The footer popover's setup line when everything is fine.
setup-summary-ready = セットアップ完了
# The footer popover's setup line when something deserves a look.
setup-summary-looking = { $count ->
   *[other] 準備完了、確認が必要な項目が { $count }件あります
}
# The footer popover's setup line when no agent works.
setup-summary-not-ready = 使えるエージェントがまだありません

# The popover's heading over the checks.
setup-heading = セットアップ
# Opens Settings → Diagnostics.
setup-open-diagnostics = 診断を開く
# Opens Settings.
setup-settings = 設定

# The toast after the diagnostics bundle was copied. $path is where it was saved.
setup-bundle-copied = 診断バンドルをコピーしました。保存先：{ $path }。
# Shows the saved bundle in its folder.
setup-show-in-folder = フォルダで表示

## The wizard's project dialogs (phase 15 §1.6).

# Its Location row.
setup-location = 場所
# Where a clone or a new project goes when no folder was chosen and the root isn't known yet.
setup-default-folder = Ensemblr の repos フォルダ
# Picks another folder. Keep it short.
setup-browse = 参照
# The clone dialog's confirm button. Keep it short.
setup-clone = クローン
# Its confirm button while the clone runs. Keep it short.
setup-cloning = クローン中…
# The clone dialog closed while its clone runs.
setup-clone-goes-on = クローンを続けています。完了すると最初のワークスペースが開きます。
# Create project closed while the Project is made.
setup-create-goes-on = まだプロジェクトを作成中です。準備ができると最初のワークスペースが開きます。
# Recent repos while the daemon is away.
setup-recent-offline = Ensemblr が再接続すると、リポジトリがここに表示されます。
# The row that clones what was typed. $repository is the text typed.
setup-clone-typed = { $repository } をクローン
# The pill of a private repository. Keep it short.
setup-private = プライベート

# Quick start's title.
setup-quick-start-title = プロジェクトを作成
# Quick start's one line.
setup-quick-start-note = ローカルのフォルダを作成し、新しい Git リポジトリを初期化します。
# Its name field's label.
setup-name = プロジェクト名
# The name field's placeholder.
# Same as English.
setup-name-placeholder = my-new-project
# Its parent folder row.
setup-parent = 親フォルダ
# The Environment picker's tooltip in the flows that add a Project.
setup-environment-tip = プロジェクトを置くコンピューターを選択
# Quick start's line when asking `gh` for the owners failed. $why is the reason `gh` gave.
setup-kept-local = このコンピューターに残ります：{ $why }
# Its confirm button. Keep it short.
setup-create = 作成
# The Create button while the repository is made. Keep it short.
setup-creating = 作成中…
# Why an organization can't take a new repository: no access. Keep it short.
setup-blocked-no-access = アクセス権なし
# Why an organization can't take a new repository: only owners may. Keep it short.
setup-blocked-owners-only = オーナーのみ

# A GitHub account the user owns, among the owners. $login is the account.
setup-owner-you = { $login }（自分）

# Same as English.
setup-name-forge-installed = { $forge ->
    [gitlab] GitLab CLI
   *[other] GitHub CLI
}

setup-name-forge-signed-in = { $forge ->
    [gitlab] GitLab サインイン
   *[other] GitHub サインイン
}

setup-word-too-old = 古すぎます

# $forge is the forge the CLI is for: github, gitlab or other.
setup-passed-forge-signed-in = { $forge ->
    [gitlab] GitLab にサインイン済みです。
   *[other] github.com にサインイン済みです。
}

# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-missing = { $forge ->
    [gitlab] GitLab CLI（glab）がインストールされていません。これがないとマージリクエストは使えません。
   *[other] GitHub CLI（gh）がインストールされていません。これがないとプルリクエストは使えません。
}

# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-signed-out = { $forge ->
    [gitlab] GitLab CLI にサインインしていません。サインインするまでマージリクエストは使えません。
   *[other] GitHub CLI にサインインしていません。サインインするまでプルリクエストは使えません。
}

# $hosts lists the GitLab hosts a Project needs glab to be signed in to, such as "gitlab.com, git.acme.dev".
setup-problem-glab-signed-out-hosts = GitLab CLI は { $hosts } にサインインしていません。サインインするまで、そこでのマージリクエストは使えません。

# $minimum is the oldest glab version that works, such as 1.122.0.
setup-problem-glab-old = glab が { $minimum } より古くなっています。Ensemblr がサインイン中のアカウントを読み取れる最初のバージョンが { $minimum } です。Homebrew か GitLab のインストールページから更新してください。

# One GitLab account in a signed-in row. $user is the login, $host the host such as gitlab.com.
setup-fact-host-account = { $host } の { $user }

# A GitLab host glab is signed in to when it didn't say the user. $host is the host.
setup-fact-host = { $host }

# A GitLab host whose token comes from the environment. $host is the host, $variable the variable's name, such as GITLAB_TOKEN.
setup-fact-host-environment = { $host }（{ $variable } から）

# The same with the login. $user is the login.
setup-fact-host-account-environment = { $host } の { $user }（{ $variable } から）

# A fact under a forge CLI's check: its git protocol, https or ssh. $protocol is it in capitals.
setup-fact-git-protocol = Git プロトコル { $protocol }

# Same as English.
setup-name-kaneo = Kaneo
setup-passed-kaneo = 接続済み
setup-word-kaneo-reconnect = 再接続が必要
setup-word-kaneo-spec-refused = 仕様が拒否されました
setup-word-kaneo-unreachable = 接続できません
setup-word-kaneo-key-ambiguous = キーが重複
setup-problem-kaneo-not-connected = Kaneo は任意です。設定 › 連携でアカウントを接続してください。
setup-problem-kaneo-reconnect = 設定 › 連携で Kaneo アカウントを再接続してください。
setup-problem-kaneo-spec-refused = この Kaneo インスタンスには必要な API 操作がありません。v2.29.3 以降で対応しています。
setup-problem-kaneo-unreachable = Kaneo に接続できません。アドレスを確認して再試行してください。
setup-problem-kaneo-key-ambiguous = 複数の Kaneo プロジェクトがキー { $key } を使っています。設定 › { settings-rows-repository } › { settings-pane-issues } で目的のプロジェクトを選んでください。
