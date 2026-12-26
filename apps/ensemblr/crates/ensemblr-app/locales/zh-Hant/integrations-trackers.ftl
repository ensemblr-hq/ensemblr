## Builder C's words (ADR 0115): the Backlog's and the Workspaces from issues' codes, the Board's issue cards and toolbar, and the new Workspace dialog's Issues tab.

# What `failure` says. Case: no-linked-issue.
integrations-trackers-failure-no-linked-issue = 此工作區並非從議題建立。
# What `failure` says. Case: issue-not-taken.
integrations-trackers-failure-issue-not-taken = 此議題不屬於該儲存庫。請選擇其他儲存庫，或在設定 › { settings-rows-repository } › { settings-pane-issues } 中新增此議題所屬的團隊或專案。
integrations-trackers-failure-issue-links-unreadable = 無法讀取在設定 › { settings-rows-repository } › { settings-pane-issues } 中為此儲存庫所做的選擇。它不會接收任何議題，也無法在此裝置上變更。
# A change under Repository → Issues was refused, because it would have copied a list the settings file has a mistake in. $key is where, such as linear.projects.
integrations-trackers-failure-issue-links-file-unread = 未做任何變更：無法讀取 .ensemblr/settings.toml 中的 { $key }。請在檔案中更正後重試。
# The same for a settings file that doesn't parse at all.
integrations-trackers-failure-issue-links-file-unparseable = 未做任何變更：無法讀取 .ensemblr/settings.toml。請更正該檔案後重試。
# What `notice` says.
integrations-trackers-notice-team-key-ambiguous = { $organizations } 都使用團隊代號 { $key }。請在設定 › { settings-rows-repository } › { settings-pane-issues } 中選擇你要的團隊。
# The toast after a dismissal.
integrations-trackers-dismissed = 已從此電腦的待處理欄隱藏議題。
# The source facet's choices. Case: all.
integrations-trackers-source-all = 所有議題
# The source facet's choices. Case: linear.
# Same as English.
integrations-trackers-source-linear = Linear
# The source facet's choices. Case: github.
# Same as English.
integrations-trackers-source-github = GitHub
# The source facet's choices. Case: gitlab.
# Same as English.
integrations-trackers-source-gitlab = GitLab
# The sort's choices. Case: priority.
integrations-trackers-sort-priority = 優先順序
# The sort's choices. Case: updated.
integrations-trackers-sort-updated = 最後更新
# The Assignee filter with nobody chosen.
integrations-trackers-anyone = 任何人
# The Assignee filter's signed-in user.
integrations-trackers-me = 我
# The Assignee filter's nobody.
integrations-trackers-unassigned = 未指派
# The Assignee menu's heading over the people.
integrations-trackers-assignee = 受指派人
# The issue view menu's heading over its sources.
integrations-trackers-source = 來源
# The issue view menu's heading over its sorts.
integrations-trackers-sort-by = 排序方式
# Refresh, the toolbar's.
integrations-trackers-refresh = 重新整理議題
# The toolbar's Refresh tooltip with when the issues were last refreshed. $stamp says it.
integrations-trackers-refresh-stamped = 重新整理議題 · { $stamp }
# The stamp before the sources answered once.
integrations-trackers-never-updated = 尚未更新
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-stale = 上次擷取於 { $ago }
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-fresh = 更新於 { $ago }
# One banner: the sources folded, and why they couldn't be read.
integrations-trackers-banner-sources = { $count } 個來源
# One banner: the sources folded, and why they couldn't be read. Case: forge-missing. $forge is github or gitlab; gh and glab are the forges' command-line tools and stay as written.
integrations-trackers-banner-forge-missing = { $forge ->
    [gitlab] 無法讀取{ $what }：尚未安裝 glab。顯示上次擷取的議題。
   *[other] 無法讀取{ $what }：尚未安裝 gh。顯示上次擷取的議題。
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-not-authenticated. $forge is github or gitlab.
integrations-trackers-banner-forge-not-authenticated = { $forge ->
    [gitlab] 無法讀取{ $what }：glab 尚未登入。顯示上次擷取的議題。
   *[other] 無法讀取{ $what }：gh 尚未登入。顯示上次擷取的議題。
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-rate-limited. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-banner-forge-rate-limited = { $forge ->
    [gitlab] 無法讀取{ $what }：GitLab 正在限制請求。請稍後再試。目前顯示上次擷取的議題。
   *[other] 無法讀取{ $what }：GitHub 正在限制請求。請稍後再試。目前顯示上次擷取的議題。
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-failed. $forge is github or gitlab.
integrations-trackers-banner-forge-failed = { $forge ->
    [gitlab] 無法讀取{ $what }：glab 執行失敗。請查看其記錄。目前顯示上次擷取的議題。
   *[other] 無法讀取{ $what }：gh 執行失敗。請查看其記錄。目前顯示上次擷取的議題。
}
# One banner: the sources folded, and why they couldn't be read. Case: linear.
integrations-trackers-banner-linear = 無法讀取{ $what }：Linear 未回應。顯示上次擷取的議題。
# A priority's name, Linear's scale.
integrations-trackers-priority-urgent = 緊急
# A priority's name, Linear's scale.
integrations-trackers-priority-high = 高
# A priority's name, Linear's scale.
integrations-trackers-priority-medium = 中
# A priority's name, Linear's scale.
integrations-trackers-priority-low = 低
# A priority's name, Linear's scale.
integrations-trackers-priority-no-priority = 未設定優先順序
# The empty Backlog when no tracker is connected.
integrations-trackers-no-trackers = 尚無議題。請在設定中連線至 Linear 或 Kaneo 帳號，或新增 GitHub 或 GitLab 儲存庫。
# Where a card's issue comes from: its tracker, then its Linear project, else its team's key, or its GitHub repository's name, short enough to stay whole on a narrow card.
# Same as English.
integrations-trackers-origin = { $tracker } · { $place }
# The card menu's.
integrations-trackers-open-in-linear = 在 Linear 開啟
# The card menu's. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-open-in-forge = { $forge ->
    [gitlab] 在 GitLab 開啟
   *[other] 在 GitHub 開啟
}
# The card menu's.
integrations-trackers-create-workspace = 從議題建立工作區…
# The card menu's.
integrations-trackers-dismiss = 從待處理欄隱藏
# How to start work on a Board issue.
integrations-trackers-issue-card-tip = 按兩下卡片，或將其拖到「{ board-column-in-progress }」，即可建立工作區。
# A card waiting for its Workspace.
integrations-trackers-creating = 正在建立工作區…
# The repository choice's title.
integrations-trackers-choose-repository = 這個議題屬於哪個儲存庫？
# The Issues dialog's title.
integrations-trackers-picker-title = 從議題建立工作區
# Its repository picker's label.
# Its button.
integrations-trackers-picker-create = 建立工作區
# Its cancel button.
integrations-trackers-picker-cancel = 取消
# Its list with nothing in it.
integrations-trackers-picker-empty = 此儲存庫沒有待開始的事項。
# Its list when the search matches nothing.
integrations-trackers-picker-no-match = 此儲存庫沒有符合條件的待開始事項。
# Its list with no Project yet.
integrations-trackers-picker-no-project = 請先開啟專案。
# Why no Workspace was made on another Machine. $machine is its name.
integrations-trackers-issue-not-signed-in = 「{ $machine }」未登入此議題所屬的帳號，因此未在那裡建立 Workspace。請在那裡登入後再試一次。
# How many issues the picker lists.
integrations-trackers-picker-count = { $count } 個議題

# The chip of a linked issue from a tracker the app has no name for; keep it short.
integrations-trackers-linked-issue-label = 議題

# Same as English.
integrations-trackers-source-kaneo = Kaneo
integrations-trackers-open-in-kaneo = 在 Kaneo 中開啟
integrations-trackers-kaneo-column = 欄
integrations-trackers-kaneo-labels = 標籤

integrations-trackers-kaneo-due = 截止日期
integrations-trackers-kaneo-no-due = 無截止日期
