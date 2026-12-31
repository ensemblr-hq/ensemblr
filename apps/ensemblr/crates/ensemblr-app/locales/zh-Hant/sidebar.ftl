## The sidebar's words: the nav, the rows' accessible names, the footer's health phrases, and the dialogs its rows open (phase 7, Builder B).

# The raised button at the top, and its menu's other two ways to add a Project (Open project… is [`OPEN_PROJECT`]).
sidebar-new-project = 新增專案
# Open repository: clones from GitHub, GitLab or any git address.
sidebar-open-hosted-project = 開啟儲存庫…
# Quick start.
sidebar-quick-start = 快速開始…
# The search button's tooltip.
sidebar-search = 搜尋專案和工作區
# The filter field's placeholder.
sidebar-filter-placeholder = 篩選專案和工作區
# The nav's rows.
sidebar-board = 看板
# History.
sidebar-history = 歷史記錄
# The Issues view, while a tracker account is connected.
# Same as English.
sidebar-issues = 議題
# Needs you.
sidebar-needs-you = 需要你處理
# The pinned group's header.
sidebar-pinned = 已釘選
# The Projects' header, below the pinned group.
sidebar-projects = 專案
# A Project header's + button's tooltip, naming the Project it adds to.
sidebar-new-in = 在 { $project } 新增工作區
# A row's menu button.
sidebar-row-menu = 更多
# The empty sidebar.
sidebar-no-projects = 尚無專案。
# Its action.
sidebar-open-project = 開啟專案
# New project's menu item that opens a folder.
sidebar-open-project-item = 開啟專案…
# The folder picker's button.
sidebar-open-project-prompt = 開啟
# A filter that matches nothing.
sidebar-no-matches = 沒有符合的專案或工作區。
# The footer's help button.
sidebar-shortcuts = 鍵盤快速鍵
# The rename dialog.
sidebar-rename-title = 重新命名工作區
# Its button.
sidebar-rename = 重新命名
# Its note: what follows the name.
sidebar-rename-note = 如果分支由此工作區建立，也會一併重新命名。
# The archive dialog's title.
sidebar-archive-title = 要封存 { $name } 嗎？
# Its body.
sidebar-archive-body = 工作樹會移除，工作成果會保留在歷史記錄中，供你還原。Git 忽略的檔案會被刪除，但 .context 和「要複製的檔案」涵蓋的檔案除外。
# Its button.
sidebar-archive = 封存
# The delete dialog's title.
sidebar-delete-title = 要刪除 { $name } 嗎？
# Its body.
sidebar-delete-body = 封存的工作成果、工作樹及工作區建立的分支都將永久刪除。
# Its button.
sidebar-delete = 刪除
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
sidebar-harness-fake = 測試代理程式
# What a mark says to a screen reader and in its tooltip. Case: idle.
sidebar-mark-name-idle = 閒置
# What a mark says to a screen reader and in its tooltip. Case: working.
sidebar-mark-name-working = 作業中
# What a mark says to a screen reader and in its tooltip. Case: needs-approval.
sidebar-mark-name-needs-approval = 需要你核准
# What a mark says to a screen reader and in its tooltip. Case: needs-answer.
sidebar-mark-name-needs-answer = 需要你回答問題
# What a mark says to a screen reader and in its tooltip. Case: needs-password.
sidebar-mark-name-needs-password = 需要你輸入密碼
# What a mark says to a screen reader and in its tooltip. Case: needs-review.
sidebar-mark-name-needs-review = 需要你審查計畫
# What a mark says to a screen reader and in its tooltip. Case: needs-notification.
sidebar-mark-name-needs-notification = 需要你查看代理留下的訊息
# What a mark says to a screen reader and in its tooltip. Case: finished.
sidebar-mark-name-finished = 已完成，未讀
# A Workspace mark's tooltip for a failed Session: its `session`'s name ahead of what `said` says.
sidebar-session-failed = { $session }：{ $said }
# Where a Workspace's branch and pull request stand, in words. $forge is `github`, `gitlab` or `other`: a merge request on GitLab, a pull request elsewhere. $number is its number.
sidebar-git-name-number = { $forge ->
    [gitlab] 合併請求 !{ $number }
   *[other] 拉取請求 #{ $number }
}
# What a Workspace's pull request is called before its number is known. $forge is `github`, `gitlab` or `other`.
sidebar-git-name-pull-request = { $forge ->
    [gitlab] 合併請求
   *[other] 拉取請求
}
# Where a Workspace's branch and pull request stand, in words. Case: branch. $forge is `github`, `gitlab` or `other`.
sidebar-git-name-branch = { $forge ->
    [gitlab] 尚無合併請求
   *[other] 尚無拉取請求
}
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-draft = { $pr } · 草稿
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-open = { $pr } 開啟中
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-checking = { $pr } 開啟中 · 檢查執行中
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-failing = { $pr } 開啟中 · 檢查失敗
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-conflicting = { $pr } 開啟中 · 與基底分支衝突
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-ready = { $pr } 開啟中 · 可合併
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-merged = { $pr } 已合併
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-closed = { $pr } 已關閉
# Where a Workspace's branch and pull request stand, in words. Case: done.
sidebar-git-name-done = 已封存
# The footer's phrase and each popover line's. Case: ready.
sidebar-health-ready = 已就緒
# The footer's phrase and each popover line's. Case: checking.
sidebar-health-checking = 正在檢查代理程式
# The footer's phrase and each popover line's. Case: connecting.
sidebar-health-connecting = 正在連線
# The footer's phrase and each popover line's. Case: unreachable.
sidebar-health-unreachable = 背景服務程式未執行
# The footer's phrase and each popover line's. Case: incompatible.
sidebar-health-incompatible = 需要重新啟動背景服務程式
# The footer's phrase and each popover line's. Case: no-agent.
sidebar-health-no-agent = 尚未安裝代理程式
# The footer's phrase and each popover line's.
sidebar-health-setup = { $setup } 需要修正
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-installed = { $harness } 尚未安裝
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-executable = { $harness } 無法執行
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-version-unreadable = { $harness } 未回報版本
# The footer's phrase: the Harness is older than Ensemblr can run. harness: its name.
sidebar-health-harness-too-old = { $harness } 版本過舊
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-signed-in = { $harness } 尚未登入
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-no-models = { $harness } 沒有可用的模型
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-timed-out = { $harness } 未回應
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-models-unreadable = 無法讀取 { $harness } 的模型
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-installed = 未安裝
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-executable = 無法執行
# A popover line's state for a Harness with a problem.
sidebar-line-state-version-unreadable = 未回報版本
# A Harness's state beside its name: older than Ensemblr can run.
sidebar-line-state-too-old = 版本過舊
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-signed-in = 未登入
# A popover line's state for a Harness with a problem.
sidebar-line-state-no-models = 沒有可用的模型
# A popover line's state for a Harness with a problem.
sidebar-line-state-timed-out = 未回應
# A popover line's state for a Harness with a problem.
sidebar-line-state-models-unreadable = 無法讀取模型
# What a popover line is about. Case: daemon.
sidebar-line-daemon = 背景服務程式
# A popover line's state, after its subject. Case: ready.
sidebar-line-state-ready = 已就緒
# A popover line's state, after its subject. Case: checking.
sidebar-line-state-checking = 正在檢查
# A popover line's state, after its subject. Case: connecting.
sidebar-line-state-connecting = 正在連線
# A popover line's state, after its subject. Case: unreachable.
sidebar-line-state-unreachable = 未執行
# A popover line's state, after its subject. Case: incompatible.
sidebar-line-state-incompatible = 其他版本
# A popover line's state, after its subject. Case: no-agent.
sidebar-line-state-no-agent = 尚未安裝
# A popover line's state, after its subject. Case: setup.
sidebar-line-state-setup = 需要修正
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script-port = { $script } 在 :{ $port } 執行
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script = { $script } 執行中
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-shell = { $command } 在 { $shell } 中執行
