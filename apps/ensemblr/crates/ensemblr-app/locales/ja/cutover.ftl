## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = Ensemblr 0.2 から移行

# Closes the review.
cutover-close = 閉じる

# Copies the review as a text report.
cutover-copy-report = レポートをコピー

# Button that runs the reviewed plan.
cutover-run = 移行を実行

# Leaves a review with nothing left to run.
cutover-done = 完了

# Shown while the old installation is scanned.
cutover-scanning = 既存のインストールを確認中…

# Shown while the plan runs.
cutover-applying = 確認済みの項目を移行中…

# Headline when the plan is ready.
cutover-ready = 移行の準備ができました

# Explains the ready plan.
cutover-ready-detail = 下の項目をすべて確認してください。「移行を実行」はこの計画をそのまま適用します。移行元が変わった場合、Ensemblr は書き込む前に停止します。

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = 続行する前に Ensemblr 0.2 を終了してください。

# Explains the blocked state.
cutover-blocked-detail = 旧アプリとそのデーモンが停止したあと、Ensemblr がもう一度確認します。

# Headline when there is nothing to move.
cutover-empty = 移行するものはありません

# Explains the empty state.
cutover-empty-detail = Ensemblr 0.2 のフォルダに、プロジェクト、ワークスペース、再開できるセッションは見つかりませんでした。

# Headline when the scan failed.
cutover-failed = Ensemblr は既存のインストールを確認できませんでした。

# Headline after the plan ran.
cutover-applied = 移行が完了しました

# Headline when everything was already moved.
cutover-repeated = すべて移行済みです

# Button that scans again.
cutover-try-again = もう一度確認

# Why a ready plan can't run yet, beside its button.
cutover-only-release = 移行を実行できるのは Release ビルドだけです。

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Ensemblr のデーモンを待っています。

# How to go back to Ensemblr 0.2 after cutover.
cutover-rollback = Ensemblr 0.2 のファイルは元の場所に残っています。戻るには、この Ensemblr を終了して 0.2 を開き直してください。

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

# The summary's labels, read after their number: "3 will move".
cutover-already-present-count = 件はすでにあります

cutover-skipped-count = 件は 0.2 に残します

# The summary's two rows: what the scan found, and what happens to it.
cutover-found = 検出

cutover-outcome = 結果

cutover-not-migrated-count = 件は移行しません

# The summary's label for moved items, after a run: "3 moved".
cutover-adopt-count-moved = 件を移行しました

# The summary's label for items that will move, before a run: "3 will move".
cutover-adopt-count-will = 件を移行します

# The noun after a number of Projects in the summary; singular.
cutover-project-one = 件のプロジェクト

# The noun after a number of Projects in the summary; plural.
cutover-project-other = 件のプロジェクト

# The noun after a number of Workspaces in the summary; singular.
cutover-workspace-one = 件のワークスペース

# The noun after a number of Workspaces in the summary; plural.
cutover-workspace-other = 件のワークスペース

# The noun after a number of resumable Sessions in the summary; singular.
cutover-session-one = 件の再開できるセッション

# The noun after a number of resumable Sessions in the summary; plural.
cutover-session-other = 件の再開できるセッション

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = プロジェクト { $projects }件、ワークスペース { $workspaces }件、再開できるセッション { $sessions }件を移行しました。

# A kind of data cutover doesn't move.
cutover-not-migrated-board = ボードの列と並び順
cutover-not-migrated-pins = ピン留めしたワークスペース
cutover-not-migrated-chat-tabs = 開いているチャットタブとその順序
cutover-not-migrated-ui-preferences = ウィンドウとインターフェースの設定

# One kind of data not moved, whose count Ensemblr 0.2 never kept; singular. Shown after a number of kinds.
cutover-not-counted-one = 種類のデータは移行しません（件数不明）

# The same, plural.
cutover-not-counted-other = 種類のデータは移行しません（件数不明）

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
