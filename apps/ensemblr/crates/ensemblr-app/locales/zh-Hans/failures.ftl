## What each daemon failure code says to the user, in a toast or beside the
## control that failed. One message per code.

# What a code a group doesn't expect says; it never shows while the codes are sorted right.
failures-any = Ensemblr 守护进程拒绝了该请求。

# Toast: the connection to Ensemblr's own daemon dropped.
failures-lost-daemon = Ensemblr 与守护进程失去连接，正在重新连接。请稍后重试。
# Toast: a request to another computer could not be routed. "Its entry in the sidebar" is that computer's row.
failures-unroutable = Ensemblr 无法连接到该计算机。请在侧边栏的对应条目中查看原因。
# Toast: the running daemon's version differs from the app's.
failures-incompatible = 正在运行的守护进程版本不同。请退出 Ensemblr 并停止守护进程，以便启动匹配的版本。
# Toast: an agent's process started Ensemblr, which turns it away from the daemon's socket.
failures-agent-process = 有智能体启动了 Ensemblr。智能体应通过控制工具访问 Ensemblr，而不是通过它的套接字。
# Toast: the daemon could not be started.
failures-daemon-start = Ensemblr 无法启动守护进程。请查看守护进程日志。

# Toast: the Harness refused a request.
failures-refused = 智能体程序拒绝了该请求。
failures-command-unavailable = 智能体程序未在此会话中加载 Ensemblr 的 { $command }，因此消息未发送。
# Toast: a background run's output was cleaned up.
failures-background-run-gone = 此次运行的输出已不可用。
# Toast: clearing a Goal needs the turn to stop first, and it did not in time.
failures-goal-clear-timed-out = 被中断的轮次未及时结束，无法清除目标。

# Toast: why a read of a file on another computer was refused.
failures-blob-not-found = 该文件已不存在。
failures-blob-outside-reach = Ensemblr 无法打开该文件。
failures-blob-changed = 读取期间文件发生了变化。请重试。
failures-blob-too-large = 文件过大，无法在此打开。

# Toast: why an upload to another computer was refused. $max is the limit in megabytes.
failures-upload-too-large = 该文件超出了附件的 { $max } MB 大小上限。
failures-upload-unknown = 该附件已不存在。请重新附加文件。
failures-upload-garbled = 收到的文件不完整。请重新附加。
failures-upload-disk = 另一台计算机无法保存文件。

# Toast: why a folder on another computer couldn't be listed.
failures-folder-not-found = 该文件夹不存在。
failures-folder-not-a-folder = 这不是文件夹。
failures-folder-denied = Ensemblr 无法读取此文件夹。

# Why the one-time move from Ensemblr 0.2 was refused.
failures-cutover-wrong-channel = 只有已安装的 Ensemblr 才能执行此操作。
failures-cutover-legacy-running = 请退出 Ensemblr 0.2，然后重新检查。
failures-cutover-stale-plan = 核对后，Ensemblr 0.2 的文件已发生变化。请在应用前重新检查。
failures-cutover-unsafe-source = Ensemblr 0.2 的文件夹路径不安全。请选择其他文件夹。
failures-cutover-scan = Ensemblr 无法检查 0.2 版安装。请查看守护进程日志。
failures-cutover-apply = Ensemblr 未能完成添加。0.2 的文件仍在原处。守护进程日志中有详细信息。

# Toast: a request the daemon couldn't take.
failures-request-invalid = Ensemblr 守护进程未接受该请求。请同时更新应用和守护进程。
failures-internal = 守护进程出现问题。请查看日志。
failures-unknown-project = 该项目已不存在。
failures-unknown-workspace = 该工作区已不存在。
failures-workspace-busy = 该工作区正在进行其他操作。请在操作结束后重试。
failures-no-live-workspace = 该工作区没有工作树。
failures-already-archived = 该工作区已归档。
failures-not-archived = 该工作区未归档。
failures-not-merged = 该工作区的拉取请求或合并请求尚未合并，无法继续。
# Toast: $files names up to three files, then how many more.
failures-uncommitted-overwrite = 继续会覆盖 { $files } 中未提交的变更。请先提交或丢弃这些变更，再继续。
failures-capture-failed = 无法保留工作区中的变更，因此未移除任何内容。
failures-project-has-locked-workspaces = 项目中还有 { $count } 个已锁定的归档工作区。
failures-workspace-locked = 此归档工作区已锁定。
failures-project-has-workspaces = 该项目仍有 { $count } 个未归档的工作区。

# Part of a sentence naming changed files, when none are known.
failures-files-none = 一些文件
# Two or three files: $first is the comma-joined leading files, $last the final one.
failures-files-and = { $first } 和 { $last }
# More files than are named: $shown is the comma-joined files, $rest how many more.
failures-files-more = { $shown }，另有 { $rest } 项

# Toast: a place on disk that doesn't suit. $path is a path.
failures-not-a-repository = { $path } 不是 Git 仓库。
failures-not-repository-root = 请打开检出副本的根目录：{ $root }。
failures-path-exists = { $path } 已存在。
failures-settings-unparseable = 无法解析 { $path }。
failures-forbidden-place = { $path } 属于 Ensemblr 0.2 或 Concierge。
# Toast: git, GitHub, branches and names.
# $forge is the forge whose CLI failed: github, gitlab or other.
failures-forge-cli-unavailable = { $forge ->
    [gitlab] GitLab CLI（glab）未安装或未登录。
   *[other] GitHub CLI（gh）未安装或未登录。
}
# $forge is the forge whose CLI failed: github, gitlab or other.
failures-forge-cli-failed = { $forge ->
    [gitlab] GitLab CLI 执行失败。运行 glab auth status 查看原因。
   *[other] GitHub CLI 执行失败。运行 gh auth status 查看原因。
}

failures-git-failed = Git 执行失败。守护进程日志中有输出。
failures-branch-not-found = 分支 { $branch } 不存在。
failures-branch-checked-out-workspace = { $branch } 已在另一工作区中检出。
failures-branch-checked-out-root = { $branch } 已在项目自己的文件夹中检出。请在该文件夹切换到其他分支，或从该分支新建分支。
failures-branch-checked-out-elsewhere = { $branch } 已在 { $path } 中检出。请在该文件夹切换分支、移除此工作树，或从该分支新建分支。
failures-branch-exists = 分支 { $branch } 已存在。
failures-branch-pinned = { $branch } 并非由此工作区创建，将保留原名。
failures-invalid-branch-name = { $branch } 不是有效的分支名称。
failures-base-branch-missing = 此项目没有可作为起点的基准分支。
failures-pull-request-not-found = 拉取请求或合并请求 #{ $number } 不存在。
failures-fork-asks = 此请求来自不属于你的仓库。Ensemblr 会在运行其代码前先询问。
failures-issue-not-found = 事项 #{ $number } 不存在。
failures-issue-not-open = 事项 #{ $number } 在此仓库中已不再是开放且无人认领的状态。
failures-not-nameable = 该工作区由你命名，智能体会保留其名称。

# Toast: why a name was refused.
failures-name-empty = 名称不能为空。
failures-name-too-long = 名称过长，最多允许 64 个字符。
failures-name-leading-dot = 名称不能以点号开头。
failures-name-disallowed = 名称可使用字母、数字、空格、点号、连字符和下划线。

# Toast: agents and their chats.
failures-chat-closed = 该聊天已关闭。
# $model is a model name.
failures-unknown-model = 没有智能体可以运行模型 { $model }。
# $harness is a Harness's name.
failures-harness-unavailable = { $harness } 不可用。
failures-chat-not-running = 该聊天未运行。
failures-model-on-other-harness = { $model } 在 { $harness } 上运行。
failures-branch-unsupported = { $harness } 无法创建会话分支。
failures-branch-point-missing = 此处没有可用于创建分支的提示词。
failures-harness-timed-out = 等待 { $harness } 响应超时，请重试。
failures-no-reset-waiting = 此速率限制的重置时间未知。
failures-update-in-progress = Ensemblr 正在安装更新。请稍后重新发送消息。
failures-turn-running = 请等待智能体完成本轮。
failures-unknown-prompt = 该问题已回答。
failures-invalid-reply = 这些答案与问题不匹配。

# The composer's strip when a Harness refused a change to a Session setting, with the value asked for.
failures-change-refused-value = { $harness } 未接受新的{ $setting ->
    [model] 模型
   *[thinking] 思考级别
    }：{ $value }。
# The same, when the value isn't known.
failures-change-refused = { $harness } 未接受对{ $setting ->
    [model] 模型
   *[thinking] 思考级别
    }的更改。

failures-move-moving = 此 Workspace 正在移动中。
failures-move-refused = 无法移动该 Workspace。
failures-fleet-not-joined = 这台电脑不在任何 Fleet 中。
failures-fleet-keyring = 这台电脑的钥匙串无法保存其 Fleet 密钥。
failures-fleet-unknown-member = Fleet 中没有这样的成员。
