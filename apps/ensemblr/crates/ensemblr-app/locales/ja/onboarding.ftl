## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Ensemblr へようこそ
onboarding-title-harness = エージェントを選択
onboarding-title-linear = Linear を接続
onboarding-title-ready = 準備完了

# The sentence under a step's title.
onboarding-line-welcome = 各エージェントは専用のワークスペースで作業します。どのように始めますか？
onboarding-line-harness = Ensemblr は、すでにお使いのエージェントプログラムを動かします。インストールとサインインが済んだものが 1 つあれば十分です。
onboarding-line-linear = 任意です。エージェントは担当する課題を読み、進行を更新できます。
onboarding-line-ready = 設定状況は次のとおりです。あとから設定でいつでも変更できます。

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = ステップ { $number } / { $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $of }件中 { $resolved }件が完了

onboarding-start-folder = プロジェクトを開く
onboarding-start-new = クイックスタート

# The line under a start card's title.
onboarding-start-line-github = 自分のリポジトリ、または URL を指定した任意のリポジトリをクローンします。
onboarding-start-line-folder = このコンピューターにあるチェックアウトを、そのまま使います。
onboarding-start-line-new = 新しいプライベートリポジトリを作成します。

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
onboarding-summary-linear = Linear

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
# $forge is the forge picked on the forge step: github, gitlab, or other when both.
onboarding-consequence-pull-requests = { $forge ->
    [github] GitHub にサインインするまで、プルリクエストは使えません。
    [gitlab] GitLab にサインインするまで、マージリクエストは使えません。
   *[other] GitHub と GitLab にサインインするまで、プルリクエストとマージリクエストは使えません。
}
onboarding-consequence-issues = ワークスペースは Linear の課題にリンクされません。

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = 開く

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Linear を接続する前に、設定でシークレットの保管先を選んでください。

onboarding-title-forge = { $forge ->
    [github] GitHub を設定
    [gitlab] GitLab を設定
   *[other] GitHub と GitLab を設定
}

onboarding-line-forge = { $forge ->
    [github] Ensemblr は git と gh を使って、リポジトリのクローンやワークスペースからのプルリクエスト作成を行います。どちらもインストールし、gh にはサインインしておく必要があります。
    [gitlab] Ensemblr は git と glab を使って、リポジトリのクローンやワークスペースからのマージリクエスト作成を行います。どちらもインストールし、glab にはサインインしておく必要があります。
   *[other] Ensemblr は git、gh、glab を使って、リポジトリのクローンやワークスペースからのプルリクエスト・マージリクエスト作成を行います。いずれもインストールし、サインインしておく必要があります。
}

# The forge step's question, over its choice.
onboarding-forge-label = リポジトリはどこにありますか？

# The forge step's choices: the forge to set up. "Both" sets up GitHub and GitLab.
# Same as English.
onboarding-forge-github = GitHub

# Same as English.
onboarding-forge-gitlab = GitLab

onboarding-forge-both = 両方

# A start card's title. $forge is the forge picked on the forge step: github, gitlab, or other when none or both.
onboarding-start-forge = { $forge ->
    [github] GitHub プロジェクトを開く
    [gitlab] GitLab プロジェクトを開く
   *[other] ホスティング上のプロジェクトを開く
}

# Ready's primary button for the start picked. $forge is the forge picked on the forge step: github, gitlab, or other when both.
onboarding-perform-forge = { $forge ->
    [github] GitHub プロジェクトを開く
    [gitlab] GitLab プロジェクトを開く
   *[other] プロジェクトをクローン
}

# Why Continue is off on the forge step. $forge is the forge picked: github, gitlab, or other when both.
onboarding-blocked-forge = { $forge ->
    [github] 先に git と gh をインストールし、GitHub にサインインしてください。
    [gitlab] 先に git と glab をインストールし、GitLab にサインインしてください。
   *[other] 先に git、gh、glab をインストールし、GitHub と GitLab にサインインしてください。
}

onboarding-summary-forge = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] GitHub と GitLab
}

# Forge step resolved, in Ready's summary.
onboarding-done-forge = サインイン済みです。
