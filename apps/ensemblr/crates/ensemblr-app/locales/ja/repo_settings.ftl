## The Repository Settings panes: Git, Scripts, Actions, Security and the layers behind each value.

# Shown when no Project is picked in the Repository Settings list.
repo-settings-no-project = 左のリストでプロジェクトを選ぶと、その設定が表示されます。
# Shown while the Project's settings load.
repo-settings-loading = プロジェクトの設定を読み込んでいます…
# Over a pane, when the values come from a Workspace's branch. $branch is the branch name. Keep the `backticks` and the file name.
repo-settings-reading-branch = 値は、`{ $branch }` の `.ensemblr/settings.toml`、このプロジェクトの個人設定、config.json から取得しています。
# Over a pane, when the values come from the Project's checkout. Keep the `backticks` and the file name.
repo-settings-reading-checkout = 値は、プロジェクトのチェックアウトにある `.ensemblr/settings.toml`、このプロジェクトの個人設定、config.json から取得しています。
# Shown when the Project has no committed settings file. Keep the `backticks` and the file name.
repo-settings-no-file = プロジェクトには `.ensemblr/settings.toml` がコミットされていないため、値はこのプロジェクトの個人設定と config.json から取得しています。
# Shown when settings.toml doesn't parse. $line and $column say where. Keep the `backticks` and the file name.
repo-settings-unparseable = `.ensemblr/settings.toml` を解析できません（{ $line }行目、{ $column } 列目）。修正するまで、その値は無視され、書き込みも行われません。

# A layer's name, as a row says where its value comes from. Keep file names as they are.
# Same as English.
repo-settings-source-worktreeinclude = .worktreeinclude
# Same as English.
repo-settings-source-committed = settings.toml
repo-settings-source-personal = 自分の値
repo-settings-source-user-rule = config.json のルール
# Same as English.
repo-settings-source-user-default = config.json
repo-settings-source-built-in = 既定値

# Where a layered row's effective value comes from, in "In effect: value · from".
repo-settings-in-effect-default = 既定
repo-settings-in-effect-override = 自分の上書き
# What a layered row leads with. $value is the value in effect, $from where it comes from.
repo-settings-in-effect = 有効：{ $value } · { $from }

# The small label over the user's own field on a layered row.
repo-settings-your-override = 自分の上書き
# Over a Setup or Archive field: it edits the file the repository shares.
repo-settings-script-shared = settings.toml で共有
# The disclosure that hides the list of layers of a key.
repo-settings-layers-hide = 取得元を隠す
# The disclosure that lists every layer of a key. $count is the number of layers.
repo-settings-layers-show = { $count ->
   *[other] { $count } か所で設定
}
# A layer's own name in the list of layers.
repo-settings-layer-yours = 自分
# One layer in that list. $source is the layer's name, $value its value.
repo-settings-layer-line = { $source }：{ $value }
# The layer whose value is in effect, in that list.
repo-settings-layer-line-winning = { $source }：{ $value }（有効）

# A setting's value shown as a word.
repo-settings-value-on = オン
repo-settings-value-off = オフ
# An empty list of values.
repo-settings-value-nothing = なし
# How many variables a setting holds. $count is the number.
repo-settings-variables = { $count ->
   *[other] 変数 { $count }個
}

# Section titles of the Git pane.
repo-settings-branches = ブランチ
repo-settings-archive-and-merge = アーカイブとマージ
repo-settings-upstream = プッシュと課題
repo-settings-new-workspaces = 新しいワークスペース

# Git pane rows: each setting's label, then the line under it.
repo-settings-git-branch-from = 分岐元ブランチ
repo-settings-git-branch-from-hint = 新しいワークスペースは、このブランチから分岐します。
repo-settings-git-branch-prefix = ブランチのプレフィックス
repo-settings-git-branch-prefix-hint = ワークスペースが作るすべてのブランチ名の先頭に付きます。
repo-settings-git-remote = リモート
repo-settings-git-remote-hint = ワークスペースがフェッチとプッシュを行うリモートです。
repo-settings-git-delete-branch = アーカイブ時にブランチを削除
repo-settings-git-delete-branch-hint = ワークスペースをアーカイブすると、作成したローカルブランチを削除します。リモートブランチは残ります。
repo-settings-git-archive-after-merge = マージ後にアーカイブ
repo-settings-git-archive-after-merge-hint = プルリクエストまたはマージリクエストがマージされたワークスペースをアーカイブします。
repo-settings-git-update-base = マージ後にベースを更新
repo-settings-git-update-base-hint = マージ後に、ローカルのベースブランチを早送りします。独自のコミットがあるブランチはそのままにします。
repo-settings-git-set-upstream = プッシュ時にアップストリームを設定
repo-settings-git-set-upstream-hint = 新しいワークスペースから通常の git push を行うと、ブランチのアップストリームを設定します。
repo-settings-git-upstream-issues = アップストリームの課題
repo-settings-git-upstream-issues-hint = フォークでは、課題はフォーク元のリポジトリから取得します。
repo-settings-git-files-to-copy = コピーするファイル
repo-settings-git-files-to-copy-hint = 新しいワークスペースがチェックアウトから受け取る、無視されたファイルです。パターンはカンマで区切ります。

# What a text field shows while it is empty and has nothing to fall back to.
repo-settings-not-set = 未設定
# Branch from's first choice. $branch is the branch the layers below set.
repo-settings-branch-from-default = 既定（{ $branch }）
repo-settings-branch-from-default-hint = settings.toml または config.json のブランチを使います。
repo-settings-branch-from-project-default = プロジェクトの既定ブランチ
repo-settings-branch-from-project-default-hint = リモートが既定として示すブランチです。
# The first choice of a switch a layer below may decide.
repo-settings-follow-on = 既定（オン）
repo-settings-follow-off = 既定（オフ）
repo-settings-follow = 既定
repo-settings-follow-hint = 値は settings.toml、config.json、または既定値から取得します。
# A switch's own choices.
repo-settings-switch-on = オン
repo-settings-switch-off = オフ
repo-settings-switch-hint = config.json の内容にかかわらず、このプロジェクトに適用します。
repo-settings-committed-switch-hint = ワークスペースの settings.toml に書き込まれます。

# The Scripts pane: the row that names the Workspace written to, then its line.
repo-settings-writes-to = 書き込み先
repo-settings-writes-to-hint = 変更を受け取る settings.toml を持つワークスペースです。変更は、そのブランチがマージされるとプロジェクトに反映されます。

# A Workspace picker with none chosen.
repo-settings-choose-workspace = ワークスペースを選択
# The default run script picker with none set.
repo-settings-no-default-script = なし
# A Workspace in that picker. $branch is its branch name; a long one is cut to 30 characters, so keep this short.
repo-settings-on-branch = ブランチ { $branch }
# Title shown when there is no live Workspace to write scripts onto.
repo-settings-no-workspace-title = 書き込み先のワークスペースがありません
# Why there is no Workspace to write to. Keep the `backticks` and the file name.
repo-settings-no-workspace = スクリプトはワークスペースの `.ensemblr/settings.toml` に保存され、そのブランチがマージされるとプロジェクトに反映されます。Ensemblr がプロジェクト自身のチェックアウトに書き込むことはありません。
# Button: make a Workspace and stay here to write to it.
repo-settings-new-workspace = スクリプト用のワークスペースを作成
# The same button while the Workspace is being made.
repo-settings-creating-workspace = 作成中…
# Section title for the lifecycle scripts.
repo-settings-lifecycle = ライフサイクル
# The setup script's row: label, then the line under it.
repo-settings-setup = セットアップ
repo-settings-setup-hint = ワークスペースを開くと実行されます。依存するものが変わっていない場合は実行されません。
# The archive script's row: label, then the line under it.
repo-settings-archive = アーカイブ
repo-settings-archive-hint = ワークスペースをアーカイブする前に実行されます。
# A command field's empty text.
repo-settings-no-command = コマンドなし
# The run mode row: label, then the line under it.
repo-settings-run-mode = 実行スクリプトの実行範囲
repo-settings-run-mode-hint = 実行スクリプトを複数のワークスペースで同時に実行できるかどうかです。
# A run mode's name, then the line under it.
repo-settings-run-mode-concurrent = 複数のワークスペースで同時に
repo-settings-run-mode-concurrent-hint = スクリプトを開始しても、他の場所で実行中のものは動き続けます。
repo-settings-run-mode-nonconcurrent = 一度に 1 つのワークスペースで
repo-settings-run-mode-nonconcurrent-hint = スクリプトを開始すると、プロジェクトの他のワークスペースで実行中の実行スクリプトは停止します。
# The "run after setup" row: label, then the line under it.
repo-settings-auto-run = セットアップ後に実行
repo-settings-auto-run-hint = セットアップが終わると、既定の実行スクリプトを開始します。

# Section title of the Run scripts list.
repo-settings-run-scripts = 実行スクリプト
# The line under that title. "Run tab" is the Dock's tab of that name.
repo-settings-run-scripts-line = ドックの「実行」タブが開始するコマンドです。
# Shown when the Project has no run script yet.
repo-settings-no-run-scripts = 実行スクリプトはまだありません。
# A run script's line when it is the default and has places. $places is a comma-separated list of places.
repo-settings-run-script-default-available = 既定のスクリプトです。{ $places } で利用できます。
# A run script's line when it is the default.
repo-settings-run-script-default = 既定のスクリプトです。
# A run script's line. $places is a comma-separated list of places.
repo-settings-run-script-available = { $places } で利用できます。
# The default script's row: label, then the line under it.
repo-settings-default-script = 既定のスクリプト
repo-settings-default-script-hint = ドックが最初に開始し、「セットアップ後に実行」でも開始されるスクリプトです。
# The icon picker's tooltip. $icon is the icon's name, such as "Shield check".
repo-settings-icon-tip = アイコン：{ $icon }
# Remove a run script (a button's accessible label). $name is the script's name.
repo-settings-remove = { $name } を削除
# The question before removing a run script. $name is the script's name.
repo-settings-remove-question = { $name } を削除しますか？
# The remove button.
repo-settings-remove-button = 削除
# Shown when a new script has no name.
repo-settings-needs-name = スクリプトに名前を付けてください。
# Shown when a new script has no command.
repo-settings-needs-command = スクリプトが実行するコマンドを指定してください。
# Shown when a new script's name is already used.
repo-settings-name-taken = その名前の実行スクリプトがすでにあります。
# Shown when a request is made while the computer that holds the Project isn't connected.
repo-settings-not-connected = このプロジェクトを保持するコンピューターが接続されていないため、読み取りも保存も行われませんでした。
# Shown when the settings file changed since it was read.
repo-settings-scripts-changed = 読み込み後にファイルが変更されたため、何も保存されませんでした。もう一度変更してください。
# The line under the question before removing a run script. Keep the file name.
repo-settings-remove-script-line = このプロジェクトの settings.toml から削除されます。元に戻すには、もう一度追加してください。
# The new script's name field label.
repo-settings-new-name = 名前
# The new script's command field label.
repo-settings-new-command = コマンド
# The button that adds the new script.
repo-settings-add = 追加
# The new script's row: label, then the line under it. "dev" is an example script name.
repo-settings-add-script = 実行スクリプトを追加
repo-settings-add-script-hint = dev のような名前と、実行するコマンドを指定します。

# Settings file pane: the section about edits made in the checkout.
repo-settings-stranded-section = チェックアウト内の編集
# The checkout's file has edits that are on no branch. Keep the `backticks` and the file name.
repo-settings-stranded = チェックアウトの `.ensemblr/settings.toml` に、どのブランチにも入っていない編集があります。ワークスペースに公開すると、そのブランチがマージされたときにプロジェクトに反映されます。
# Nothing is stranded in the checkout. Keep the `backticks` and the file name.
repo-settings-not-stranded = チェックアウトの `.ensemblr/settings.toml` は最後のコミットと同じです。公開するものはありません。
# The Workspace picker's row here: label, then the line under it.
repo-settings-publish-to = 公開先
repo-settings-publish-to-hint = チェックアウトの編集を受け取る settings.toml を持つワークスペースです。
# Button: preview the merge.
repo-settings-preview = マージをプレビュー

# Button: publish the checkout's edits onto a Workspace. $workspace is its name.
repo-settings-publish = { $workspace } に公開
# What the preview's diff is. $workspace is the Workspace's name. Keep the file name.
repo-settings-preview-heading = { $workspace } の settings.toml で変更される行：
# The merge changes nothing. $workspace is the Workspace's name.
repo-settings-nothing-to-merge = マージするものはありません。{ $workspace } にはすでにこれらの設定があります。
# The merge conflicts. $count is the number of conflicts, $workspace the Workspace's name.
repo-settings-conflicted = { $count ->
   *[other] マージに { $count }件の競合があるため、どちらのファイルも変更されませんでした。{ $workspace } のファイルを手動で編集してください。
}
# Published, with where the old file is. $workspace is the Workspace's name, $path where its file from before is kept. Keep the `backticks`.
repo-settings-published = { $workspace } に公開しました。以前のファイルは `{ $path }` にあります。
# The restore row: label, then the line under it.
repo-settings-restore = チェックアウトのコピーを復元
repo-settings-restore-hint = 編集内容がブランチに安全に入ったら、チェックアウトのファイルを最後のコミットの状態に戻します。
# The restore button.
repo-settings-restore-button = 復元
# The question before restoring. Keep the `backticks` and the file name.
repo-settings-restore-question = チェックアウトの `.ensemblr/settings.toml` を最後のコミットの状態に戻しますか？ 先に、編集済みファイルのコピーを保存します。
# The restore dialog's confirm button.
repo-settings-restore-confirm = 復元
# The restore dialog's cancel button.
repo-settings-cancel = キャンセル
# Restored, with where the edited copy is. $path is that copy's path. Keep the `backticks`.
repo-settings-restored = 復元しました。チェックアウトの編集済みコピーは `{ $path }` にあります。

# Actions pane: the line over the prompts. Keep the file name.
repo-settings-actions-line = 自分のテキストは、各アクションへの指示として自分にだけ適用されます。チームには settings.toml の共有テキストが適用されます。
# Actions pane: the prompts' section title.
repo-settings-prompts = アクションのプロンプト
# A prompt's label, then the line under it.
repo-settings-prompt-code-review = コードレビュー
repo-settings-prompt-code-review-hint = 「レビュー」ボタンへの指示です。
repo-settings-prompt-create-pr = プルリクエストまたはマージリクエストを作成
repo-settings-prompt-create-pr-hint = 「プルリクエストまたはマージリクエストを作成」への指示です。
repo-settings-prompt-fix-errors = エラーを修正
repo-settings-prompt-fix-errors-hint = 「エラーを修正」への指示です。
repo-settings-prompt-resolve-conflicts = 競合を解消
repo-settings-prompt-resolve-conflicts-hint = 「競合を解消」への指示です。
repo-settings-prompt-branch-rename = ブランチ名
repo-settings-prompt-branch-rename-hint = エージェントがブランチに名前を付けるときの指示です。
repo-settings-prompt-general = すべての新しいチャット
repo-settings-prompt-general-hint = このプロジェクトのすべての新しいチャットで、最初のメッセージの前に付きます。
# The committed text's label. Keep the file name.
repo-settings-shared = settings.toml の共有テキスト
# The chip of a prompt whose committed text applies. Keep the file name.
repo-settings-from-settings-toml = settings.toml より
# Where the shared text comes from instead, when it isn't committed. $source is a layer's name.
repo-settings-shared-from = { $source } より
# Shown when a prompt has no shared text.
repo-settings-no-shared = 共有テキストはありません。

# The user's own text's label.
repo-settings-yours-label = 自分のテキスト
# The user's own text's empty field.
repo-settings-yours-placeholder = このアクション用の自分のテキスト
# Says that the user's own text wins over the shared text.
repo-settings-yours-wins = 自分のテキストは、自分に対してだけ共有テキストの代わりに使われます。

# Security pane: the section title.
repo-settings-permission-mode = 権限モード
# The line under it.
repo-settings-permission-line = このコンピューター上で、このプロジェクトのエージェントが確認なしでどこまで動けるかです。ワークスペース自身のモードが優先されます。
# The choice that follows the lower layers. Keep the file name.
repo-settings-follow-config = config.json に従う
# The same choice naming the mode it gives now. $mode is a Permission mode's name.
repo-settings-follow-config-mode = config.json に従う：{ $mode }
repo-settings-follow-config-hint = config.json がこのプロジェクトに指定するモードです。
# A Permission mode's name, then the line under it.
repo-settings-mode-workspace-trusted = ワークスペースを信頼
repo-settings-mode-workspace-trusted-hint = ワークスペース内の作業は自由に実行され、外に出るときは先に確認します。
repo-settings-mode-approval-required = 承認が必要
repo-settings-mode-approval-required-hint = 書き込みのたびに先に確認します。
repo-settings-mode-read-only = 読み取り専用
repo-settings-mode-read-only-hint = エージェントは何も変更しません。

# Environment pane: the variables in effect.
repo-settings-variables-in-effect = 有効な変数
# The line under them.
repo-settings-variables-in-effect-line = このプロジェクトのエージェント、実行スクリプト、ターミナルが受け取る変数と、その取得元です。
# Shown when the Project has no variables.
repo-settings-no-variables = このプロジェクトに変数はありません。
# A variable that is the user's own.
repo-settings-variable-yours = 自分
# A variable's source. $source is a layer's name.
repo-settings-variable-from = { $source } より
# A variable's source when a higher layer hides the user's own. $from is the text of the source above.
repo-settings-variable-shadowed = { $from }（自分の値より優先）
# The user's own variables, as a section title.
repo-settings-yours = 自分
# The line under them. Keep NAME=value and the file names as they are.
repo-settings-yours-line = 1 行に 1 つの NAME=value を、このコンピューター上のこのプロジェクト用に指定します。名前ごとに settings.toml が優先され、これらは config.json より優先されます。
# A line that isn't NAME=value. $line is its number. Keep NAME=value as it is.
repo-settings-bad-variable = { $line }行目が、英字、数字、_ の名前による NAME=value の形式ではないため、何も保存されませんでした。

# The Git pane's forge row: its label, then the line under it. Say that the host decides when it is left on automatic.
repo-settings-git-forge = フォージ

repo-settings-git-forge-hint = ホストから判別できない場合に、このリポジトリがどのフォージ上にあるかを指定します。セルフマネージドの GitLab では、ここで GitLab を選ぶか、glab にサインインしておく必要があります。

# The forge row's choices: the name, then the line under it. Keep each short.
repo-settings-git-forge-auto = 自動

repo-settings-git-forge-auto-line = ホストから判別します

# Same as English.
repo-settings-git-forge-github = GitHub

repo-settings-git-forge-github-line = プルリクエスト（gh 経由）

# Same as English.
repo-settings-git-forge-gitlab = GitLab

repo-settings-git-forge-gitlab-line = マージリクエスト（glab 経由）

repo-settings-git-forge-none = なし

repo-settings-git-forge-none-line = プルリクエストもマージリクエストも使いません

# The forge section's title in the Git pane.
repo-settings-forge = フォージ
