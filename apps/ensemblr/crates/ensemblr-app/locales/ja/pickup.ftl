## Issue pickup in Repository → Scripts (ADR 0275): its rows, its Add and Edit dialog, the ready marker's menu and a run's record. Tracker names, branches, Workspace names, spans and file names stay as written.

# The section's title.
pickup-title = 課題の自動着手
# What the section is for.
pickup-intro = 準備ができた課題に取り組むエージェントを起動します。
pickup-empty = このプロジェクトでは課題に自動着手しません。
pickup-loading = 自動着手の設定を読み込み中…
# Button that opens the dialog for a new pickup.
pickup-add = 自動着手を追加
pickup-edit = 編集
# Menu item of a row.
pickup-remove = 削除…
# Menu item on a pickup the Workspace removes: puts the block back.
pickup-keep = 残す
# Button that opens the menu of statuses and labels.
pickup-choose = 選択
# Tooltip of a row's ⋯ button.
pickup-more = その他
# A refused write: somebody else changed settings.toml meanwhile.
pickup-file-changed = 読み込み後にファイルが変更されたため、何も保存されませんでした。もう一度変更してください。
pickup-file-unwritable = 何も保存されていません。書き込むと settings.toml の内容が一部失われるため、ファイルを直接編集してください。

# The card of teams and projects whose issues are picked up.
pickup-scope-title = 課題の取得元
pickup-scope-linear-teams = Linear のチーム
pickup-scope-linear-teams-hint = ここでバックログに表示する Linear の課題も決まります。
pickup-scope-linear-teams-all = これらのプロジェクトのすべてのチーム
pickup-scope-linear-projects = Linear のプロジェクト
pickup-scope-linear-projects-all = これらのチームのすべてのプロジェクト
pickup-scope-kaneo-projects = Kaneo のプロジェクト
# A list of teams or projects with nothing in it. $tracker is Linear or Kaneo.
pickup-scope-none = なし：{ $tracker } の課題には自動着手しません
pickup-scope-add-team = チームを追加
pickup-scope-add-linear-project = Linear プロジェクトを追加
pickup-scope-add-kaneo-project = Kaneo プロジェクトを追加
# Tooltip of a chip's × button. $name is the team or project.
pickup-scope-remove-tip = { $name } を削除
# Under a list that the Workspace changes. $entries is the list on the base branch.
pickup-scope-merged = ベースブランチ上：{ $entries }
pickup-scope-merged-none = ベースブランチ上：なし
# Under a list of the file that isn't used, because the user picked links for the tracker in Repository → Issues. $tracker is Linear or Kaneo.
pickup-scope-picked = 使われません。代わりに「{ settings-pane-issues }」で { $tracker } 用に選んだ内容が使われます。
pickup-scope-from-app = 「{ settings-pane-issues }」で選んだものです。
# Tooltip of a chip no connected account knows.
pickup-scope-unknown = 接続済みのどのアカウントにもこの項目はありません。
pickup-scope-repository = リポジトリ

# Before the ready status or label of a row, which follows it.
pickup-row-marked = 次の印が付いた課題
# $active is how many picked-up Sessions are at work, $limit how many are allowed.
pickup-row-at-work = { $limit } 件中 { $active } 件が作業中
# $limit is the most Sessions at once, 1 to 10.
pickup-row-at-most = 同時に最大 { $limit } 件
pickup-row-batched = 準備ができた課題はすべて 1 つのセッションで処理
pickup-row-unbatched = 課題ごとに 1 つのセッション
# $ago is a span such as 4m. $started and $left are counts of issues.
pickup-row-latest = 最終実行は { $ago } 前：開始 { $started } 件、対象外 { $left } 件
# $ago is a span such as 4m.
pickup-row-latest-none = 最終実行は { $ago } 前：準備ができた課題はありませんでした
pickup-row-latest-checked = 最終実行は { $ago } 前：アーカイブできるか確認しました
pickup-row-changed = オンにしたあとでステータスまたはプロンプトが変更されました。確認して、もう一度オンにしてください。
# Under a pickup that is off because what is picked under Repository → Issues is no longer what it was when the user turned it on.
pickup-row-links-changed = オンにしたあとで「{ settings-pane-issues }」で選んだ内容が変更されました。確認して、もう一度オンにしてください。
pickup-repository-changed = オンにしたときは { $approved } の課題でしたが、今は { $now } の課題です。これを使うには、もう一度オンにしてください。
pickup-repository-gone = オンにしたときは { $approved } の課題でしたが、今はどのリポジトリも読み込みません。もう一度オンにしてください。
pickup-repository-new = オンにしたときはどのリポジトリも読み込んでいませんでしたが、今は { $now } の課題です。これを使うには、もう一度オンにしてください。
pickup-row-not-merged = 未マージ
# Over the keys the Workspace changes. $branch is the Workspace's branch.
pickup-row-after-merge = { $branch } のマージ後：
# A pickup the Workspace removes. $branch is its branch.
pickup-row-removed = { $branch } で削除されます。マージされるまでは実行されます。
# Tooltip of the switch of a pickup that isn't merged.
pickup-row-switch-not-merged = 先にマージしてください。ベースブランチ上の設定のみ実行されます。

pickup-skip-linear = Linear の課題には自動着手しません。チームかプロジェクトを1つ以上指定してください。
pickup-skip-kaneo = Kaneo の課題には自動着手しません。プロジェクトを1つ以上指定してください。
# $tracker is Linear or Kaneo. The pick made in Repository → Issues is damaged on that Machine.
pickup-skip-links-unreadable = { $tracker } の課題には自動着手しません。「{ settings-pane-issues }」で選んだ内容を読み取れません。
# $key is a Linear team's key.
pickup-skip-team-ambiguous = { $key } は複数の Linear 組織でチームを指すため、スキップされます。一覧から正しいチームを選んでください。
# $key is a Kaneo project's key.
pickup-skip-project-ambiguous = { $key } は複数の Kaneo 組織でプロジェクトを指すため、スキップされます。一覧から正しいプロジェクトを選んでください。
pickup-forge-unknown = リポジトリのフォージを特定できませんでした。Linear または Kaneo だけを使う場合は、git.forge = "none" を設定してください。
pickup-skip-unknown-link = 接続済みの { $tracker } アカウントに { $name } がないため、そこからは課題に着手しません。
pickup-skip-unknown-marker = { $marker } というラベルも未完了のステータスもないため（{ $trackers }）、準備ができた課題はありません。

pickup-form-add-title = 課題の自動着手を追加
# $name is the pickup.
pickup-form-edit-title = { $name } を編集
pickup-form-name = 名前
pickup-form-status = 準備完了を示すステータス
pickup-form-label = 準備完了を示すラベル
pickup-form-status-or-label = 準備完了を示すステータスまたはラベル
pickup-form-prompt = プロンプト
pickup-form-prompt-hint = 課題のリンクはこのあとに追加されます。
# Field label: how often it looks for issues.
pickup-form-every = 実行間隔
# Field label: the most Sessions at once.
pickup-form-at-most = 上限
# After the At most field.
pickup-form-at-most-unit = 件を同時に処理
pickup-form-at-most-unit-batched = 件のセッションを同時に実行
pickup-form-batch = 準備ができた課題をまとめて処理
pickup-form-batch-help = 1 つのセッションが準備ができた課題をすべて引き受けます（一度に最大 { $count } 件）。
# $workspace is the Workspace whose settings.toml is written.
pickup-form-saved-in = { $workspace } に保存されます。そのブランチがマージされると反映されます。
pickup-form-turns-off = マージ時にオフになり、再びオンにするまで実行されません。
pickup-form-stale = このダイアログを開いたあとにファイルが変更されました。閉じて開き直してください。
pickup-form-add = 追加
pickup-form-save = 保存
pickup-form-saving = 保存中…

pickup-problem-name = 英字、数字、ハイフンを使い、64文字以内にしてください。
pickup-problem-name-taken = 別のオートメーションがこの名前を使っています。
pickup-problem-marker = ステータスまたはラベルを入力してください。
pickup-problem-prompt = プロンプトを入力してください。
pickup-problem-goal = プロンプトに /goal コマンドは使えません。ゴールを設定できるのはあなただけです。
pickup-problem-every = 整数に s、m、h のいずれかを付けてください。例：15m。
pickup-problem-every-short = 最短の間隔は 1m です。
pickup-problem-at-most = 1から10の数値を入力してください。

# A group of the ready marker's menu. $forge is GitHub or GitLab.
pickup-choices-labels = { $forge } のラベル
pickup-choices-reading = ステータスを読み込み中…
pickup-choices-reading-labels = ラベルを読み込んでいます…
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-choices-failed = 今は { $tracker } を読み込めません。名前は直接入力できます。
pickup-choices-no-team = 先にチームを指定してください。
pickup-choices-no-project = 先にプロジェクトを指定してください。
# $tracker is Linear or Kaneo. Every link was removed under Repository → Issues, which counts instead of the file.
pickup-choices-none-picked = { $tracker } の課題には自動着手しません。「{ settings-pane-issues }」で何も選ばれていません。
pickup-choices-no-status = { $tracker } にこの名前の未完了のステータスはありません。
pickup-choices-no-label = { $tracker } にこの名前のラベルはありません。
# $teams is a list of team or project keys.
pickup-choices-partly = すべてのチームには存在しません。{ $teams } にはありません。
pickup-choices-partly-projects = 一部のプロジェクトにありません: { $projects } にありません。

pickup-remove-title = { $name } を削除しますか？
# $workspace is the Workspace whose settings.toml is written.
pickup-remove-body = { $workspace } の settings.toml から削除されます。そのブランチがマージされるまでは自動着手が実行されます。
pickup-remove-body-unmerged = { $workspace } の settings.toml から削除されます。
pickup-remove-ok = 削除

pickup-run-show = 実行を表示
# $name is the pickup.
pickup-run-title = { $name } の最新の実行
pickup-run-started = 開始
pickup-run-left-out = 対象外
# A reason issues were left out; their identifiers follow it.
pickup-run-taken = すでにワークスペースがあります
pickup-run-over-limit = 上限超過
# $reason says why.
pickup-run-not-created = ワークスペースが作成されませんでした：{ $reason }
pickup-run-interrupted = 開始前に停止されました
# After the first identifiers of a long list.
pickup-run-more = ほか { $count } 件
pickup-run-more-left-out = { $count ->
       *[other] さらに { $count } 件の課題が対象外になりました。
    }
pickup-run-none-ready = 準備ができた課題はありませんでした。
pickup-run-archive-check = 完了したワークスペースをアーカイブできるか確認しました。新しい課題は次の間隔を待ちます。
pickup-run-looking = 準備ができた課題を検索中…
# After an issue whose agent never started. $reason says why.
pickup-run-not-started = エージェントが起動しませんでした：{ $reason }
pickup-run-starting = エージェントを起動中…
# Where an issue's Workspace name would be once it is gone.
pickup-run-gone = ワークスペースは削除されました
pickup-run-archived = { $workspace }（アーカイブ済み）
pickup-run-not-connected = その場所で { $tracker } にサインインしていません。
pickup-run-truncated = { $tracker } には1回の実行で読み込む数を超える課題があります。
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-run-unread = { $tracker } を読み込めませんでした。
# $tool is gh or glab.
pickup-run-unread-missing = { $tracker } を読み込めませんでした：{ $tool } がインストールされていません。
pickup-run-unread-signed-out = { $tracker } を読み込めませんでした：{ $tool } にサインインしていません。
pickup-run-unread-limited = { $tracker } を読み込めませんでした：リクエストが制限されています。