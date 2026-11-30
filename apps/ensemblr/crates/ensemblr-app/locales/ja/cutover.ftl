## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = Ensemblr 0.2 から移行

# Closes the review.
cutover-close = 今はしない

# Copies the review as a text report.
cutover-copy-report = レポートをコピー

# Button that runs the reviewed plan.
cutover-run = 適用

# Leaves a review with nothing left to run.
cutover-done = 完了

# Shown while the old installation is scanned.
cutover-scanning = 既存のインストールを確認中…

# Shown while the plan runs.
cutover-applying = 確認済みの項目を移行中…

# Headline when the plan is ready.
cutover-ready = 移行の準備ができました

# Explains the ready plan.
cutover-ready-detail = 適用する前に以下のプランを確認してください。変更があった場合は、新しいプランを確認してください。

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Ensemblr 0.2 はまだ実行中です

# Explains the blocked state.
cutover-blocked-detail = Ensemblr 0.2 を終了してデーモンを停止し、もう一度確認してください。

# Headline when there is nothing to move.
cutover-empty = 移行するものはありません

# Explains the empty state.
cutover-empty-detail = このプランを適用して、このフォルダーの確認を完了できます。

# Headline when the scan failed.
cutover-failed = Ensemblr は確認を完了できませんでした

# Headline after the plan ran.
cutover-applied = 移行が完了しました

# Headline when everything was already moved.
cutover-repeated = 新たに引き継いだプロジェクト、ワークスペース、セッションはありません。

# Button that scans again.
cutover-try-again = もう一度確認

# Why a ready plan can't run yet, beside its button.
cutover-only-release = 移行を実行できるのは Release ビルドだけです。

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Ensemblr のデーモンを待っています。

# The place items move from; a product name.
# Same as English.
cutover-source = Ensemblr 0.2

# The place items move to: this Release build; a channel name.
# Same as English.
cutover-destination = Release

# Summary row label.
cutover-projects = プロジェクト

# Summary row label.
cutover-workspaces = ワークスペース

# Summary row label.
cutover-sessions = 再開できるセッション

# Summary row label: items left behind.
cutover-skipped = Ensemblr 0.2 に残す

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = 移行しない

# A row's verdict before a run: the item will be moved.
cutover-adopt = 移行する

# A row's verdict once cutover ran.
cutover-adopted = 移行済み

# A row's verdict: the item is already here.
cutover-already-present = すでにあります

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = プロジェクト { $projects }件、ワークスペース { $workspaces }件、再開できるセッション { $sessions }件を移行しました。

# A kind of data cutover doesn't move.
cutover-not-migrated-board = ボードの列と並び順
cutover-not-migrated-pins = ピン留めしたワークスペース
cutover-not-migrated-chat-tabs = 開いているチャットタブとその順序
cutover-not-migrated-ui-preferences = ウィンドウとインターフェースの設定

# A row's count when Ensemblr 0.2 kept none.
cutover-observed-unknown = Ensemblr 0.2 では集計されていません

# A row's count in Ensemblr 0.2. { $count } is a number.
cutover-observed-count = Ensemblr 0.2 で { $count }件を検出

# Why an item is left in Ensemblr 0.2.
cutover-skip-unsafe-path = 安全でないパス
cutover-skip-missing = パスが存在しません
cutover-skip-not-directory = フォルダではありません
cutover-skip-not-repository = 対応する Git リポジトリがありません
cutover-skip-broken-worktree = Git ワークツリーが壊れています
cutover-skip-branch-collision = ブランチが別のワークスペースですでに使われています
cutover-skip-session-collision = セッションがすでに別のワークスペースに属しています
cutover-skip-malformed-config = 設定を安全に読み取れませんでした

# A Harness's name; product names, keep as is.
# Same as English.
cutover-harness-claude-code = Claude Code
# Same as English.
cutover-harness-codex = Codex
# Same as English.
cutover-harness-pi = Pi
cutover-harness-fake = テスト用エージェント

# A skipped item 0.2's files don't name.
cutover-unreadable-item = 読み取れない項目

cutover-root-title = ワークスペースのフォルダーを確認

cutover-root-detail = Ensemblr 0.2 が使うフォルダーを確認してください。別のフォルダーを選んでも、0.2 は元の場所を使い続けます。

cutover-environment-root = このフォルダーは環境変数で指定されています。

cutover-before-apply = 「適用」を選ぶまで変更は行われません。0.2 のデータベースとワークスペースのファイルは変更されません。続ける前に 0.2 を終了し、デーモンを停止してください。

cutover-linux-settings = Linux では、両方のバージョンの Ensemblr が同じ設定ファイルを使います。

cutover-confirm-root = フォルダーを確認

cutover-change-root = 別のフォルダーを選択

cutover-review-root = フォルダーを変更

cutover-root-missing = このフォルダーが見つかりません。確認する前にフォルダーを復元してください。

cutover-root-changed = 適用中にフォルダーが置き換えられました。フォルダーを再確認し、新しいプランを確認してください。

cutover-evidence = 0.2 のインストールの一部を確認できませんでした。フォルダーを確認して、引き継げる項目を調べてください。

cutover-review-again = 一部の変更はすでに反映されている可能性があります。再確認して新しいプランを安全に確認できます。

cutover-decline = 今後は案内しない

cutover-decline-title = この確認を今後は案内しないようにしますか？

cutover-decline-detail = アプリメニューやコマンドパレットの「Ensemblr 0.2 から移行…」から引き続き開けます。

cutover-decline-confirm = 今後は案内しない

cutover-cancel = キャンセル

cutover-settings = 設定

cutover-settings-shared = 既存の設定がすでに適用されています。

cutover-settings-run-later = 取り込んだスクリプト、コマンド、実行ファイルのパスは後で実行に使われることがあります。適用する前に値を確認してください。

cutover-settings-imported = 取り込む設定

cutover-settings-kept = 設定済みの項目

cutover-settings-skipped = 取り込まない設定

cutover-settings-managed = 管理対象の設定です。このバージョンで個別に設定してください。

cutover-settings-invalid = このバージョンではこの値を使えません。

cutover-settings-conflict = 使用中の設定と競合します。

cutover-found-summary = { $projects } { $projects ->
        [one] 件のプロジェクト
       *[other] 件のプロジェクト
    } · { $workspaces } { $workspaces ->
        [one] 件のワークスペース
       *[other] 件のワークスペース
    } · { $sessions } { $sessions ->
        [one] 件の再開できるセッション
       *[other] 件の再開できるセッション
    }

cutover-outcome-summary = { $adopt } { $tense ->
        [applied] 件を移行しました
       *[review] 件を移行します
    } · { $present } 件はすでにあります · { $skipped } 件は 0.2 に残します · { $omitted } 件は移行しません{ $unknown ->
        [0] { "" }
        [one] { " · " }{ $unknown } 種類のデータは移行しません（件数不明）
       *[other] { " · " }{ $unknown } 種類のデータは移行しません（件数不明）
    }

cutover-settings-imported-done = 取り込んだ設定

cutover-settings-skipped-done = 取り込まなかった設定
