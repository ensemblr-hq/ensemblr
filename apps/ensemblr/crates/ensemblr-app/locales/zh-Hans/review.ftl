## Phase 10's words (Builder C): its commands' labels, its submenus, why a.

# File's submenu of pull request actions.
review-menu-pull-request = 拉取请求或合并请求

# File's submenu of Changes actions.
review-menu-changes = 变更

# Mark Viewed's item on a file already viewed.
review-mark-not-viewed = 标为未查看

# Keep Preview Tab Open's item in a row's menu, which opens that row.
review-keep-open = 保持打开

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
review-label-search-files = 转到文件…

# The menu item that runs the keep preview tab open command.
review-label-keep-preview-tab-open = 保持预览标签页打开

# The menu item that runs the push branch command.
review-label-push-branch = 推送分支

# The menu item that runs the commit and push command.
review-label-commit-and-push = 提交并推送

# The menu item that runs the create or update pr command.
review-label-create-or-update-pr = 创建或更新拉取请求或合并请求…

# The menu item that runs the create draft pr command.
review-label-create-draft-pr = 创建拉取请求或合并请求草稿…

# The menu item that runs the create pr manually command. It is in the app's
# menus, where no Project is chosen, so it names no forge.
review-label-create-pr-manually = 在代码托管平台上创建拉取请求或合并请求

# The menu item that runs the mark pr ready command.
review-label-mark-pr-ready = 标为可供审查

# The menu item that runs the merge pr command.
review-label-merge-pr = 合并…

# The menu item that runs the resolve conflicts command.
review-label-resolve-conflicts = 解决冲突

# The menu item that runs the fix errors command.
review-label-fix-errors = 修复失败的检查

# The menu item that runs the review changes command.
review-label-review-changes = 审查变更

# The menu item that runs the refresh checks command.
review-label-refresh-checks = 刷新检查

# The menu item that runs the discard all uncommitted command.
review-label-discard-all-uncommitted = 丢弃所有未提交的变更…

# The menu item that runs the add all comments to chat command.
review-label-add-all-comments-to-chat = 将所有评论添加到聊天

# The menu item that runs the show agents command.
review-label-show-agents = 智能体

# The menu item that runs the show all files command.
review-label-show-all-files = 所有文件

# The menu item that runs the show changes command.
review-label-show-changes = 变更

# The menu item that runs the show checks command.
review-label-show-checks = 检查

# The menu item that runs the show uncommitted command.
review-label-show-uncommitted = 未提交的变更

# The menu item that runs the toggle split command.
review-label-toggle-split = 并排显示差异

# The menu item that runs the toggle wrap command.
review-label-toggle-wrap = 自动换行

# The menu item that runs the toggle hidden chars command.
review-label-toggle-hidden-chars = 显示隐藏字符

# The menu item that runs the toggle file mode command.
review-label-toggle-file-mode = 显示整个文件

# The menu item that runs the toggle markdown source command.
review-label-toggle-markdown-source = 显示 Markdown 源码

# The menu item that runs the toggle viewed command.
review-label-toggle-viewed = 标为已查看

# The menu item that runs the next change command.
review-label-next-change = 下一处变更

# The menu item that runs the previous change command.
review-label-previous-change = 上一处变更
review-label-next-file = 下一个已更改文件
review-label-previous-file = 上一个已更改文件

# The menu item that runs the add comment command.
review-label-add-comment = 添加评论

# The menu item that runs the submit comment command.
review-label-submit-comment = 发表评论

# The menu item that runs the open diff command.
review-label-open-diff = 打开差异

# The menu item that runs the open file command.
review-label-open-file = 打开文件

# The menu item that runs the attach to chat command.
review-label-attach-to-chat = 添加到聊天

# The menu item that runs the attach diff to chat command.
review-label-attach-diff-to-chat = 将差异添加到聊天

# The menu item that runs the discard file command.
review-label-discard-file = 丢弃变更…

# The menu item that runs the copy path command.
review-label-copy-path = 复制路径

# The menu item that runs the add comment to chat command.
review-label-add-comment-to-chat = 添加到聊天

# The menu item that runs the resolve comment command.
review-label-resolve-comment = 解决

# The menu item that runs the reply to comment command.
review-label-reply-to-comment = 回复

# The menu item that runs the delete comment command.
review-label-delete-comment = 删除评论
# The menu item that runs the open on forge command. It is in the app's menus,
# where no Project is chosen, so it names no forge.
review-label-open-on-forge = 在代码托管平台上打开

# Why a review command is disabled: the branch has no pull request.
review-reason-no-pull-request = 此分支尚无拉取请求或合并请求。

# Why a review command is disabled: the branch already has an open pull request.
review-reason-pull-request-open = 此分支已有未关闭的拉取请求或合并请求。

# Why a review command is disabled: the pull request isn't a draft.
review-reason-not-draft = 此拉取请求或合并请求已不是草稿。

# Why a review command is disabled: the pull request is a draft.
review-reason-draft = 此拉取请求或合并请求仍是草稿，请先标为可供审查。

# Why a review command is disabled: the pull request is merged or closed.
review-reason-not-open = 此拉取请求或合并请求已合并或关闭。

# Why a review command is disabled: no check is failing.
review-reason-no-failing-checks = 没有失败的检查。

# Why a review command is disabled: the Workspace has no changes.
review-reason-no-changes = 此工作区没有变更。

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
review-ago-just-now = 刚刚

# How long ago something happened, in minutes. Keep it short.
review-ago-minutes = { $count } 分钟前

# How long ago something happened, in hours. Keep it short.
review-ago-hours = { $count } 小时前

# How long ago something happened: between one and two days.
review-ago-yesterday = 昨天

# How long ago something happened, in days.
review-ago-days = { $count } 天前

# A toast: a path was refused. $why is the reason, one of the review-path-* messages.
review-failure-invalid-path = 无法使用此路径：{ $why }。

# A toast: the path is not a file. $path is the path.
review-failure-not-a-file = { $path } 不是文件。

# A toast: the path is not a folder. $path is the path.
review-failure-not-a-directory = { $path } 不是文件夹。

# A toast: a file couldn't be read. $path is the path.
review-failure-file-unreadable = Ensemblr 无法读取 { $path }。

# A toast: the file changed under the open view.
review-failure-text-gone = 此文件已更改，请重新打开。

# A toast: the commit isn't on this branch.
review-failure-unknown-commit = 该提交不在此分支上。

# A toast: the comment no longer exists.
review-failure-unknown-comment = 该评论已不存在。

# A toast: the todo no longer exists.
review-failure-unknown-todo = 该待办项已不存在。

# A toast: a comment with no text was submitted.
review-failure-empty-body = 请先输入内容。

# A toast: a comment is too long. $max is the limit in characters.
review-failure-body-too-long = 请控制在 { $max } 个字符以内。

# A toast: too many comments at once. $max is the limit.
review-failure-too-many-comments = 每次最多添加 { $max } 条评论。

# A toast: a comment's line is no longer in the file.
review-failure-line-out-of-range = 该行已从文件中移除。

# A toast: the files changed between the preview and the discard.
review-failure-discard-stale = 文件在你查看后发生了变化。请重新确认要丢弃的内容。

# A toast: the remote is on neither GitHub nor GitLab.
review-failure-not-github = Ensemblr 无法识别此远程仓库。请使用可识别的主机，或将 gh 的默认仓库设为此仓库。

# A notice: the forge's CLI isn't signed in. A command to run sits beside it. $forge is github (gh) or gitlab (glab); $host is the GitLab host, empty on GitHub.
review-failure-gh-not-authenticated = { $forge ->
    [gitlab] GitLab CLI 尚未登录 { $host }。请在终端中运行以下命令，再重试。
   *[other] GitHub CLI 尚未登录。请在终端中运行以下命令，再重试。
}

# A toast: the forge is limiting requests. $forge is github or gitlab.
review-failure-gh-rate-limited = { $forge ->
    [gitlab] GitLab 正在限制请求。Ensemblr 稍后会重试。
   *[other] GitHub 正在限制请求。Ensemblr 稍后会重试。
}

# A toast: the branch has no pull request. $forge is github, gitlab or other.
review-failure-no-pull-request = { $forge ->
    [gitlab] 此分支尚无合并请求。
   *[other] 此分支尚无拉取请求。
}

# A toast: the pull request is a draft. $forge is github, gitlab or other.
review-failure-pull-request-is-draft = { $forge ->
    [gitlab] 此合并请求仍是草稿，请先标为可供审查。
   *[other] 此拉取请求仍是草稿，请先标为可供审查。
}

# A toast: the pull request isn't open. $forge is github, gitlab or other.
review-failure-pull-request-not-open = { $forge ->
    [gitlab] 此合并请求未处于打开状态。
   *[other] 此拉取请求未处于打开状态。
}

# A toast: new commits arrived after the merge summary was made.
review-failure-head-moved = 生成摘要后出现了新提交，未合并任何内容。请重新查看。

# A toast: checks are failing or still running. $forge is github, gitlab or other: GitLab has no way to merge anyway.
review-failure-checks-block-merge = { $forge ->
    [gitlab] 有检查失败或仍在运行。
   *[other] 有检查失败或仍在运行。请确认是否仍要合并。
}

# A toast: the pull request conflicts with its base. $forge is github, gitlab or other.
review-failure-merge-conflicts = { $forge ->
    [gitlab] 此合并请求与其目标分支冲突，请先解决冲突。
   *[other] 此拉取请求与基准分支冲突，请先解决冲突。
}

# A toast: the branch has no upstream.
review-failure-no-upstream = 此分支没有上游分支。请启用推送时设置上游分支，或手动设置。

# A toast: there is nothing to push.
review-failure-nothing-to-push = 没有新内容可推送。

# A toast: a git command failed.
review-failure-git = Git 操作失败，详情见 Ensemblr 日志。

# A toast: GitHub's CLI failed.
review-failure-gh = GitHub CLI 执行失败，详情见 Ensemblr 日志。
# A toast: GitLab's CLI isn't installed or won't start.
review-failure-glab-unavailable = GitLab CLI（glab）未安装或无法启动。
# A toast: GitLab's CLI failed.
review-failure-glab = GitLab CLI 执行失败，详情见 Ensemblr 日志。

# Why a path was refused, after "That path won't do:": it is empty.
review-path-empty = 路径为空

# Why a path was refused: it starts at the root.
review-path-absolute = 路径从根目录开始

# Why a path was refused: it contains . or .. segments.
review-path-relative = 路径包含 . 或 ..

# Why a path was refused: it reaches into the .git folder.
review-path-git-dir = 路径指向 .git 内部

# Why a path was refused: a part of it starts with a dash.
review-path-dash = 路径中有以 - 开头的部分

# Why a path was refused: it has a backslash or a NUL character.
review-path-character = 路径包含反斜杠或 NUL 字符

# Why a path was refused: it is too long.
review-path-too-long = 路径过长

# Why the forge refused a merge: the branch rules. $forge is github or gitlab.
review-merge-refused-policy = { $forge ->
    [gitlab] GitLab 的合并规则阻止了合并。
   *[other] GitHub 的分支规则阻止了合并。
}

# Why the forge refused a merge: the account's permissions. $forge is github or gitlab.
review-merge-refused-permissions = { $forge ->
    [gitlab] 你的 GitLab 账户无权合并此合并请求。
   *[other] 你的 GitHub 账户无权合并此拉取请求。
}

# Why the forge refused a merge: the merge queue or train. $forge is github or gitlab.
review-merge-refused-queue = { $forge ->
    [gitlab] 合并列车拒绝了此合并请求。
   *[other] 合并队列拒绝了此拉取请求。
}

# Why the forge refused a merge: no known reason. $forge is github or gitlab.
review-merge-refused-other = { $forge ->
    [gitlab] GitLab 拒绝了合并，详情见 Ensemblr 日志。
   *[other] GitHub 拒绝了合并，详情见 Ensemblr 日志。
}

# Why the remote refused a push: it has commits this branch hasn't.
review-push-rejected-non-fast-forward = 远程仓库有此分支没有的提交，请先拉取或变基。

# Why the remote refused a push: a hook.
review-push-rejected-hook = 远程仓库的钩子拒绝了推送。

# Why the remote refused a push: credentials.
review-push-rejected-auth = 远程仓库拒绝了你的凭据。

# Why the remote refused a push: the branch is protected.
review-push-rejected-protected = 远程仓库中的此分支受保护。

# Why the remote refused a push: no known reason.
review-push-rejected-other = 远程仓库拒绝了推送，详情见 Ensemblr 日志。
