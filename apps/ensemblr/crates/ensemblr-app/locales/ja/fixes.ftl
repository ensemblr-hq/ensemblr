## Install and Sign-in fixes: their buttons, the line under them, what a run in progress says and how a failure reads.
# The main button of an Install. Keep it short.
fixes-install = インストール

# The main button of an install, when the program is there but too old.
fixes-update = 更新
# The main button of a Sign-in. Keep it short.
fixes-sign-in = サインイン
# The main button of a Sign-in the user already has. Keep it short.
fixes-sign-in-again = 再サインイン
# The button of Claude Code's second way to sign in: an Anthropic Console account.
fixes-use-console = Console アカウントを使う
# Ends a run. Keep it short.
fixes-stop = 停止
# Starts a failed run again. Keep it short.
fixes-try-again = 再試行
# Clears a failed run. Keep it short.
fixes-dismiss = 閉じる
# Opens the page the code goes to. Keep it short.
fixes-open-page = ページを開く
# Under a failure's last lines; a command in a terminal follows.
fixes-run-yourself = またはターミナルで実行してください：
# Over a code to type on a page; the code follows.
fixes-code-head = ページでこのコードを入力してください：
# The empty output of a run that printed nothing yet.
fixes-no-output = まだ出力はありません。
# The account a Harness is signed in as. $account is its name.
fixes-signed-in-as = { $account } としてサインイン中
# The button of a way that isn't the first. $from names the package manager or the place the daemon uses.
fixes-use-from = { $from } を使う
# What a run says while it goes on: Git's installer is open in a window.
fixes-working-git-installer = macOS のインストーラーを待っています。開いたウィンドウで完了してください。
# What an install run says while it goes on.
fixes-working-installing = インストール中…
# What an update of a program that is too old says while it goes on.
fixes-working-updating = 更新中…
# What a sign-in run says before the browser opens.
fixes-working-starting-sign-in = サインインを開始中…
# What a sign-in run says while it waits for the browser.
fixes-working-finish-signing-in = ブラウザでサインインを完了してください。
# The same, for a named program. $name is the Harness's name or GitHub.
fixes-working-finish-signing-in-to = ブラウザで { $name } へのサインインを完了してください。
# The line under a way's buttons: Git's install opens Apple's installer.
fixes-says-install-git = コマンドラインツール用の Apple のインストーラーを開きます
# The line under a way's buttons: a Harness through Homebrew. $cask is the cask's name.
fixes-says-install-harness-homebrew = Homebrew の { $cask } cask でインストールします
# The line under a way's buttons: Codex's own installer.
fixes-says-install-codex = chatgpt.com から OpenAI のインストーラーを実行します
# What Install does for Muse Code: whose installer it runs, and from where.
fixes-says-install-muse = dev.meta.ai から Meta のインストーラーを実行します
# The line under a way's buttons: Claude Code's own installer.
fixes-says-install-claude-code = claude.ai から Anthropic のインストーラーを実行します
# The line under a way's buttons: another Harness's own installer. $harness is its name.
fixes-says-install-harness = { $harness } のインストーラーを実行します
# The line under a way's buttons: Claude Code's Console sign-in.
fixes-says-sign-in-console = サブスクリプションではなく Anthropic Console アカウントを使います
# The line under a way's buttons: a Harness's sign-in. $harness is its name.
fixes-says-sign-in-harness = ブラウザで { $harness } のサインインを開きます

# What Sign in does for Muse Code: a code shows here, and the user enters it on Meta's page.
fixes-says-sign-in-muse = Meta のページで入力するコードを表示します

# The line under a way's buttons: a forge's CLI through Homebrew. $forge is the forge: github, gitlab or other.
fixes-says-install-forge-homebrew = { $forge ->
    [gitlab] Homebrew の glab フォーミュラでインストールします
   *[other] Homebrew の gh フォーミュラでインストールします
}

# The line under a way's buttons: a forge's CLI from its releases. $forge is the forge: github, gitlab or other.
fixes-says-install-forge = { $forge ->
    [gitlab] GitLab のリリースから glab をダウンロードし、署名を確認します
   *[other] GitHub のリリースから gh をダウンロードし、署名を確認します
}

# The line under a way's buttons: a forge's CLI sign-in. $forge is the forge: github, gitlab or other.
fixes-says-sign-in-forge = { $forge ->
    [gitlab] ブラウザで GitLab CLI のサインインを開きます
   *[other] ブラウザで GitHub CLI のサインインを開きます
}

# The line over one GitLab host's sign-in command in Setup. $host is the host, such as gitlab.com.
fixes-sign-in-host = { $host } にサインイン

# The tooltip of Run in a terminal on a GitLab host's sign-in: glab asks how to sign in there, so Ensemblr never sees the token.
fixes-says-sign-in-terminal = glab のサインインコマンドを入力した状態でターミナルを開きます。ブラウザ、コード、トークンのどれを使うかはそこで選びます。

# Under a GitLab sign-in command while no Workspace is open to run it in.
fixes-terminal-needs-workspace = コマンドをコピーして自分のターミナルで実行するか、このコンピュータのワークスペースを開いてここで実行してください。
