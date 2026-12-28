## The Repository Settings panes: Git, Scripts, Actions, Security and the layers behind each value.

# Shown when no Project is picked in the Repository Settings list.
repo-settings-no-project = 请从左侧列表选择项目以查看其设置。
# Shown while the Project's settings load.
repo-settings-loading = 正在读取项目设置…
# Over a pane, when the values come from a Workspace's branch. $branch is the branch name. Keep the `backticks` and the file name.
repo-settings-reading-branch = 设置值来自 `.ensemblr/settings.toml`（分支 `{ $branch }`）、你对此项目的个人设置和 config.json。
# Over a pane, when the values come from the Project's checkout. Keep the `backticks` and the file name.
repo-settings-reading-checkout = 设置值来自项目检出目录中的 `.ensemblr/settings.toml`、你对此项目的个人设置和 config.json。
# Shown when the Project has no committed settings file. Keep the `backticks` and the file name.
repo-settings-no-file = 项目未提交 `.ensemblr/settings.toml`，因此使用你对此项目的个人设置和 config.json。
# Shown when settings.toml doesn't parse. $line and $column say where. Keep the `backticks` and the file name.
repo-settings-unparseable = 无法解析 `.ensemblr/settings.toml`（第 { $line } 行，第 { $column } 列）。修复前将忽略其中的值，且无法写入此文件。

# A layer's name, as a row says where its value comes from. Keep file names as they are.
# Same as English.
repo-settings-source-worktreeinclude = .worktreeinclude
# Same as English.
repo-settings-source-committed = settings.toml
repo-settings-source-personal = 你的设置值
repo-settings-source-user-rule = config.json 中的规则
# Same as English.
repo-settings-source-user-default = config.json
repo-settings-source-built-in = 默认值

# Where a layered row's effective value comes from, in "In effect: value · from".
repo-settings-in-effect-default = 默认
repo-settings-in-effect-override = 你的覆盖值
# What a layered row leads with. $value is the value in effect, $from where it comes from.
repo-settings-in-effect = 生效值：{ $value } · { $from }

# The small label over the user's own field on a layered row.
repo-settings-your-override = 你的覆盖值
# Over a Setup or Archive field: it edits the file the repository shares.
repo-settings-script-shared = 共享于 settings.toml
# The disclosure that hides the list of layers of a key.
repo-settings-layers-hide = 隐藏来源
# The disclosure that lists every layer of a key. $count is the number of layers.
repo-settings-layers-show = 在 { $count } 处设置
# A layer's own name in the list of layers.
repo-settings-layer-yours = 你的设置
# One layer in that list. $source is the layer's name, $value its value.
repo-settings-layer-line = { $source }：{ $value }
# The layer whose value is in effect, in that list.
repo-settings-layer-line-winning = { $source }：{ $value }（已生效）

# A setting's value shown as a word.
repo-settings-value-on = 开启
repo-settings-value-off = 关闭
# An empty list of values.
repo-settings-value-nothing = 无
# How many variables a setting holds. $count is the number.
repo-settings-variables = { $count } 个变量

# Section titles of the Git pane.
repo-settings-branches = 分支
repo-settings-archive-and-merge = 归档与合并
repo-settings-upstream = 推送与事项
repo-settings-new-workspaces = 新建工作区

# Git pane rows: each setting's label, then the line under it.
repo-settings-git-branch-from = 基于分支
repo-settings-git-branch-from-hint = 新工作区基于此分支创建。
repo-settings-git-branch-prefix = 分支前缀
repo-settings-git-branch-prefix-hint = 工作区创建的所有分支均以此前缀开头。
repo-settings-git-remote = 远程仓库
repo-settings-git-remote-hint = 工作区从此远程仓库获取，也向其推送。
repo-settings-git-delete-branch = 归档时删除分支
repo-settings-git-delete-branch-hint = 归档工作区时，将删除其创建的本地分支，并保留远程分支。
repo-settings-git-archive-after-merge = 合并后归档
repo-settings-git-archive-after-merge-hint = 工作区的拉取请求或合并请求合并后，自动归档该工作区。
# The Git pane's forge row: its label, then the line under it. Say that the host decides when it is left on automatic.
repo-settings-git-forge = 代码托管平台
repo-settings-git-forge-hint = 当主机地址无法判断时，此仓库所在的代码托管平台。自托管 GitLab 需要在此选择 GitLab，或已用 glab 登录。
# The forge row's choices: the name, then the line under it. Keep each short.
repo-settings-git-forge-auto = 自动
repo-settings-git-forge-auto-line = 根据主机判断
# Same as English.
repo-settings-git-forge-github = GitHub
repo-settings-git-forge-github-line = 拉取请求，通过 gh
# Same as English.
repo-settings-git-forge-gitlab = GitLab
repo-settings-git-forge-gitlab-line = 合并请求，通过 glab
repo-settings-git-forge-none = 无
repo-settings-git-forge-none-line = 没有拉取请求或合并请求
# The forge section's title in the Git pane.
repo-settings-forge = 代码托管平台
repo-settings-git-update-base = 合并后更新基准分支
repo-settings-git-update-base-hint = 合并后，快进本地基准分支。如果该分支有独立提交，则保留原样。
repo-settings-git-set-upstream = 推送时设置上游分支
repo-settings-git-set-upstream-hint = 在新工作区运行普通的 git push 会设置该分支的上游分支。
repo-settings-git-upstream-issues = 上游事项
repo-settings-git-upstream-issues-hint = 派生仓库使用原仓库的事项。
repo-settings-git-files-to-copy = 要复制的文件
repo-settings-git-files-to-copy-hint = 从检出目录复制到新工作区的忽略文件。请用逗号分隔匹配模式。

# What a text field shows while it is empty and has nothing to fall back to.
repo-settings-not-set = 未设置
# Branch from's first choice. $branch is the branch the layers below set.
repo-settings-branch-from-default = 默认（{ $branch }）
repo-settings-branch-from-default-hint = 使用 settings.toml 或 config.json 指定的分支。
repo-settings-branch-from-project-default = 项目的默认分支
repo-settings-branch-from-project-default-hint = 远程仓库指定的默认分支。
# The first choice of a switch a layer below may decide.
repo-settings-follow-on = 默认（开启）
repo-settings-follow-off = 默认（关闭）
repo-settings-follow = 默认
repo-settings-follow-hint = 使用 settings.toml、config.json 或默认值。
# A switch's own choices.
repo-settings-switch-on = 开启
repo-settings-switch-off = 关闭
repo-settings-switch-hint = 仅对此项目生效，不论 config.json 如何设置。
repo-settings-committed-switch-hint = 写入工作区的 settings.toml。

# The Scripts pane: the row that names the Workspace written to, then its line.
repo-settings-writes-to = 写入到
repo-settings-writes-to-hint = 变更写入所选工作区的 settings.toml。其分支合并后，变更才会应用到项目。

# A Workspace picker with none chosen.
repo-settings-choose-workspace = 选择工作区
# The default run script picker with none set.
repo-settings-no-default-script = 无
# A Workspace in that picker. $branch is its branch name; a long one is cut to 30 characters, so keep this short.
repo-settings-on-branch = 位于分支 { $branch }
# Title shown when there is no live Workspace to write scripts onto.
repo-settings-no-workspace-title = 没有可写入的工作区
# Why there is no Workspace to write to. Keep the `backticks` and the file name.
repo-settings-no-workspace = 脚本保存在工作区的 `.ensemblr/settings.toml` 中，分支合并后才会应用到项目。Ensemblr 不会写入项目本身的检出目录。
# Button: make a Workspace and stay here to write to it.
repo-settings-new-workspace = 创建工作区以保存脚本
# The same button while the Workspace is being made.
repo-settings-creating-workspace = 正在创建…
# Section title for the lifecycle scripts.
repo-settings-lifecycle = 生命周期
# The setup script's row: label, then the line under it.
repo-settings-setup = 初始化
repo-settings-setup-hint = 打开工作区时运行。如果依赖项没有变化，则跳过。
# The archive script's row: label, then the line under it.
repo-settings-archive = 归档
repo-settings-archive-hint = 归档工作区前运行。
# A command field's empty text.
repo-settings-no-command = 无命令
# The run mode row: label, then the line under it.
repo-settings-run-mode = 运行脚本的范围
repo-settings-run-mode-hint = 控制同一个运行脚本能否在多个工作区中同时运行。
# A run mode's name, then the line under it.
repo-settings-run-mode-concurrent = 同时在多个工作区运行
repo-settings-run-mode-concurrent-hint = 启动脚本时，其他工作区中的实例继续运行。
repo-settings-run-mode-nonconcurrent = 一次只在一个工作区运行
repo-settings-run-mode-nonconcurrent-hint = 启动脚本时，会停止该项目其他工作区中正在运行的运行脚本。
# The "run after setup" row: label, then the line under it.
repo-settings-auto-run = 初始化后运行
repo-settings-auto-run-hint = 初始化完成后启动默认运行脚本。

# Section title of the Run scripts list.
repo-settings-run-scripts = 运行脚本
# The line under that title. "Run tab" is the Dock's tab of that name.
repo-settings-run-scripts-line = 由底栏的「运行」标签页启动的命令。
# Shown when the Project has no run script yet.
repo-settings-no-run-scripts = 暂无运行脚本。
# A run script's line when it is the default and has places. $places is a comma-separated list of places.
repo-settings-run-script-default-available = 默认脚本。可在 { $places } 中运行。
# A run script's line when it is the default.
repo-settings-run-script-default = 默认脚本。
# A run script's line. $places is a comma-separated list of places.
repo-settings-run-script-available = 可在 { $places } 中运行。
# The default script's row: label, then the line under it.
repo-settings-default-script = 默认脚本
repo-settings-default-script-hint = 底栏优先启动此脚本，「初始化后运行」也会启动它。
# The icon picker's tooltip. $icon is the icon's name, such as "Shield check".
repo-settings-icon-tip = 图标：{ $icon }
# Remove a run script (a button's accessible label). $name is the script's name.
repo-settings-remove = 移除 { $name }
# The question before removing a run script. $name is the script's name.
repo-settings-remove-question = 移除 { $name }？
# The remove button.
repo-settings-remove-button = 移除
# Shown when a new script has no name.
repo-settings-needs-name = 请输入脚本名称。
# Shown when a new script has no command.
repo-settings-needs-command = 请输入脚本要运行的命令。
# Shown when a new script's name is already used.
repo-settings-name-taken = 已有同名运行脚本。
# Shown when a request is made while the computer that holds the Project isn't connected.
repo-settings-not-connected = 此项目所在的计算机未连接，未读取或保存任何内容。
# Shown when the settings file changed since it was read.
repo-settings-scripts-changed = 文件在读取后发生变化，未保存任何内容。请重新修改。
# The line under the question before removing a run script. Keep the file name.
repo-settings-remove-script-line = 此脚本将从项目的 settings.toml 中移除。你可以重新添加它。
# The new script's name field label.
repo-settings-new-name = 名称
# The new script's command field label.
repo-settings-new-command = 命令
# The button that adds the new script.
repo-settings-add = 添加
# The new script's row: label, then the line under it. "dev" is an example script name.
repo-settings-add-script = 添加运行脚本
repo-settings-add-script-hint = 输入名称（例如 dev）及要运行的命令。

# Settings file pane: the section about edits made in the checkout.
repo-settings-stranded-section = 检出目录中的修改
# The checkout's file has edits that are on no branch. Keep the `backticks` and the file name.
repo-settings-stranded = 检出目录中的 `.ensemblr/settings.toml` 有尚未纳入任何分支的修改。将修改发布到工作区，其分支合并后，这些修改就会应用到项目。
# Nothing is stranded in the checkout. Keep the `backticks` and the file name.
repo-settings-not-stranded = 检出目录中的 `.ensemblr/settings.toml` 与上次提交一致，没有可发布的修改。
# The Workspace picker's row here: label, then the line under it.
repo-settings-publish-to = 发布到
repo-settings-publish-to-hint = 接收检出目录中修改的工作区，其 settings.toml 将更新。
# Button: preview the merge.
repo-settings-preview = 预览合并

# Button: publish the checkout's edits onto a Workspace. $workspace is its name.
repo-settings-publish = 发布到 { $workspace }
# What the preview's diff is. $workspace is the Workspace's name. Keep the file name.
repo-settings-preview-heading = { $workspace } 的 settings.toml 将修改以下行：
# The merge changes nothing. $workspace is the Workspace's name.
repo-settings-nothing-to-merge = { $workspace } 已有这些设置，无需合并。
# The merge conflicts. $count is the number of conflicts, $workspace the Workspace's name.
repo-settings-conflicted = 合并有 { $count } 处冲突，两个文件都未修改。请手动编辑 { $workspace } 的文件。
# Published, with where the old file is. $workspace is the Workspace's name, $path where its file from before is kept. Keep the `backticks`.
repo-settings-published = 已发布到 { $workspace }。修改前的文件位于 `{ $path }`。
# The restore row: label, then the line under it.
repo-settings-restore = 恢复检出目录中的副本
repo-settings-restore-hint = 修改已安全保存到分支后，将检出目录中的文件恢复到上次提交的版本。
# The restore button.
repo-settings-restore-button = 恢复
# The question before restoring. Keep the `backticks` and the file name.
repo-settings-restore-question = 要将检出目录中的 `.ensemblr/settings.toml` 恢复到上次提交的版本吗？系统会先备份修改后的文件。
# The restore dialog's confirm button.
repo-settings-restore-confirm = 恢复
# The restore dialog's cancel button.
repo-settings-cancel = 取消
# Restored, with where the edited copy is. $path is that copy's path. Keep the `backticks`.
repo-settings-restored = 已恢复。检出目录中修改后的副本位于 `{ $path }`。

# Actions pane: the line over the prompts. Keep the file name.
repo-settings-actions-line = 你填写的文字仅影响自己的操作。团队使用 settings.toml 中的共享文字。
# Actions pane: the prompts' section title.
repo-settings-prompts = 操作提示词
# A prompt's label, then the line under it.
repo-settings-prompt-code-review = 代码审查
repo-settings-prompt-code-review-hint = 用于「审查」按钮。
repo-settings-prompt-create-pr = 创建拉取请求或合并请求
repo-settings-prompt-create-pr-hint = 用于「创建拉取请求或合并请求」。
repo-settings-prompt-fix-errors = 修复错误
repo-settings-prompt-fix-errors-hint = 用于「修复错误」。
repo-settings-prompt-resolve-conflicts = 解决冲突
repo-settings-prompt-resolve-conflicts-hint = 用于「解决冲突」。
repo-settings-prompt-branch-rename = 分支命名
repo-settings-prompt-branch-rename-hint = 指导智能体如何命名分支。
repo-settings-prompt-general = 每个新聊天
repo-settings-prompt-general-hint = 添加到此项目中每个新聊天的首条消息之前。
# The committed text's label. Keep the file name.
repo-settings-shared = 共享于 settings.toml
# The chip of a prompt whose committed text applies. Keep the file name.
repo-settings-from-settings-toml = 来自 settings.toml
# Where the shared text comes from instead, when it isn't committed. $source is a layer's name.
repo-settings-shared-from = 来自 { $source }
# Shown when a prompt has no shared text.
repo-settings-no-shared = 没有共享文字。

# The user's own text's label.
repo-settings-yours-label = 你的文字
# The user's own text's empty field.
repo-settings-yours-placeholder = 你为此操作填写的文字
# Says that the user's own text wins over the shared text.
repo-settings-yours-wins = 你的文字会替换共享文字，仅对你生效。

# Security pane: the section title.
repo-settings-permission-mode = 权限模式
# The line under it.
repo-settings-permission-line = 控制此项目的智能体在本机上无需询问即可执行哪些操作。工作区自身的权限模式优先。
# The choice that follows the lower layers. Keep the file name.
repo-settings-follow-config = 遵循 config.json
# The same choice naming the mode it gives now. $mode is a Permission mode's name.
repo-settings-follow-config-mode = 遵循 config.json：{ $mode }
repo-settings-follow-config-hint = config.json 为此项目指定的模式。
# A Permission mode's name, then the line under it.
repo-settings-mode-workspace-trusted = 信任工作区
repo-settings-mode-workspace-trusted-hint = 工作区内可直接操作，超出工作区范围须先征得同意。
repo-settings-mode-approval-required = 需要批准
repo-settings-mode-approval-required-hint = 每次写入均须先征得同意。
repo-settings-mode-read-only = 只读
repo-settings-mode-read-only-hint = 智能体无法修改内容。

# Environment pane: the variables in effect.
repo-settings-variables-in-effect = 当前生效
# The line under them.
repo-settings-variables-in-effect-line = 显示此项目的智能体、运行脚本和终端收到的变量及其来源。
# Shown when the Project has no variables.
repo-settings-no-variables = 此项目没有变量。
# A variable that is the user's own.
repo-settings-variable-yours = 你的设置
# A variable's source. $source is a layer's name.
repo-settings-variable-from = 来自 { $source }
# A variable's source when a higher layer hides the user's own. $from is the text of the source above.
repo-settings-variable-shadowed = { $from }，优先于你的设置
# The user's own variables, as a section title.
repo-settings-yours = 你的设置
# The line under them. Keep NAME=value and the file names as they are.
repo-settings-yours-line = 每行一个 NAME=value，仅用于本机上的此项目。同名变量的优先级依次为 settings.toml、此处的值、config.json。
# A line that isn't NAME=value. $line is its number. Keep NAME=value as it is.
repo-settings-bad-variable = 第 { $line } 行不符合 NAME=value 格式。名称只能包含字母、数字和下划线。未保存任何内容。
