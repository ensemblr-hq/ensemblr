## Agent control: failure notices and the confirmation card an agent's request opens.

# What the daemon says when agents can't reach Ensemblr's control layer.
control-failure-unavailable = 現在、エージェントは Ensemblr に接続できません。
# A confirmation answered or withdrawn before the user's answer arrived.
control-failure-unknown-confirmation = そのリクエストはすでに回答済みか、取り下げられています。

# Who asks, as a sentence's subject: an agent whose tab the app doesn't know yet.
control-asker-unknown-tab = エージェント
# Who asks, as a sentence's subject: an agent running in a Workspace terminal.
control-asker-terminal = ターミナル内のエージェント

# The card's title. $who is the asker, $action what it wants to do ("merge the pull request").
control-title-write = { $who }が次の操作の許可を求めています：{ $action }
# The card's title for a peer request. $who is the asker.
control-title-peer = { $who }がピアの会話を開始しようとしています
# The card's title for a frontier model. $who is the asker, $model the model's name.
control-title-frontier = { $who }が { $model } を使おうとしています
# The card's title for a settings change. $who is the asker.
control-title-settings = { $who }が Ensemblr の設定を変更しようとしています

# Why Ensemblr asks, under the title.
control-why-write = このワークスペースでは、エージェントが何かを変更する前に確認します。
# Why Ensemblr asks about a peer, under the title.
control-why-peer = ピアは同じチェックアウトで動くもう 1 つのエージェントなので、Ensemblr は必ず確認します。
# Why Ensemblr asks about a frontier model, under the title.
control-why-frontier =
    これはフロンティアモデルで、コストが高くなります。承認すると、Ensemblr が再起動するまで、このワークスペースのエージェントはこれを使えます。
# Why Ensemblr asks about a settings change, under the title.
control-why-settings = エージェントが設定を変更する前に、Ensemblr は必ず確認します。

# The line that says which tab asked, when it isn't the one in front. $tab is the tab's title.
control-from-tab = タブ「{ $tab }」から

# What a merge reaches when its base isn't known. $branch is the branch's name.
control-target-into-base = { $branch } → ベースブランチ
# What a merge reaches: the branch and the base it merges into.
control-target-merge = { $branch } → { $base }

# The primary answer on a merge's card; keep it short.
control-approve-merge = マージ
# The primary answer when one setting changes; keep it short.
control-approve-change-setting = 設定を変更
# The primary answer when several settings change; keep it short. $count is more than one.
control-approve-change-settings = { $count }件の設定を変更

# The permission card's primary answer; keep it short.
control-allow = 許可
# The permission card's secondary answer; keep it short.
control-deny = 拒否

# The answer didn't reach the daemon.
control-not-sent = 回答を送信できませんでした。もう一度お試しください。

# A setting's new value: its default.
control-value-default = 既定
# A switch's new value.
control-value-on = オン
# A switch's new value.
control-value-off = オフ

# What an op does, as the rest of "wants to …": the op isn't in the table.
control-action-unknown = このワークスペース内の何かを変更する
# What an agent wants to do, as the rest of "wants to …".
control-action-spawn-chat-tab = チャットタブを開く
control-action-start-conversation = 会話を開始する
control-action-send-follow-up = 別のチャットにフォローアップを送る
control-action-message-concierge = Concierge にメッセージを送る
control-action-close-tab = チャットタブを閉じる
control-action-start-terminal = ターミナルを起動する
control-action-stop-terminal = ターミナルを停止する
control-action-write-terminal = ターミナルに入力する
control-action-run-queued = 計算キューでコマンドを実行する
control-action-cancel-job = 計算キューのジョブをキャンセルする
control-action-open-tab = タブを開く
control-action-focus-tab = チャットタブを前面に出す
control-action-focus-dock-tab = ターミナルを前面に出す
control-action-focus-panel = パネルを前面に出す
control-action-focus-workspace = 別のワークスペースに切り替える
control-action-create-workspace = ワークスペースを作成する
control-action-set-workspace-status = このワークスペースをボード上で移動する
control-action-merge-pull-request = プルリクエストまたはマージリクエストをマージする
control-action-set-name = チャット名を変更する
control-action-set-branch-name = ブランチ名を変更する
control-action-set-summary = チャットの要約を設定する
control-action-add-diff-comments = レビューコメントを追加する
control-action-resolve-diff-comments = レビューコメントを解決する
control-action-start-review = レビューを開始する
control-action-linear-create-comment = Linear の課題にコメントする
control-action-linear-create-issue = Linear の課題を作成する
control-action-linear-update-issue = Linear の課題を更新する

# A settings section's name, as Settings names it.
control-section-general = 一般
control-section-models = モデル
control-section-providers = プロバイダー
# Same as English.
control-section-git = Git
control-section-appearance = 外観
# Same as English.
control-section-concierge = Concierge
control-section-experimental = 試験的機能
