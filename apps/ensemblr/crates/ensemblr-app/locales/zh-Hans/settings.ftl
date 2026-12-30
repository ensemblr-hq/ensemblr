## Phase 15's command labels, Settings pane names, theme names, and what a
## settings refusal or notice says.

# Menu and palette label: opens the Settings window.
settings-command-open-settings = 设置…
# Menu and palette label: closes the Settings window.
settings-command-close-settings = 关闭设置
# Menu and palette label: opens Repository Settings.
settings-command-open-repo-settings = 仓库设置…
# Menu and palette label: opens the command palette.
settings-command-show-palette = 命令面板…
# Menu and palette label: runs the setup wizard.
settings-command-run-setup-wizard = 设置向导…
# Menu and palette label: checks the setup again.
settings-command-recheck-setup = 重新运行设置检查
# Menu and palette label: copies the diagnostics bundle to the clipboard.
settings-command-copy-diagnostics = 复制诊断包
# Menu and palette label: opens the file config.json; keep config.json as it is.
settings-command-open-config-file = 打开 config.json
# Menu and palette label: opens the Workspace in the user's primary editor.
settings-command-open-in-primary = 在编辑器中打开
# Menu and palette label: opens the Open in menu.
settings-command-open-in-menu = 打开方式…
# Palette label for opening in a specific app.
settings-command-open-in-target = 打开方式
# Menu and palette label: copies the Workspace's path.
settings-command-copy-path = 复制路径
# Menu and palette label: opens a repository from GitHub, GitLab or any git address as a Project.
settings-command-open-hosted-project = 打开仓库…
# Menu and palette label: starts a Quick Start Project.
settings-command-quick-start = 快速开始…

# View's submenu of Settings panes.
settings-submenu-settings = 设置
# View's submenu of themes.
settings-submenu-appearance = 外观

# A Settings pane's name, in the nav and after "Settings:" in the palette.
settings-pane-about = 关于
settings-pane-general = 常规
settings-pane-models = 模型
settings-pane-harnesses = 智能体程序
# The panes of environment variables. Not "Environments", so they don't read as the Environments pane of Machines.
settings-pane-variables = 变量
# Same as English.
settings-pane-git = Git
settings-pane-appearance = 外观
settings-pane-integrations = 集成
# The app menu's item that opens the Integrations pane.
settings-pane-integrations-menu = 集成…
# The pane of Machines (Environments).
settings-pane-environments = 环境
settings-pane-diagnostics = 诊断
settings-pane-shortcuts = 快捷键
settings-pane-experimental = 实验功能
settings-pane-secrets = 机密

# The Repository pane that says which Linear and Kaneo issues belong to the repository.
settings-pane-issues = 事项
settings-pane-scripts = 脚本
settings-pane-settings-file = 设置文件
settings-pane-actions = 操作
settings-pane-security = 安全

# A theme's name. "Match System" follows the operating system's light or dark setting.
settings-theme-system = 跟随系统
settings-theme-light = 浅色
settings-theme-dark = 深色

# A refusal, shown in a toast or under the row it is about.
settings-failure-locked = 此设置受管理，无法在这里更改。
settings-failure-invalid = 此值不适用于该设置，已保留原值。
settings-failure-not-writable = 智能体无法更改此设置，你可以在设置中修改。
settings-failure-config-changed = 保存时 config.json 持续发生变化，未保存任何内容。请重试。
# $variable is the name of an environment variable.
settings-failure-root-from-environment = 根文件夹由 { $variable } 设置，无法在这里更改。
settings-failure-unknown-open-target = 此应用已不存在。请刷新列表后选择其他应用。
settings-failure-launch-failed = 应用未能启动。
# $status is the exit status number.
settings-failure-launch-exited = 应用未能启动，退出状态码为 { $status }。
settings-failure-preview-stale = 设置在预览后发生变化。请重新预览合并。
# $count is the number of conflicts.
settings-failure-merge-conflicted = 合并有 { $count } 处冲突，两个文件都未修改。请手动解决。
settings-failure-root-settings-staged = 项目的 settings.toml 包含已暂存或冲突的变更，未执行恢复。
# $forge is github, gitlab or other: the forge of the owner the repository was created under.
settings-failure-publish-failed = { $forge ->
    [github] GitHub 未能创建仓库，因此未创建任何内容。
    [gitlab] GitLab 未能创建仓库，因此未创建任何内容。
   *[other] 托管服务未能创建仓库，因此未创建任何内容。
}

# Why a file wasn't written. $path is the file's path.
settings-write-permission-denied = Ensemblr 无权写入 { $path }。
settings-write-no-space = 磁盘已满，未写入 { $path }。
settings-write-read-only = { $path } 位于只读磁盘上。
settings-write-other = Ensemblr 无法写入 { $path }，详情见日志。

# Why a folder can't be the root.
settings-root-relative = 请用完整路径选择文件夹。
settings-root-not-a-directory = 请选择文件夹，当前路径指向文件。
settings-root-not-writable = Ensemblr 无法写入该文件夹。
# $entries is the number of other items in the folder.
settings-root-unmanaged-content = 该文件夹中已有 { $entries } 个其他文件或文件夹。请选择空文件夹或 Ensemblr 曾使用过的文件夹。
settings-root-forbidden = 该文件夹属于其他应用，例如 Concierge。请选择其他文件夹。

# A notice: why a new Project wasn't published to GitHub.
settings-notice-publish-gh-missing = 项目暂时保留在本机：尚未安装 gh。
settings-notice-publish-gh-signed-out = 项目暂时保留在本机：gh 尚未登录。
# A notice: why a new Project wasn't published to GitLab.
settings-notice-publish-glab-missing = 项目暂时保留在本机：尚未安装 glab。
settings-notice-publish-glab-signed-out = 项目暂时保留在本机：glab 尚未登录。
settings-notice-publish-owner-refused = 项目暂时保留在本机：该所有者不接受新仓库。
# $forge is github, gitlab or other: the forge of the owner the repository was created under.
settings-notice-publish-failed = { $forge ->
    [github] 项目暂时保留在本机：GitHub 拒绝创建仓库。
    [gitlab] 项目暂时保留在本机：未能完成向 GitLab 的发布。仓库可能已在那里创建，请先检查再重试。
   *[other] 项目暂时保留在本机：托管服务拒绝创建仓库。
}
# A notice after the root moved. $count is the number of repositories in the new root's repos folder that aren't Projects yet.
settings-notice-unregistered-clones = 新根目录的 repos 文件夹中有 { $count } 个仓库尚未添加为项目。请使用「打开项目…」添加。
# Open repository's title.
settings-open-title = 打开仓库
# The label above its address field.
settings-open-address = 仓库地址
# Its address field's placeholder. Say that owner/name, a group path, a host path or any git URL all work.
settings-open-filter = 搜索仓库，或粘贴地址
# The label above its list, which holds the repositories of every forge the user is signed in to.
settings-open-recent = 你的仓库
# What the list says while the forges answer.
settings-open-loading = 正在加载你的仓库…
# What the list says when nothing matches the address.
settings-open-no-results = 没有匹配的仓库。粘贴地址即可克隆。
# The pill of a project only the host's signed-in users see. Keep it short.
settings-gitlab-internal = 内部
# What the list says when the user isn't signed in to any forge. Calm, never an error: gh and glab are the tools.
settings-open-signed-out = 请用 gh 或 glab 登录以列出你的仓库。你仍可粘贴地址来克隆。
# Quick start: the label above the owner select, which lists the owners of every forge the user is signed in to.
settings-quick-start-owner = 所有者
# Same as English.
settings-forge-mark = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] Git
} · { $host }
# The owner select while a forge is asked for its owners. $forge is `github` or `gitlab`.
settings-quick-start-loading = { $forge ->
    [gitlab] 正在向 GitLab 查询你的群组…
   *[github] 正在向 GitHub 查询你的账户…
}
# The owner select's only choice when no forge is signed in.
settings-quick-start-this-computer = 仅限这台电脑
# Quick start's note under it. Neither forge is signed in; `gh` and `glab` are the commands.
settings-quick-start-local-only = 用 gh 或 glab 登录后，快速开始也能发布该项目。
# A GitLab namespace the user owns, among the owners. $path is the namespace.
settings-quick-start-gitlab-you = { $path }（你）
settings-command-open-repo-automations = 仓库自动化…

# A Settings page: what agents remember.
settings-pane-memory = 记忆
