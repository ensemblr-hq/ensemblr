## Phase 10's words (Builder C): its commands' labels, its submenus, why a.

# File's submenu of pull request actions.
review-menu-pull-request = 拉取請求或合併請求

# File's submenu of Changes actions.
review-menu-changes = 變更

# Mark Viewed's item on a file already viewed.
review-mark-not-viewed = 標記為未檢視

# Keep Preview Tab Open's item in a row's menu, which opens that row.
review-keep-open = 保持開啟

# The command that signs GitHub's CLI in, shown in the command chip wherever
# gh isn't signed in.
# Same as English.
review-gh-sign-in = gh auth login
# The command that signs GitLab's CLI in to a host, shown in the command chip
# wherever glab isn't signed in. $host is the GitLab host, such as gitlab.com.
# Same as English.
review-glab-sign-in = glab auth login --hostname { $host }
# The command that signs GitLab's CLI in when the host isn't known.
# Same as English.
review-glab-sign-in-any = glab auth login

# The menu item that runs the search files command.
review-label-search-files = 前往檔案…

# The menu item that runs the keep preview tab open command.
review-label-keep-preview-tab-open = 保持預覽分頁開啟

# The menu item that runs the push branch command.
review-label-push-branch = 推送分支

# The menu item that runs the commit and push command.
review-label-commit-and-push = 提交並推送

# The menu item that runs the create or update pr command.
review-label-create-or-update-pr = 建立或更新拉取請求或合併請求…

# The menu item that runs the create draft pr command.
review-label-create-draft-pr = 建立拉取請求或合併請求草稿…

# The menu item that runs the create pr manually command. It is in the app's
# menus, where no Project is chosen, so it names no forge.
review-label-create-pr-manually = 在代管平台建立拉取請求或合併請求

# The menu item that runs the mark pr ready command.
review-label-mark-pr-ready = 標記為可供審查

# The menu item that runs the merge pr command.
review-label-merge-pr = 合併…

# The menu item that runs the resolve conflicts command.
review-label-resolve-conflicts = 解決衝突

# The menu item that runs the fix errors command.
review-label-fix-errors = 修正失敗的檢查

# The menu item that runs the review changes command.
review-label-review-changes = 審查變更

# The menu item that runs the refresh checks command.
review-label-refresh-checks = 重新整理檢查

# The menu item that runs the discard all uncommitted command.
review-label-discard-all-uncommitted = 捨棄所有未提交的變更…

# The menu item that runs the add all comments to chat command.
review-label-add-all-comments-to-chat = 將所有留言加入聊天

# The menu item that runs the show agents command.
review-label-show-agents = 代理程式

# The menu item that runs the show all files command.
review-label-show-all-files = 所有檔案

# The menu item that runs the show changes command.
review-label-show-changes = 變更

# The menu item that runs the show checks command.
review-label-show-checks = 檢查

# The menu item that runs the show uncommitted command.
review-label-show-uncommitted = 未提交的變更

# The menu item that runs the toggle split command.
review-label-toggle-split = 並排顯示差異

# The menu item that runs the toggle wrap command.
review-label-toggle-wrap = 自動換行

# The menu item that runs the toggle hidden chars command.
review-label-toggle-hidden-chars = 顯示隱藏字元

# The menu item that runs the toggle file mode command.
review-label-toggle-file-mode = 顯示完整檔案

# The menu item that runs the toggle markdown source command.
review-label-toggle-markdown-source = 顯示 Markdown 原始碼

# The menu item that runs the toggle viewed command.
review-label-toggle-viewed = 標記為已檢視

# The menu item that runs the next change command.
review-label-next-change = 下一處變更

# The menu item that runs the previous change command.
review-label-previous-change = 上一處變更
review-label-next-file = 下一個已變更檔案
review-label-previous-file = 上一個已變更檔案

# The menu item that runs the add comment command.
review-label-add-comment = 新增留言

# The menu item that runs the submit comment command.
review-label-submit-comment = 發表留言

# The menu item that runs the open diff command.
review-label-open-diff = 開啟差異

# The menu item that runs the open file command.
review-label-open-file = 開啟檔案

# The menu item that runs the attach to chat command.
review-label-attach-to-chat = 附加至聊天

# The menu item that runs the attach diff to chat command.
review-label-attach-diff-to-chat = 將差異附加至聊天

# The menu item that runs the discard file command.
review-label-discard-file = 捨棄變更…

# The menu item that runs the copy path command.
review-label-copy-path = 複製路徑

# The menu item that runs the add comment to chat command.
review-label-add-comment-to-chat = 加入聊天

# The menu item that runs the resolve comment command.
review-label-resolve-comment = 解決

# The menu item that runs the reply to comment command.
review-label-reply-to-comment = 回覆

# The menu item that runs the delete comment command.
review-label-delete-comment = 刪除留言
# The menu item that runs the open on forge command. It is in the app's menus,
# where no Project is chosen, so it names no forge.
review-label-open-on-forge = 在代管平台開啟

# Why a review command is disabled: the branch has no pull request.
review-reason-no-pull-request = 此分支尚無拉取請求或合併請求。

# Why a review command is disabled: the branch already has an open pull request.
review-reason-pull-request-open = 此分支已有開啟中的拉取請求或合併請求。

# Why a review command is disabled: the pull request isn't a draft.
review-reason-not-draft = 此拉取請求或合併請求不是草稿。

# Why a review command is disabled: the pull request is a draft.
review-reason-draft = 此拉取請求或合併請求是草稿。請先標記為可供審查。

# Why a review command is disabled: the pull request is merged or closed.
review-reason-not-open = 此拉取請求或合併請求已合併或關閉。

# Why a review command is disabled: no check is failing.
review-reason-no-failing-checks = 沒有失敗的檢查。

# Why a review command is disabled: the Workspace has no changes.
review-reason-no-changes = 此工作區沒有變更。

# A file's size under 1 KB. $value is the number of bytes.
# Same as English.
review-size-bytes = { $value } B

# A file's size in kilobytes. $value is a number with one decimal.
# Same as English.
review-size-kilobytes = { $value } KB

# A file's size in megabytes. $value is a number with one decimal.
# Same as English.
review-size-megabytes = { $value } MB

# How long ago something happened: under a minute.
review-ago-just-now = 剛剛

# How long ago something happened, in minutes. Keep it short.
review-ago-minutes = { $count } 分鐘前

# How long ago something happened, in hours. Keep it short.
review-ago-hours = { $count } 小時前

# How long ago something happened: between one and two days.
review-ago-yesterday = 昨天

# How long ago something happened, in days.
review-ago-days = { $count } 天前

# A toast: a path was refused. $why is the reason, one of the review-path-* messages.
review-failure-invalid-path = 無法使用該路徑：{ $why }。

# A toast: the path is not a file. $path is the path.
review-failure-not-a-file = { $path } 不是檔案。

# A toast: the path is not a folder. $path is the path.
review-failure-not-a-directory = { $path } 不是資料夾。

# A toast: a file couldn't be read. $path is the path.
review-failure-file-unreadable = Ensemblr 無法讀取 { $path }。

# A toast: the file changed under the open view.
review-failure-text-gone = 該檔案已有變更，請重新開啟。

# A toast: the commit isn't on this branch.
review-failure-unknown-commit = 此分支沒有該提交。

# A toast: the comment no longer exists.
review-failure-unknown-comment = 該留言已不存在。

# A toast: the todo no longer exists.
review-failure-unknown-todo = 該待辦事項已不存在。

# A toast: a comment with no text was submitted.
review-failure-empty-body = 請先輸入內容。

# A toast: a comment is too long. $max is the limit in characters.
review-failure-body-too-long = 請勿超過 { $max } 個字元。

# A toast: too many comments at once. $max is the limit.
review-failure-too-many-comments = 一次最多可新增 { $max } 則留言。

# A toast: a comment's line is no longer in the file.
review-failure-line-out-of-range = 檔案中已沒有該行。

# A toast: the files changed between the preview and the discard.
review-failure-discard-stale = 檔案在你檢視後有變動。請再次確認要捨棄的內容。

# A toast: the remote is on neither GitHub nor GitLab.
review-failure-not-github = Ensemblr 無法識別此遠端儲存庫。請使用可識別的主機，或將 gh 的預設儲存庫設為此儲存庫。

# A notice: the forge's CLI isn't signed in. A command to run sits beside it. $forge is github (gh) or gitlab (glab); $host is the GitLab host, empty on GitHub.
review-failure-gh-not-authenticated = { $forge ->
    [gitlab] GitLab CLI 尚未登入 { $host }。請在終端機執行此指令後再試一次。
   *[other] GitHub CLI 尚未登入。請在終端機執行此指令後再試一次。
}

# A toast: the forge is limiting requests. $forge is github or gitlab.
review-failure-gh-rate-limited = { $forge ->
    [gitlab] GitLab 正在限制請求。Ensemblr 稍後會重試。
   *[other] GitHub 正在限制請求。Ensemblr 稍後會重試。
}

# A toast: the branch has no pull request. $forge is github, gitlab or other.
review-failure-no-pull-request = { $forge ->
    [gitlab] 此分支尚無合併請求。
   *[other] 此分支尚無拉取請求。
}

# A toast: the pull request is a draft. $forge is github, gitlab or other.
review-failure-pull-request-is-draft = { $forge ->
    [gitlab] 此合併請求是草稿。請先標記為可供審查。
   *[other] 此拉取請求是草稿。請先標記為可供審查。
}

# A toast: the pull request isn't open. $forge is github, gitlab or other.
review-failure-pull-request-not-open = { $forge ->
    [gitlab] 此合併請求未處於開啟狀態。
   *[other] 此拉取請求未處於開啟狀態。
}

# A toast: new commits arrived after the merge summary was made.
review-failure-head-moved = 產生摘要後有新的提交，因此未合併。請重新檢查。

# A toast: checks are failing or still running. $forge is github, gitlab or other: GitLab has no way to merge anyway.
review-failure-checks-block-merge = { $forge ->
    [gitlab] 有檢查失敗或仍在執行。
   *[other] 有檢查失敗或仍在執行。請確認是否仍要合併。
}

# A toast: the pull request conflicts with its base. $forge is github, gitlab or other.
review-failure-merge-conflicts = { $forge ->
    [gitlab] 此合併請求與其目標分支衝突，請先解決衝突。
   *[other] 此拉取請求與基底分支衝突，請先解決衝突。
}

# A toast: the branch has no upstream.
review-failure-no-upstream = 此分支沒有上游。請設定上游，或開啟「推送時設定上游」。

# A toast: there is nothing to push.
review-failure-nothing-to-push = 沒有可推送的新提交。

# A toast: a git command failed.
review-failure-git = Git 執行失敗。請查看 Ensemblr 的記錄。

# A toast: GitHub's CLI failed.
review-failure-gh = GitHub CLI 執行失敗。請查看 Ensemblr 的記錄。
# A toast: GitLab's CLI isn't installed or won't start.
review-failure-glab-unavailable = GitLab CLI（glab）尚未安裝，或無法啟動。
# A toast: GitLab's CLI failed.
review-failure-glab = GitLab CLI 執行失敗，詳情請見 Ensemblr 記錄。

# Why a path was refused, after "That path won't do:": it is empty.
review-path-empty = 路徑為空白

# Why a path was refused: it starts at the root.
review-path-absolute = 路徑從根目錄開始

# Why a path was refused: it contains . or .. segments.
review-path-relative = 路徑包含 . 或 ..

# Why a path was refused: it reaches into the .git folder.
review-path-git-dir = 路徑指向 .git 內部

# Why a path was refused: a part of it starts with a dash.
review-path-dash = 路徑中有部分以 - 開頭

# Why a path was refused: it has a backslash or a NUL character.
review-path-character = 路徑包含反斜線或 NUL 字元

# Why a path was refused: it is too long.
review-path-too-long = 路徑太長

# Why the forge refused a merge: the branch rules. $forge is github or gitlab.
review-merge-refused-policy = { $forge ->
    [gitlab] GitLab 的合併規則拒絕合併。
   *[other] GitHub 的分支規則拒絕合併。
}

# Why the forge refused a merge: the account's permissions. $forge is github or gitlab.
review-merge-refused-permissions = { $forge ->
    [gitlab] 你的 GitLab 帳號無權合併此合併請求。
   *[other] 你的 GitHub 帳號無權合併此拉取請求。
}

# Why the forge refused a merge: the merge queue or train. $forge is github or gitlab.
review-merge-refused-queue = { $forge ->
    [gitlab] 合併列車拒絕了此合併請求。
   *[other] 合併佇列拒絕了此拉取請求。
}

# Why the forge refused a merge: no known reason. $forge is github or gitlab.
review-merge-refused-other = { $forge ->
    [gitlab] GitLab 拒絕了合併，詳情請見 Ensemblr 記錄。
   *[other] GitHub 拒絕了合併，詳情請見 Ensemblr 記錄。
}

# Why the remote refused a push: it has commits this branch hasn't.
review-push-rejected-non-fast-forward = 遠端有此分支尚未包含的提交。請先拉取或重定基底。

# Why the remote refused a push: a hook.
review-push-rejected-hook = 遠端的掛鉤拒絕了推送。

# Why the remote refused a push: credentials.
review-push-rejected-auth = 遠端拒絕了你的憑證。

# Why the remote refused a push: the branch is protected.
review-push-rejected-protected = 遠端分支受保護。

# Why the remote refused a push: no known reason.
review-push-rejected-other = 遠端拒絕了推送。請查看 Ensemblr 的記錄。
