## Builder C's words (ADR 0115): the Backlog's and the Workspaces from issues' codes, the Board's issue cards and toolbar, and the new Workspace dialog's Issues tab.

# What `failure` says. Case: no-linked-issue.
integrations-trackers-failure-no-linked-issue = このワークスペースは課題から作成されたものではありません。
# What `failure` says. Case: issue-not-taken.
integrations-trackers-failure-issue-not-taken = この課題はそのリポジトリに属していません。別のリポジトリを選ぶか、設定 › { settings-rows-repository } › { settings-pane-issues } で課題のチームかプロジェクトを追加してください。
integrations-trackers-failure-issue-links-unreadable = 設定 › { settings-rows-repository } › { settings-pane-issues } でこのリポジトリ用に選んだ内容を読み取れません。課題は受け付けられず、このマシンでは変更もできません。
# A change under Repository → Issues was refused, because it would have copied a list the settings file has a mistake in. $key is where, such as linear.projects.
integrations-trackers-failure-issue-links-file-unread = 何も変更されていません。.ensemblr/settings.toml の { $key } を読み取れません。ファイルを修正してから、もう一度お試しください。
# The same for a settings file that doesn't parse at all.
integrations-trackers-failure-issue-links-file-unparseable = 何も変更されていません。.ensemblr/settings.toml を読み取れません。ファイルを修正してから、もう一度お試しください。
# What `notice` says.
integrations-trackers-notice-team-key-ambiguous = チームキー { $key } は { $organizations } で使われています。設定 › { settings-rows-repository } › { settings-pane-issues } で目的のチームを選んでください。
# The toast after a dismissal.
integrations-trackers-dismissed = このコンピューターのバックログから課題を非表示にしました。
# The source facet's choices. Case: all.
integrations-trackers-source-all = すべての課題
# The source facet's choices. Case: linear.
# Same as English.
integrations-trackers-source-linear = Linear
# The source facet's choices. Case: github.
# Same as English.
integrations-trackers-source-github = GitHub
# The sort's choices. Case: priority.
integrations-trackers-sort-priority = 優先度
# The sort's choices. Case: updated.
integrations-trackers-sort-updated = 最終更新
# The Assignee filter with nobody chosen.
integrations-trackers-anyone = すべての担当者
# The Assignee filter's signed-in user.
integrations-trackers-me = 自分
# The Assignee filter's nobody.
integrations-trackers-unassigned = 未割り当て
# The Assignee menu's heading over the people.
integrations-trackers-assignee = 担当者
# The issue view menu's heading over its sources.
integrations-trackers-source = ソース
# The issue view menu's heading over its sorts.
integrations-trackers-sort-by = 並べ替え
# Refresh, the toolbar's.
integrations-trackers-refresh = 課題を再読み込み
# The toolbar's Refresh tooltip with when the issues were last refreshed. $stamp says it.
integrations-trackers-refresh-stamped = 課題を再読み込み（{ $stamp }）

# The stamp before the sources answered once.
integrations-trackers-never-updated = まだ更新されていません
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-stale = 最終取得：{ $ago }
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-fresh = 更新：{ $ago }
# One banner: the sources folded, and why they couldn't be read.
integrations-trackers-banner-sources = { $count }個のソース
# One banner: the sources folded, and why they couldn't be read. Case: linear.
integrations-trackers-banner-linear = { $what }を読み取れませんでした。Linear が応答しませんでした。最後に取得した課題を表示しています。
# A priority's name, Linear's scale.
integrations-trackers-priority-urgent = 緊急
# A priority's name, Linear's scale.
integrations-trackers-priority-high = 高
# A priority's name, Linear's scale.
integrations-trackers-priority-medium = 中
# A priority's name, Linear's scale.
integrations-trackers-priority-low = 低
# A priority's name, Linear's scale.
integrations-trackers-priority-no-priority = 優先度なし
# The empty Backlog when no tracker is connected.
integrations-trackers-no-trackers = 課題はまだありません。設定で Linear または Kaneo のアカウントを接続するか、GitHub または GitLab のリポジトリを追加してください。
# Where a card's issue comes from: its tracker, then its Linear project, else its team's key, or its GitHub repository's name, short enough to stay whole on a narrow card.
integrations-trackers-origin = { $tracker } · { $place }
# The card menu's.
integrations-trackers-open-in-linear = Linear で開く
# The card menu's.
integrations-trackers-create-workspace = 課題からワークスペースを作成…
# The card menu's.
integrations-trackers-dismiss = バックログから除外
# How to start work on a Board issue.
integrations-trackers-issue-card-tip = ダブルクリックするか「{ board-column-in-progress }」にドラッグして、ワークスペースを作成します。
# A card waiting for its Workspace.
integrations-trackers-creating = ワークスペースを作成中…
# The repository choice's title.
integrations-trackers-choose-repository = どのリポジトリ用ですか？
# The Issues dialog's title.
integrations-trackers-picker-title = 課題から新規ワークスペース
# Its repository picker's label.
# Its button.
integrations-trackers-picker-create = ワークスペースを作成
# Its cancel button.
integrations-trackers-picker-cancel = キャンセル
# Its list with nothing in it.
integrations-trackers-picker-empty = このリポジトリに未着手の課題はありません。
# Its list when the search matches nothing.
integrations-trackers-picker-no-match = このリポジトリに条件に一致する未着手の課題はありません。
# Its list with no Project yet.
integrations-trackers-picker-no-project = 先にプロジェクトを開いてください。
# Why no Workspace was made on another Machine. $machine is its name.
integrations-trackers-issue-not-signed-in = 「{ $machine }」はこの課題のアカウントにサインインしていないため、Workspaceは作成されませんでした。そちらでサインインしてから、もう一度お試しください。
# How many issues the picker lists.
integrations-trackers-picker-count = { $count ->
       *[other] { $count }件の課題
    }

# The chip of a linked issue from a tracker the app has no name for; keep it short.
integrations-trackers-linked-issue-label = 課題

# The source facet's choices. Case: gitlab.
# Same as English.
integrations-trackers-source-gitlab = GitLab

# One banner: the sources folded, and why they couldn't be read. Case: forge-missing. $forge is github or gitlab; gh and glab are the forges' command-line tools and stay as written.
integrations-trackers-banner-forge-missing = { $forge ->
    [gitlab] { $what }を読み取れませんでした。glab がインストールされていません。最後に取得した課題を表示しています。
   *[other] { $what }を読み取れませんでした。gh がインストールされていません。最後に取得した課題を表示しています。
}

# One banner: the sources folded, and why they couldn't be read. Case: forge-not-authenticated. $forge is github or gitlab.
integrations-trackers-banner-forge-not-authenticated = { $forge ->
    [gitlab] { $what }を読み取れませんでした。glab にサインインしていません。最後に取得した課題を表示しています。
   *[other] { $what }を読み取れませんでした。gh にサインインしていません。最後に取得した課題を表示しています。
}

# One banner: the sources folded, and why they couldn't be read. Case: forge-rate-limited. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-banner-forge-rate-limited = { $forge ->
    [gitlab] { $what }を読み取れませんでした。GitLab がリクエストを制限しています。しばらくしてからもう一度お試しください。最後に取得した課題を表示しています。
   *[other] { $what }を読み取れませんでした。GitHub がリクエストを制限しています。しばらくしてからもう一度お試しください。最後に取得した課題を表示しています。
}

# One banner: the sources folded, and why they couldn't be read. Case: forge-failed. $forge is github or gitlab.
integrations-trackers-banner-forge-failed = { $forge ->
    [gitlab] { $what }を読み取れませんでした。glab が失敗しました。理由はログに記録されています。最後に取得した課題を表示しています。
   *[other] { $what }を読み取れませんでした。gh が失敗しました。理由はログに記録されています。最後に取得した課題を表示しています。
}

# The card menu's. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-open-in-forge = { $forge ->
    [gitlab] GitLab で開く
   *[other] GitHub で開く
}

# Same as English.
integrations-trackers-source-kaneo = Kaneo
integrations-trackers-open-in-kaneo = Kaneo で開く
integrations-trackers-kaneo-column = 列
integrations-trackers-kaneo-labels = ラベル

integrations-trackers-kaneo-due = 期限
integrations-trackers-kaneo-no-due = 期限なし
