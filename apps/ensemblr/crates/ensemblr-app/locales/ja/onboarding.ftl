## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Ensemblr へようこそ
onboarding-title-harness = エージェントを選択
onboarding-title-linear = トラッカー
onboarding-title-ready = 準備完了

# The sentence under a step's title.
onboarding-line-welcome = 各エージェントは専用のワークスペースで作業します。どのように始めますか？
onboarding-line-harness = Ensemblr は、すでにお使いのエージェントプログラムを動かします。インストールとサインインが済んだものが 1 つあれば十分です。
onboarding-line-linear = Linear または Kaneo を接続して課題に取り組めます。後で接続することもできます。
onboarding-line-ready = 設定状況は次のとおりです。あとから設定でいつでも変更できます。

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = ステップ { $number } / { $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $of }件中 { $resolved }件が完了
# A start card's title.
onboarding-start-remote = プロジェクトをクローン

onboarding-start-folder = プロジェクトを開く
onboarding-start-new = クイックスタート
# The line under a start card's title.
onboarding-start-line-remote = GitHub、GitLab、または任意の git URL から。

onboarding-start-line-folder = このコンピューターにあるチェックアウトを、そのまま使います。
onboarding-start-line-new = 新しいプライベートリポジトリを作成します。
# Ready's primary button for the start picked.
onboarding-perform-remote = プロジェクトをクローン

onboarding-perform-folder = フォルダを開く
onboarding-perform-new = プロジェクトを作成

# Ready's primary button when no start was picked: finishes the wizard.
onboarding-open-ensemblr = Ensemblr を開く

# Footer button: goes back a step.
onboarding-back = 戻る
# Footer button: defers a step.
onboarding-later = あとで行う
# Footer button: runs the checks again.
onboarding-check-again = 再チェック
# Footer button: goes on.
onboarding-continue = 続ける
# Welcome's one way out: finishes the wizard at once, leaving every step. Settings opens it again.
onboarding-skip = 今はスキップ

# Why Continue is off on the agent step. Sits beside "Do this later".
onboarding-blocked-harness = 先にエージェントを 1 つ準備してください。
# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = 未チェック
onboarding-state-running = チェック中…
onboarding-state-passed = 準備完了

# What an agent card says when its program isn't there.
onboarding-no-program = PATH に見つかりません

# A line on Muse Code's card. Settings and Harnesses are the names of the window and its pane.
onboarding-muse-training = サブスクリプションでは、送信した内容を Meta が学習に使うことがあります。設定の「ハーネス」でオフにできます。

# A fix's button; keep it short. Copy puts a command on the clipboard.
onboarding-fix-copy = コピー
onboarding-fix-open-guide = ガイドを開く
onboarding-fix-open-settings = 設定を開く
onboarding-fix-open-file = ファイルを開く

# Linear's row name on its step.
# Same as English.
onboarding-linear = Linear
# What a disconnected Linear row says.
onboarding-linear-later = 今すぐ接続するか、あとで設定から接続してください。
# Linear, connected.
onboarding-connected = 接続済み
# Linear, not connected.
onboarding-not-connected = 未接続

# A gated step's name in Ready's summary.
onboarding-summary-harness = エージェント
# Same as English.
onboarding-summary-linear = トラッカー

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = { $harness } の準備ができました。
# Linear step resolved, in Ready's summary.
onboarding-done-linear = 接続済みです。
# Any other step resolved, in Ready's summary.
onboarding-done-other = 設定済みです。

# Ready's title while no agent can start yet.
onboarding-almost-ready = もうすぐ完了

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = エージェントを 1 つインストールしてサインインするまで、どのエージェントも起動できません。
onboarding-consequence-pull-requests = gh または glab をインストールしてサインインするまで、プルリクエストとマージリクエストは使えません。
onboarding-consequence-issues = ワークスペースは Linear や Kaneo の課題にリンクされません。

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = 開く

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Linear を接続する前に、設定でシークレットの保管先を選んでください。

onboarding-title-forge = Git ホスティングを接続

onboarding-line-forge = Ensemblr は git と、GitHub 用の gh または GitLab 用の glab を使って、リポジトリをクローンし、ワークスペースからプルリクエストやマージリクエストを作成します。インストールしてサインインしたホスティングが 1 つあれば十分です。

# Why Continue is off on the forge step.
onboarding-blocked-forge = 先に git をインストールし、続けて gh または glab をインストールしてサインインしてください。

onboarding-summary-forge = Git ホスティング

# Forge step resolved, in Ready's summary. $forge is the forge that is ready: github, gitlab, or other when both.
onboarding-done-forge = { $forge ->
    [github] GitHub の準備ができました。
    [gitlab] GitLab の準備ができました。
   *[other] GitHub と GitLab の準備ができました。
}

# The forge step's button that opens a forge the user doesn't use, to set it up on purpose. $forge is github, gitlab or other.
onboarding-forge-set-up-too = { $forge ->
    [github] GitHub も設定する
    [gitlab] GitLab も設定する
   *[other] ほかのサービスも設定する
}
