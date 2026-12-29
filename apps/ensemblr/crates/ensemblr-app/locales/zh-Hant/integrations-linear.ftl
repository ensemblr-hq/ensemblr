## Linear's view, account and failure words.

# What `failure` says. Case: linear-client-id-missing.
integrations-linear-failure-linear-client-id-missing = 此組建未設定 Linear 應用程式。
# What `failure` says. Case: linear-not-connected.
integrations-linear-failure-linear-not-connected = 連線至 Linear 後即可查看議題。
# What `failure` says. Case: linear-reconnect-required.
integrations-linear-failure-linear-reconnect-required = 請重新登入此 Linear 帳號。
# What `failure` says. Case: linear-ambiguous-account.
integrations-linear-failure-linear-ambiguous-account = 有多個組織包含該議題，請選擇一個組織。
# What `failure` says.
integrations-linear-failure-linear-not-found = Linear 中找不到議題 { $issue }。
# What `failure` says. Case: linear-rate-limited.
integrations-linear-failure-linear-rate-limited = Linear 正在限制要求頻率。請稍後重試。
# What `failure` says. Case: linear-permission-denied.
integrations-linear-failure-linear-permission-denied = Linear 拒絕這項變更。
# What `failure` says. Case: linear-unreachable.
integrations-linear-failure-linear-unreachable = 無法連線至 Linear。
# What `failure` says. Case: linear-sign-in-timed-out.
integrations-linear-failure-linear-sign-in-timed-out = Linear 登入逾時。
# What `failure` says. Case: linear-sign-in-denied.
integrations-linear-failure-linear-sign-in-denied = Linear 登入遭拒。
# What `failure` says. Case: linear-sign-in-canceled.
integrations-linear-failure-linear-sign-in-canceled = Linear 登入已取消。
# What `failure` says. Case: linear-sign-in-ports-busy.
integrations-linear-failure-linear-sign-in-ports-busy = 沒有可用於 Linear 登入的本機回呼連接埠。
# What `failure` says. Case: linear-asset-host-refused.
integrations-linear-failure-linear-asset-host-refused = 該圖片並非來自 Linear 的上傳主機。
# Why an organization's issues didn't load, as the clause after its name. Case: reconnect-required.
integrations-linear-why-reconnect-required = 請在設定中重新登入
# Why an organization's issues didn't load, as the clause after its name. Case: rate-limited.
integrations-linear-why-rate-limited = Linear 正在限制要求頻率
# Why an organization's issues didn't load, as the clause after its name. Case: permission-denied.
integrations-linear-why-permission-denied = Linear 拒絕存取
# Why an organization's issues didn't load, as the clause after its name. Case: unreachable.
integrations-linear-why-unreachable = 無法連線至 Linear
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
integrations-linear-narrowed-account = { $organization }（{ $why }）
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
integrations-linear-narrowed = 無法從 { $who } 載入新議題。目前顯示先前載入的議題。
# Loads the list again after some organizations failed.
integrations-linear-retry = 重試
# What `notice` says. Case: linear-narrowed.
integrations-linear-notice-linear-narrowed = 無法從所有組織載入新議題。目前顯示先前載入的議題。
# What `notice` says. Case: linear-revoke-failed.
integrations-linear-notice-linear-revoke-failed = 帳號已從本機移除，但 Linear 尚未確認撤銷授權。
# What `notice` says. Case: linear-close-out-skipped.
integrations-linear-notice-linear-close-out-skipped = 未變更已連結議題的狀態，因為此處未連線其所屬的組織。
# Issues.
integrations-linear-issues = 議題
# Reset filters.
integrations-linear-reset-filters = 重設篩選條件
# Refresh's tooltip: what it reloads.
integrations-linear-refresh = 重新載入議題
# The search box's placeholder: what it searches.
integrations-linear-search = 依標題或編號搜尋
# While Linear's search answers and the loaded issues hold no match.
integrations-linear-searching = 正在搜尋議題…
# The empty search's way out.
integrations-linear-clear-search = 清除搜尋
# The list's words when `query` matches no issue.
integrations-linear-no-match = 沒有符合「{ $query }」的議題。
# Connect.
integrations-linear-connect = 連線至 Linear
# Disconnect.
integrations-linear-disconnect = 中斷連線
# The question before a Linear organization is disconnected.
integrations-linear-disconnect-title = 要中斷與此 Linear 組織的連線嗎？
# What disconnecting removes.
integrations-linear-disconnect-body = 此電腦會移除該組織的權杖與快取議題。
# Reconnect.
integrations-linear-reconnect = 重新連線
# The open issue's Edit, beside its title.
integrations-linear-edit-issue = 編輯議題
# The open issue's way to its page on Linear, beside Edit.
integrations-linear-open-in-linear = 在 Linear 中開啟
# Loading.
integrations-linear-loading = 正在載入議題…
# Empty.
integrations-linear-empty = 沒有符合篩選條件的議題。
# Above the open issue when it replaces the list in a narrow window.
integrations-linear-back = 返回議題
# Pick.
integrations-linear-pick = 選取議題即可查看詳細資料。
# Comments.
integrations-linear-comments = 留言
# Description.
integrations-linear-description = 說明
# Priority.
integrations-linear-priority = 優先順序
# Accounts.
# Same as English.
integrations-linear-accounts = Linear
# Accounts line.
integrations-linear-accounts-line = 已連線的組織。在 { settings-rows-repository } › { settings-pane-issues } 中選擇哪些議題屬於某個儲存庫。
# The connect row's name while no account is listed.
integrations-linear-not-connected = 尚未連線至任何 Linear 帳號
# All organizations.
integrations-linear-all-organizations = 所有組織
# Organization.
# All teams.
integrations-linear-all-teams = 所有團隊
# Team.
integrations-linear-team = 團隊
# Any assignee.
integrations-linear-any-assignee = 任何負責人
# Assigned to me.
integrations-linear-assigned-to-me = 指派給我
# Unassigned.
integrations-linear-unassigned = 未指派
# State.
integrations-linear-state = 狀態
# The state filter with none chosen.
integrations-linear-all-states = 所有狀態
# A workflow type's name, where Linear's own state name isn't known. Case: triage.
integrations-linear-state-triage = 待分類
# A workflow type's name, where Linear's own state name isn't known. Case: backlog.
integrations-linear-state-backlog = 待處理
# A workflow type's name, where Linear's own state name isn't known. Case: unstarted.
integrations-linear-state-unstarted = 尚未開始
# A workflow type's name, where Linear's own state name isn't known. Case: started.
integrations-linear-state-started = 進行中
# A workflow type's name, where Linear's own state name isn't known. Case: completed.
integrations-linear-state-completed = 已完成
# A workflow type's name, where Linear's own state name isn't known. Case: canceled.
integrations-linear-state-canceled = 已取消
# A workflow type's name, where Linear's own state name isn't known. Case: open.
integrations-linear-state-open = 未結案
# Assignee.
integrations-linear-assignee = 負責人
# No states.
integrations-linear-no-states = 尚無已知狀態
# Title.
integrations-linear-title = 標題
# Writes the title and the description, then leaves editing.
integrations-linear-save = 儲存
# Leaves editing, dropping what wasn't saved.
integrations-linear-cancel = 取消
# The issue window's label. Case: window.
integrations-linear-scope-window = 近期
# The issue window's label. Case: started.
integrations-linear-scope-started = 進行中
# The issue window's label. Case: unstarted.
integrations-linear-scope-unstarted = 尚未開始
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-urgent = 緊急
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-high = 高
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-medium = 中
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-low = 低
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-no-priority = 未設定優先順序
# An issue with no description.
integrations-linear-no-description = 尚無說明。
# No comments.
integrations-linear-no-comments = 尚無留言。
# An issue in no Linear project.
integrations-linear-no-project = 沒有 Linear 專案
# Why Connect Linear is off with no OAuth app.
integrations-linear-no-client-id = 此組建沒有可供登入的 Linear 應用程式。請將 Linear OAuth 應用程式的用戶端 ID 加入 config.json 的 app.linear.clientId。
# The Connect button while the sign-in starts.
integrations-linear-starting = 正在啟動…
# Why Connect Linear is off with no secret store.
integrations-linear-store-first = 請先在上方選擇機密資料儲存方式。
# An organization whose token lapsed.
integrations-linear-reconnect-required = 需要重新連線
# An account that signs in fine.
integrations-linear-connected = 已連線
# Stops a sign-in under way.
integrations-linear-cancel-sign-in = 取消登入
# An organization's line: who is signed in, and its state.
integrations-linear-signed-in-as = 已以 { $viewer } 身分登入 · { $state }
# An account row's line: who signed in, its state, and why Reconnect is off when it is.
integrations-linear-account-line-blocked = 已以 { $viewer } 身分登入 · { $state }。{ $why }
# The Settings row's title: Linear's Work on issue → Custom script opening an issue here.
integrations-linear-script-title = 從 Linear 處理議題
# The row's words while Linear's coding tools file is read.
integrations-linear-script-checking = 正在讀取 Linear 的編碼工具檔案…
# The row's words when Linear's file has no Work on issue command.
integrations-linear-script-missing = 設定 Linear 的 Work on issue → Custom script，就能在新的工作區中開啟議題，並把議題放進草稿。
# The row's words when Linear's file runs this install.
integrations-linear-script-ensemblr = 指令碼已安裝。
# The row's words when Linear's file runs an Ensemblr at another path.
integrations-linear-script-other-ensemblr = Linear 的 Custom script 執行的是位於 { $path } 的 Ensemblr。請更新，讓它執行目前這個。
# The row's words when Linear's file runs another program's command.
integrations-linear-script-other = Linear 的 Custom script 執行的是 { $path }。請取代它，以便在這裡開啟議題。
# The row's words when Linear's file can't be read as JSON.
integrations-linear-script-unreadable = 位於 { $path } 的 Linear 編碼工具檔案無法當成 JSON 讀取，因此 Ensemblr 不會更動它。請修復或刪除該檔案，然後重新開啟設定。
# The note that Custom script is also a switch in Linear's settings.
integrations-linear-script-turn-on = 請在 Linear 設定中啟用 Custom script。
# The link to Linear's coding tools settings.
integrations-linear-script-open-linear = 開啟 Linear 設定
# The row's button when Linear's file has no entry.
integrations-linear-script-set-up = 設定
# The row's button when the entry runs an Ensemblr at another path.
integrations-linear-script-update = 更新
# The row's button when the entry runs another command, and the confirmation's button.
integrations-linear-script-replace = 取代
# The row's button while the file is written.
integrations-linear-script-working = 正在寫入…
# The question before another command is replaced.
integrations-linear-script-replace-title = 取代 Linear 的 Custom script？
# What replacing copies first and what it keeps.
integrations-linear-script-replace-body = Linear 的 Custom script 執行的是 { $path }。Ensemblr 會先把 Linear 的檔案複製為 coding-tools.json.bak，再只取代 Work on issue 指令，檔案裡的其他內容保持不變。
# A toast: no connected organization has the issue Linear passed.
integrations-linear-script-refused-not-found = 已連線的 Linear 組織中沒有 { $identifier }。
# A toast: the issue is in more than one connected organization.
integrations-linear-script-refused-ambiguous = 已連線的多個 Linear 組織都有 { $identifier }。請在議題檢視中選擇議題所屬的組織，再點選「{ integrations-linear-new-workspace }」。
# A toast: no Project fits the issue.
integrations-linear-script-refused-no-project = 沒有專案適用於 { $identifier }。請在 Linear 中選擇接收該議題的專案資料夾，或在設定 › { settings-rows-repository } › { settings-pane-issues } 中新增該議題所屬的團隊或專案。
# A toast: several Projects fit the issue, named.
integrations-linear-script-refused-several-projects = { $identifier } 適用於多個專案：{ $projects }。請在 Linear 中選擇其中一個專案裡的資料夾。
# A toast: several Projects fit the issue.
integrations-linear-script-refused-several-projects-unnamed = { $identifier } 適用於多個專案。請在 Linear 中選擇其中一個專案裡的資料夾。
# A toast: Linear's coding tools file can't be read and was left alone.
integrations-linear-script-refused-unreadable = Ensemblr 無法讀取位於 { $path } 的 Linear 編碼工具檔案，已保持原樣。
# A toast: another program's command is in Linear's file and was left alone.
integrations-linear-script-refused-other-command = Linear 的 Custom script 執行的是 { $path }，因此 Ensemblr 保持原樣。請在設定 › 整合 › Linear 中取代它。

integrations-linear-open-integrations = 開啟整合設定
integrations-linear-new-workspace = 新增工作區
# The Issues view's button when a live Workspace already holds the issue.
integrations-linear-open-workspace = 開啟工作區
integrations-linear-apply-immediately = 變更立即生效
integrations-linear-open-in-view = 在議題檢視中開啟
integrations-linear-open-in-browser = 在瀏覽器中開啟
integrations-linear-another-organization = 其他組織
integrations-linear-waiting-for-organization = 請在瀏覽器中選擇 { $organization } 以重新連線。
integrations-issues-view-refused-project = 請在接收 { $identifier } 的專案中選擇工作區，再回到這裡重試。你可以在設定 › { settings-rows-repository } › { settings-pane-issues } 中選擇專案接收哪些議題。
integrations-issues-view-refused-several-projects = { $identifier } 適用於多個專案：{ $projects }。請在其中一個專案中選擇工作區，再回到這裡重試。

integrations-linear-waiting = 正在等待裝置群組

integrations-linear-waiting-line = Linear 拒絕了此登入，而群組中可能持有較新登入的一部裝置尚未回應。

integrations-linear-connect-again = 重新連線

integrations-linear-why-waiting = 正在等待裝置群組

integrations-linear-disconnect-body-fleet = 群組中的每部裝置都會移除該組織的權杖與快取議題。
integrations-linear-state-closed = 已結案
integrations-issues-all-repositories = 所有儲存庫
integrations-issues-all-containers = 所有團隊和儲存庫
integrations-issues-capped-one = { $repository } 只顯示最近更新的 100 個未結案議題。其餘的可用搜尋找到。
integrations-issues-capped-many = { $count ->
   *[other] 有 { $count } 個儲存庫只顯示最近更新的 100 個未結案議題。其餘的可用搜尋找到。
}
integrations-issues-read-only = 你無法變更此議題。
integrations-issues-picture = 圖片
integrations-issues-repositories = { $count ->
   *[other] { $count } 個儲存庫
}
integrations-issues-saving = 儲存中…
integrations-issues-stale = 連線已中斷，重新讀取此議題後才能變更。你輸入的內容會保留。
integrations-issues-replaced = 這個網址現在是另一個議題，因此無法在此開啟或變更原本的議題。
integrations-issues-switched = 開啟此議題後，帳號已切換。若要變更，請切換回原帳號，或重新開啟此議題。
integrations-issues-switched-editing = 開啟此議題後，帳號已切換。若要儲存草稿，請切換回原帳號；若要重新開始，請按「取消」。
integrations-issues-search-capped-one = { $repository } 的符合結果多於顯示的數量。請加入更多字詞以縮小搜尋範圍。
integrations-issues-search-capped-many = { $count ->
   *[other] 有 { $count } 個儲存庫的符合結果多於顯示的數量。請加入更多字詞以縮小搜尋範圍。
}
integrations-issues-conflict-title = 其他人修改了標題。你的草稿已保留，再次儲存會覆蓋對方的修改。
integrations-issues-conflict-description = 其他人修改了說明。你的草稿已保留，再次儲存會覆蓋對方的修改。
integrations-issues-conflict-both = 其他人修改了標題和說明。你的草稿已保留，再次儲存會覆蓋對方的修改。
integrations-issues-current-title = { $forge ->
    [gitlab] GitLab 上目前的標題
   *[other] GitHub 上目前的標題
}
integrations-issues-current-description = { $forge ->
    [gitlab] GitLab 上目前的說明
   *[other] GitHub 上目前的說明
}
integrations-issues-dropped = { $field ->
    [title] 新標題未被接受。
    [description] 新說明未被接受。
    [state] 狀態變更未被接受。
   *[assignee] 負責人變更未被接受。
}
integrations-issues-failure-unknown-repository = 此議題不在這裡任何專案的儲存庫中。
integrations-issues-failure-not-found = 此議題已不存在。
integrations-issues-failure-not-an-issue = 這不是議題。
integrations-issues-failure-denied = 你沒有權限變更此議題。
integrations-issues-failure-sign-in-changed = 開啟此議題後，帳號已切換。
integrations-issues-failure-unread-missing = { $forge ->
    [gitlab] 尚未安裝 glab。
   *[other] 尚未安裝 gh。
}
integrations-issues-failure-unread-signed-out = { $forge ->
    [gitlab] glab 尚未登入。
   *[other] gh 尚未登入。
}
integrations-issues-failure-unread-limited = { $forge ->
    [gitlab] GitLab 正在限制請求。請稍後再試。
   *[other] GitHub 正在限制請求。請稍後再試。
}
integrations-issues-failure-unread-failed = { $forge ->
    [gitlab] glab 執行失敗，原因請見其記錄。
   *[other] gh 執行失敗，原因請見其記錄。
}
