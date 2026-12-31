## The sidebar's words: the nav, the rows' accessible names, the footer's health phrases, and the dialogs its rows open (phase 7, Builder B).

# The raised button at the top, and its menu's other two ways to add a Project (Open project… is [`OPEN_PROJECT`]).
sidebar-new-project = 新規プロジェクト
# Open repository: clones from GitHub, GitLab or any git address.
sidebar-open-hosted-project = リポジトリを開く…
# Quick start.
sidebar-quick-start = クイックスタート…
# The search button's tooltip.
sidebar-search = プロジェクトとワークスペースを検索
# The filter field's placeholder.
sidebar-filter-placeholder = プロジェクトとワークスペース
# The nav's rows.
sidebar-board = ボード
# History.
sidebar-history = 履歴
# The Issues view, while a tracker account is connected.
# Same as English.
sidebar-issues = 課題
# Needs you.
sidebar-needs-you = 要対応
# The pinned group's header.
sidebar-pinned = ピン留め
# The Projects' header, below the pinned group.
sidebar-projects = プロジェクト
# A Project header's + button's tooltip, naming the Project it adds to.
sidebar-new-in = { $project } に新規ワークスペース
# A row's menu button.
sidebar-row-menu = その他
# The empty sidebar.
sidebar-no-projects = プロジェクトはまだありません。
# Its action.
sidebar-open-project = プロジェクトを開く
# New project's menu item that opens a folder.
sidebar-open-project-item = プロジェクトを開く…
# The folder picker's button.
sidebar-open-project-prompt = 開く
# A filter that matches nothing.
sidebar-no-matches = 一致するプロジェクトやワークスペースはありません。
# The footer's help button.
sidebar-shortcuts = キーボードショートカット
# The rename dialog.
sidebar-rename-title = ワークスペースの名前を変更
# Its button.
sidebar-rename = 名前を変更
# Its note: what follows the name.
sidebar-rename-note = このワークスペースが作ったブランチも新しい名前に変わります。
# The archive dialog's title.
sidebar-archive-title = { $name } をアーカイブしますか？
# Its body.
sidebar-archive-body = ワークツリーは削除されますが、作業は履歴に残り、復元できます。git が無視するファイルは削除されます。ただし .context と「コピーするファイル」の対象は除きます。
# Its button.
sidebar-archive = アーカイブ
# The delete dialog's title.
sidebar-delete-title = { $name } を削除しますか？
# Its body.
sidebar-delete-body = アーカイブした作業、ワークツリー、作成したブランチは完全に削除されます。
# Its button.
sidebar-delete = 削除
# A Harness's name. Case: claude-code.
# Same as English.
sidebar-harness-claude-code = Claude Code
# A Harness's name. Case: codex.
# Same as English.
sidebar-harness-codex = Codex
# A Harness's name. Case: pi.
# Same as English.
sidebar-harness-pi = Pi
# Muse Code's name.
# Same as English.
sidebar-harness-muse = Muse Code
# A Harness's name. Case: fake.
sidebar-harness-fake = テストエージェント
# What a mark says to a screen reader and in its tooltip. Case: idle.
sidebar-mark-name-idle = 待機中
# What a mark says to a screen reader and in its tooltip. Case: working.
sidebar-mark-name-working = 作業中
# What a mark says to a screen reader and in its tooltip. Case: needs-approval.
sidebar-mark-name-needs-approval = 要対応：承認
# What a mark says to a screen reader and in its tooltip. Case: needs-answer.
sidebar-mark-name-needs-answer = 要対応：質問
# What a mark says to a screen reader and in its tooltip. Case: needs-password.
sidebar-mark-name-needs-password = 要対応：パスワード
# What a mark says to a screen reader and in its tooltip. Case: needs-review.
sidebar-mark-name-needs-review = 要対応：プランのレビュー
# What a mark says to a screen reader and in its tooltip. Case: needs-notification.
sidebar-mark-name-needs-notification = 要対応：エージェントからのメッセージ
# What a mark says to a screen reader and in its tooltip. Case: finished.
sidebar-mark-name-finished = 完了（未読）
# A Workspace mark's tooltip for a failed Session: its `session`'s name ahead of what `said` says.
sidebar-session-failed = { $session }：{ $said }
# Where a Workspace's branch and pull request stand, in words. $forge is `github`, `gitlab` or `other`: a merge request on GitLab, a pull request elsewhere. $number is its number.
sidebar-git-name-number = { $forge ->
    [gitlab] マージリクエスト !{ $number }
   *[other] プルリクエスト #{ $number }
}
# What a Workspace's pull request is called before its number is known. $forge is `github`, `gitlab` or `other`.
sidebar-git-name-pull-request = { $forge ->
    [gitlab] マージリクエスト
   *[other] プルリクエスト
}
# Where a Workspace's branch and pull request stand, in words. Case: branch. $forge is `github`, `gitlab` or `other`.
sidebar-git-name-branch = { $forge ->
    [gitlab] マージリクエストはまだありません
   *[other] プルリクエストはまだありません
}
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-draft = { $pr } · ドラフト
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-open = { $pr } オープン
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-checking = { $pr } オープン · チェック実行中
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-failing = { $pr } オープン · チェック失敗
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-conflicting = { $pr } オープン · ベースと競合
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-ready = { $pr } オープン · マージ可能
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-merged = { $pr } マージ済み
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-closed = { $pr } クローズ済み
# Where a Workspace's branch and pull request stand, in words. Case: done.
sidebar-git-name-done = アーカイブ済み
# The footer's phrase and each popover line's. Case: ready.
sidebar-health-ready = 準備完了
# The footer's phrase and each popover line's. Case: checking.
sidebar-health-checking = エージェントをチェック中
# The footer's phrase and each popover line's. Case: connecting.
sidebar-health-connecting = 接続中
# The footer's phrase and each popover line's. Case: unreachable.
sidebar-health-unreachable = デーモンが停止中
# The footer's phrase and each popover line's. Case: incompatible.
sidebar-health-incompatible = デーモンの再起動が必要
# The footer's phrase and each popover line's. Case: no-agent.
sidebar-health-no-agent = エージェント未インストール
# The footer's phrase and each popover line's.
sidebar-health-setup = { $setup } の修正が必要
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-installed = { $harness } は未インストール
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-executable = { $harness } を実行できません
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-version-unreadable = { $harness } のバージョンが不明
# The footer's phrase: the Harness is older than Ensemblr can run. harness: its name.
sidebar-health-harness-too-old = { $harness } が古すぎます
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-signed-in = { $harness } は未サインイン
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-no-models = { $harness } にモデルがありません
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-timed-out = { $harness } が応答しません
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-models-unreadable = { $harness } のモデルを読み取れません
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-installed = 未インストール
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-executable = 実行不可
# A popover line's state for a Harness with a problem.
sidebar-line-state-version-unreadable = バージョン不明
# A Harness's state beside its name: older than Ensemblr can run.
sidebar-line-state-too-old = 古すぎます
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-signed-in = 未サインイン
# A popover line's state for a Harness with a problem.
sidebar-line-state-no-models = モデルなし
# A popover line's state for a Harness with a problem.
sidebar-line-state-timed-out = 応答なし
# A popover line's state for a Harness with a problem.
sidebar-line-state-models-unreadable = モデルを読み取れません
# What a popover line is about. Case: daemon.
sidebar-line-daemon = デーモン
# A popover line's state, after its subject. Case: ready.
sidebar-line-state-ready = 準備完了
# A popover line's state, after its subject. Case: checking.
sidebar-line-state-checking = チェック中
# A popover line's state, after its subject. Case: connecting.
sidebar-line-state-connecting = 接続中
# A popover line's state, after its subject. Case: unreachable.
sidebar-line-state-unreachable = 停止中
# A popover line's state, after its subject. Case: incompatible.
sidebar-line-state-incompatible = 別のバージョン
# A popover line's state, after its subject. Case: no-agent.
sidebar-line-state-no-agent = 未インストール
# A popover line's state, after its subject. Case: setup.
sidebar-line-state-setup = 要修正
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script-port = { $script } が :{ $port } で実行中
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script = { $script } が実行中
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-shell = { $command } が { $shell } で実行中
