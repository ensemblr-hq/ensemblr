## Copying settings and sign-ins between Environments, and Open in over SSH.

# Title of the "Copy settings to…" dialog.
copy-settings-title = 設定をコピー
# What copying settings does. $from is the computer the settings come from.
copy-settings-body = { $from } の設定を、選んだコンピューターに書き込みます。そのコンピューターにあり、ここで設定していないものは変わりません。
# The destination picker's label.
copy-copy-to = コピー先
# Shown while the plan of what to copy loads.
copy-planning = 設定を集計中…
# What would be written. $count is the number of settings, $to the destination computer.
copy-will-write = { $count ->
    [0] コピーするものはありません。{ $to } に引き継ぐ設定がありません。
   *[other] { $count }件の設定を { $to } に書き込みます。
}
# What stays behind. $shown is a comma-separated list of up to five setting keys, $more how many further keys are not listed.
copy-left-out = コンピューターごとの設定のため除外：{ $shown }{ $more ->
    [0] {""}
   *[other] {" "}ほか { $more }件
}。
# The dialog's confirm button once the count is known.
copy-settings-ok = { $count ->
   *[other] { $count }件の設定をコピー
}
# The dialog's confirm button before the count is known.
copy-settings-ok-plain = 設定をコピー
# The confirm button while the copy runs.
copy-copying = コピー中…
# The toast after settings were copied. $count is the number of settings, $to the destination computer.
copy-settings-copied = { $count ->
   *[other] { $count }件の設定を { $to } にコピーしました。
}
# The cancel button.
copy-cancel = キャンセル
# Shown when the plan of settings to copy couldn't be read.
copy-plan-failed = コピーする設定を読み取れませんでした。

# Title of the "Copy sign-in to…" dialog.
copy-sign-in-title = サインインをコピー
# What copying a sign-in does. $from is the computer the sign-in comes from.
copy-sign-in-body = { $from } のサインインと、渡す先のコンピューターを選んでください。
# The sign-in picker's label.
copy-what = サインイン
# Note under the GitHub row.
copy-github-note = gh が github.com 用に出力するトークンをコピーします。Ensemblr 用に設定した GH_TOKEN の場合もあります。このコンピューターには保存されません。
# Note under the Linear row.
copy-linear-note = Linear では、コンピューターごとに個別にサインインします。ここでブラウザが開き、もう一方のコンピューターには専用のアクセス権が与えられます。トークンはコピーされません。
# An Infisical row. $label names the Infisical sign-in.
copy-infisical = Infisical：{ $label }
# Note under an Infisical row.
copy-infisical-note = マシンアイデンティティのクライアント ID とシークレットをコピーします。シークレットはこのアプリを一度通過するだけで、ここには保存されません。
# Warning shown when the destination keeps secrets in a file. $to is the destination computer.
copy-file-store = { $to } にはキーチェーンがないため、シークレットをファイルに保管します。そのユーザーのファイルを読める人は、このサインインも読めます。
# The sign-in dialog's confirm button.
copy-sign-in-ok = サインインをコピー
# The toast after a sign-in was copied. $what names the sign-in, $to the destination computer.
copy-sign-in-copied = { $what } のサインインを { $to } にコピーしました。
# The toast after Linear's own sign-in finished on the other computer. $to is that computer.
copy-linear-connected = { $to } で Linear に接続しました。
# Shown while the user finishes signing in in their browser.
copy-waiting-browser = ブラウザでの操作が終わるのを待っています…
# Shown when there is no sign-in to copy.
copy-no-sign-ins = コピーするものはありません。

# The Open in menu's note for a Workspace on another computer.
copy-remote-note = お使いの SSH 設定で、SSH 経由で開きます。

# Note under the GitLab row.
copy-gitlab-note = 下のホストに glab が使うトークンをコピーします。そのホスト用に Ensemblr へ設定した GITLAB_TOKEN の場合もあります。このコンピューターには保存されません。

# Second note under the GitLab row: browser sign-ins give the other computer no refresh token.
copy-gitlab-oauth-note = glab がブラウザ経由でサインインしている場合、そのトークンは数時間で期限切れになります。もう一方のコンピューターには更新トークンが渡らないためです。維持するには、そちらで glab auth login を実行してサインインしてください。

# Third note under the GitLab row: a variable on the other computer wins over the copied token.
copy-gitlab-environment-note = もう一方のコンピューターの環境に GITLAB_TOKEN がある場合は、コピーしたトークンより優先されます。

# The GitLab host field's label. The field starts as gitlab.com.
copy-gitlab-host = GitLab ホスト

# Shown under the GitLab host field when it holds no host.
copy-gitlab-host-missing = gitlab.com のような GitLab ホストを入力してください。

# The GitLab sign-in's name in the toast. $host is the host.
copy-gitlab-named = GitLab（{ $host }）
