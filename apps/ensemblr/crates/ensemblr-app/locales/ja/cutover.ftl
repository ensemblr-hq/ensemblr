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
cutover-applying = 追加中…

# Headline when the plan is ready.
cutover-ready = 追加の準備ができました

# Explains the ready plan.
cutover-ready-detail = 適用する前に以下のプランを確認してください。変更があった場合は、新しいプランを確認してください。

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Ensemblr 0.2 はまだ実行中です

# Explains the blocked state.
cutover-blocked-detail = Ensemblr 0.2 を終了してから、もう一度確認してください。

# Headline when there is nothing to move.
cutover-empty = 追加する項目はありません

# Explains the empty state.
cutover-empty-detail = このプランを適用して、このフォルダーの確認を完了できます。

# Headline when the scan failed.
cutover-failed = Ensemblr は確認を完了できませんでした

# Headline after the plan ran.
cutover-applied = 確認完了

# Headline when everything was already moved.
cutover-repeated = 新たに引き継いだプロジェクト、ワークスペース、セッションはありません。

# Button that scans again.
cutover-try-again = もう一度確認

# Why a ready plan can't run yet, beside its button.
cutover-only-release = この操作は、インストール済みの Ensemblr でのみ行えます。

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Ensemblr のデーモンを待っています。

# Summary row label.
cutover-projects = プロジェクト

# Summary row label.
cutover-workspaces = ワークスペース

# Summary row label.
cutover-sessions = 再開できるセッション

# Summary row label: items left behind.
cutover-skipped = Ensemblr 0.2 に残す

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = 引き継がない項目

# A row's verdict before a run: the item will be moved.
cutover-adopt = 追加予定

# A row's verdict once cutover ran.
cutover-adopted = 追加済み

# A row's verdict: the item is already here.
cutover-already-present = すでにあります

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = プロジェクト { $projects }件、ワークスペース { $workspaces }件、再開できるセッション { $sessions }件を追加しました。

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

# Heading for confirming the suggested root folder.
cutover-root-title = ルートフォルダーを確認

# Why the folder needs confirmation.
cutover-root-detail = Ensemblr 0.2 が使うフォルダーを確認してください。別のフォルダーを選んでも、0.2 は元の場所を使い続けます。

# Explains why the folder picker is unavailable.
cutover-environment-root = このフォルダーは環境変数で指定されています。

# What Apply changes and what to close before continuing.
cutover-before-apply = 「適用」を選ぶまで変更は行われません。0.2 のデータベースとワークスペースのファイルは変更されません。続ける前に Ensemblr 0.2 を終了してください。

# Explains which root Ensemblr uses after Apply.
cutover-root-after-apply = 適用すると、インポートする項目がない場合でも、このフォルダーが Ensemblr のルートフォルダーになります。
cutover-fixed-root-recovery = Ensemblr はこのルートフォルダーを使用できません。フォルダーを指定する環境変数を変更し、Ensemblr とデーモンを再起動してください。

# Confirms the proposed folder and checks it.
cutover-confirm-root = フォルダーを確認

# Opens the folder picker.
cutover-change-root = 別のフォルダーを選択

# Returns to the root selection step.
cutover-review-root = フォルダーを変更

# The proposed folder does not exist.
cutover-root-missing = このフォルダーが見つかりません。確認する前にフォルダーを復元してください。

# The confirmed folder was replaced during Apply.
cutover-root-changed = 適用中にフォルダーが置き換えられました。

# Some evidence about the old installation could not be read.
cutover-evidence = 0.2 のインストールの一部を確認できませんでした。フォルダーを確認して、引き継げる項目を調べてください。

# Recovery when some of the requested changes may already be in place.
cutover-review-again = 一部の変更はすでに反映されている可能性があります。再確認して新しいプランを安全に確認できます。
cutover-root-interrupted = 一部の変更はすでに適用されている可能性があります。フォルダーを確認し、新しいプランを確認してください。続ける前に Ensemblr 0.2 を終了してください。0.2 のデータベースとワークスペースのファイルはそのままです。

# Opens the confirmation for turning off future offers.
cutover-decline = 今後は案内しない

# Heading of the permanent decline confirmation.
cutover-decline-title = この確認を今後は案内しないようにしますか？

# Explains how to open the review manually after declining.
cutover-decline-detail = アプリメニューやコマンドパレットの「Ensemblr 0.2 から移行…」から引き続き開けます。

# Turns off future offers.
cutover-decline-confirm = 今後は案内しない

# Closes the permanent decline confirmation.
cutover-cancel = キャンセル

# Heading of the settings section.
cutover-settings = 設定

# The same settings file is already in use.
cutover-settings-shared = 両方のバージョンが同じ設定ファイルを使用します。既存の設定がすでに適用されています。
cutover-settings-source = Ensemblr 0.2 の設定ファイル
cutover-settings-destination = このバージョンの設定ファイル

# Explains why imported executable settings need review.
cutover-settings-run-later = 取り込んだスクリプト、コマンド、実行ファイルのパスは後で実行に使われることがあります。適用する前に値を確認してください。

# Heading for settings that will be imported.
cutover-settings-imported = 取り込む設定

# Heading for settings already set in the destination.
cutover-settings-kept = 設定済みの項目

# Heading for settings the plan will skip.
cutover-settings-skipped = 取り込まない設定

# A managed setting needs separate setup.
cutover-settings-managed = 管理対象の設定です。このバージョンで個別に設定してください。

# This version cannot use the value.
cutover-settings-invalid = このバージョンではこの値を使えません。

# An existing setting conflicts with the proposed value.
cutover-settings-conflict = 使用中の設定と競合します。

# Counts of Projects, Workspaces and resumable Sessions found.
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

# Counts by outcome before or after Apply.
cutover-outcome-summary = { $adopt } { $tense ->
        [applied] 件を追加しました
       *[review] 件を追加します
    } · { $present } 件はすでにあります · { $skipped } 件は 0.2 に残します · { $omitted } 件は引き継ぎません{ $unknown ->
        [0] { "" }
        [one] { " · " }{ $unknown } 種類のデータは引き継ぎません（件数不明）
       *[other] { " · " }{ $unknown } 種類のデータは引き継ぎません（件数不明）
    }

# Heading for settings imported by Apply.
cutover-settings-imported-done = 取り込んだ設定

# Heading for settings skipped by Apply.
cutover-settings-skipped-done = 取り込まなかった設定
