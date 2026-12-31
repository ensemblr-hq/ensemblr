## Setup: each check's name, its pill and problem, its fix buttons, the footer's rollup, and the wizard's two project dialogs (Clone GitHub repo, Create Project).

# A setup check's name, in Setup, Diagnostics and the wizard.
# Same as English.
setup-name-config = config.json
setup-name-store = Ensemblr 的存储
setup-name-root = 根文件夹
setup-name-shell = 登录 Shell
setup-name-keyring = 密钥环
# Same as English.
setup-name-git = Git
# Same as English.
setup-name-forge-installed = { $forge ->
    [gitlab] GitLab CLI
   *[other] GitHub CLI
}
setup-name-forge-signed-in = { $forge ->
    [gitlab] GitLab 登录
   *[other] GitHub 登录
}
# Same as English.
setup-name-linear = Linear

# The name of Ensemblr's built-in test agent, shown where a Harness is named.
setup-harness-fake = 测试智能体

# A check's state, as its pill says it. Keep each pill short.
setup-state-pending = 未检查
setup-state-running = 正在检查
setup-state-passed = 就绪
setup-state-failed = 需要修复

# A check's problem in a pill's few words, the same in Setup, Diagnostics and the wizard. Keep each short.
setup-word-config-unparseable = 无法读取
setup-word-root = 无法使用
setup-word-root-shared = 文件夹已被占用
setup-word-shell-fallback = 默认 PATH
setup-word-low-disk = 空间不足
setup-word-keyring-unavailable = 未响应
setup-word-keyring-fallback = 保存在文件中
setup-word-not-installed = 未安装
setup-word-git-old = 版本过旧，不支持工作树
setup-word-too-old = 版本过旧
setup-word-not-signed-in = 未登录
setup-word-not-connected = 未连接
setup-word-linear-reconnect = 需要重新登录
setup-word-timed-out = 未响应
setup-word-exited = 失败

# A Harness check's problem in a pill's few words. Keep each short.
setup-word-harness-not-executable = 无法运行
setup-word-harness-version-unreadable = 版本未知
setup-word-harness-no-models = 没有模型

# A Harness that runs on a version older than any Ensemblr was tested with: muted, the same words in Setup, Diagnostics and Settings › Harnesses.
setup-untested = 可用 · 版本未经测试

# The tooltip of the small mark beside a Harness whose version is newer than any Ensemblr was tested with. Reassuring: the Harness is Ready.
setup-newer = 此版本比 Ensemblr 测试过的版本还要新。它应该可以正常使用，但 Ensemblr 可能无法完全支持部分新功能。

# A Harness that answered but whose models couldn't be read, under its name in Setup and on the onboarding card.
setup-models-unreadable = 程序已响应，但 Ensemblr 无法读取其模型。
# The pill of that Harness: quiet, as the footer says it. Keep it short.
setup-models-unreadable-state = 无法读取模型
# What Check again does for it, the line after that sentence.
setup-models-unreadable-next = 重新检查会再次向程序查询模型。

# The line over a sign-in command for a Workspace on another Environment, whose daemon this computer's Sign in can't reach. $environment is the Environment's name.
setup-run-on = 请在 { $environment } 上运行：

# What a check that passed found, when it says nothing else.
setup-passed-config = 读取正常。
setup-passed-store = 已打开。
setup-passed-root = Ensemblr 可以在这里保存克隆的仓库和工作区。
setup-passed-shell = 每个智能体都能使用登录 Shell 的 PATH。
setup-passed-keyring = 机密保存在系统密钥环中。
setup-passed-installed = 已安装。
# $forge is the forge the CLI is for: github, gitlab or other.
setup-passed-forge-signed-in = { $forge ->
    [gitlab] 已登录 GitLab。
   *[other] 已登录 github.com。
}
setup-passed-harness = 已安装并登录。
setup-passed-linear = 已连接。

# What a pending check waits for.
setup-pending-later = 将在后续版本中提供。
setup-pending-not-checked = 尚未检查。

# What a check that warns or fails found. $line and $column say where config.json stopped reading.
setup-problem-config-unparseable = 无法解析 config.json（第 { $line } 行，第 { $column } 列）。修复前，Ensemblr 将使用上次可用的副本。
# $dirs names the managed folders, such as "repos/ and workspaces/"; $count is how many there are.
setup-problem-root-shared = { $count } 个目录（{ $dirs }）中已有内容。其他 Ensemblr 实例可能正在使用这里。
setup-problem-shell-fallback = 无法读取登录 Shell 的 PATH，智能体将使用 Ensemblr 自带的 PATH。
# $free is a size such as "1.5 GB".
setup-problem-low-disk = Ensemblr 的存储位置仅剩 { $free } 可用空间。
setup-problem-keyring-unavailable = 系统密钥环未响应。
setup-problem-keyring-fallback = 按你的设置，机密保存在 Ensemblr 自己的文件中。
# $version is the installed Git version; $major and $minor the oldest one that works.
setup-problem-git-old = Git { $version } 低于 { $major }.{ $minor }，无法将子工作树合并回根工作树。
setup-problem-git-missing = 尚未安装 Git。Ensemblr 需要 Git 来管理工作区。
# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-missing = { $forge ->
    [gitlab] 尚未安装 GitLab CLI（glab），无法使用合并请求功能。
   *[other] 尚未安装 GitHub CLI（gh），无法使用拉取请求功能。
}
# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-signed-out = { $forge ->
    [gitlab] GitLab CLI 尚未登录，登录后才能使用合并请求功能。
   *[other] GitHub CLI 尚未登录，登录后才能使用拉取请求功能。
}
# $hosts lists the GitLab hosts a Project needs glab to be signed in to, such as "gitlab.com, git.acme.dev".
setup-problem-glab-signed-out-hosts = GitLab CLI 尚未登录 { $hosts }，登录后才能在那里使用合并请求功能。
# $minimum is the oldest glab version that works, such as 1.122.0.
setup-problem-glab-old = glab 的版本低于 { $minimum }，而这是 Ensemblr 能读取登录账户的最低版本。请用 Homebrew 或从 GitLab 的安装页面更新它。
setup-problem-linear-not-connected = 尚未连接任何 Linear 账户。
setup-problem-linear-reconnect = 有 { $count } 个 Linear 账户需要重新连接。
setup-problem-timed-out = 10 秒内未收到响应。
# $status is the exit status of the check's command.
setup-problem-exited = 检查命令执行失败，状态码为 { $status }。
setup-problem-exited-unknown = 无法运行检查。

# A Harness check's problem, as a sentence.
setup-harness-problem-not-installed = 未安装。
# $path is where Ensemblr looked for the program.
setup-harness-problem-not-executable = 无法运行 { $path }。
setup-harness-problem-version-unreadable = 程序已运行，但未报告版本。
setup-harness-problem-not-signed-in = 未登录。
setup-harness-problem-no-models = 该程序未提供 Ensemblr 可运行的模型。
setup-harness-problem-probe-timed-out = 未及时响应。
setup-harness-problem-untested = Ensemblr 尚未测试版本 { $version }。

# A Harness older than Ensemblr can run, under its name. version: the oldest that works.
setup-harness-problem-too-old = Ensemblr 需要 { $version } 或更高版本。

# The managed folders, named, when there are none.
setup-managed-none = 此文件夹
# The managed folders, named, when there are two or more. $rest is the earlier names joined by commas, $last the final name.
setup-managed-list = { $rest }和{ $last }

# A fix's button: runs a command the user copies. Keep it short.
setup-fix-run-in-terminal = 在终端中运行
# Says where a sign-in's terminal opened. $workspace is the Workspace's name.
setup-fix-terminal-started = 在「{ $workspace }」中打开底栏，以完成登录。
# A fix's button: opens a page of instructions. Keep it short.
setup-fix-open-instructions = 打开说明
# A fix's button; $pane is a Settings pane's name. Keep it short.
setup-fix-open-pane = 打开{ $pane }
# A fix's button: opens config.json in the editor. Keep it short.
setup-fix-open-config = 打开 config.json
# A fix's button: picks a program from disk. Keep it short.
setup-fix-choose-program = 选择程序
# A fix's button: picks another root folder. Keep it short.
setup-fix-choose-root = 选择其他文件夹

# The toast after a fix's command was copied.
setup-copied = 已复制。请在终端中运行，然后重新检查。
# Runs one check again. Keep it short.
setup-retry = 重新检查
# Diagnostics' one button that runs every check again. Keep it short.
setup-check-all = 重新检查全部
# Under a command a fix offers.
setup-run-then-check = 请在终端中运行以下命令，然后选择「重新检查」：

# A fact under a check: a version. $version is the version number.
setup-fact-version = 版本 { $version }
# A fact under a check: the account a tool is signed in as.
setup-fact-account = 已登录：{ $account }
# One GitLab account in a signed-in row. $user is the login, $host the host such as gitlab.com.
setup-fact-host-account = { $host } 上的 { $user }
# A GitLab host glab is signed in to when it didn't say the user. $host is the host.
# Same as English.
setup-fact-host = { $host }
# A GitLab host whose token comes from the environment. $host is the host, $variable the variable's name, such as GITLAB_TOKEN.
setup-fact-host-environment = { $host }，来自 { $variable }
# The same with the login. $user is the login.
setup-fact-host-account-environment = { $host } 上的 { $user }，来自 { $variable }

# A size in bytes; $value is a whole number.
setup-bytes-plain = { $value } 字节
# A size in a larger unit; $value is a number such as 15 or 1.5, $unit is KB, MB, GB or TB.
# Same as English.
setup-bytes-unit = { $value } { $unit }

# The footer popover's setup line while checks run.
setup-summary-checking = 正在检查设置…
# The footer popover's setup line when everything is fine.
setup-summary-ready = 设置完成，可以开始使用
# The footer popover's setup line when something deserves a look.
setup-summary-looking = 已就绪，有 { $count } 项需要查看
# The footer popover's setup line when no agent works.
setup-summary-not-ready = 尚无就绪的智能体

# The popover's heading over the checks.
setup-heading = 设置检查
# Opens Settings → Diagnostics.
setup-open-diagnostics = 打开诊断
# Opens Settings.
setup-settings = 设置

# The toast after the diagnostics bundle was copied. $path is where it was saved.
setup-bundle-copied = 已复制诊断包，并保存到 { $path }。
# Shows the saved bundle in its folder.
setup-show-in-folder = 在文件夹中显示

## The wizard's project dialogs (phase 15 §1.6).

# Its Location row.
setup-location = 位置
# Where a clone or a new project goes when no folder was chosen and the root isn't known yet.
setup-default-folder = Ensemblr 的 repos 文件夹
# Picks another folder. Keep it short.
setup-browse = 浏览
# The clone dialog's confirm button. Keep it short.
setup-clone = 克隆仓库
# Its confirm button while the clone runs. Keep it short.
setup-cloning = 正在克隆…
# The clone dialog closed while its clone runs.
setup-clone-goes-on = 仍在克隆。完成后会打开第一个工作区。
# Create project closed while the Project is made.
setup-create-goes-on = 仍在创建项目。项目就绪后会打开第一个工作区。
# Recent repos while the daemon is away.
setup-recent-offline = Ensemblr 重新连接后，你的仓库将在此显示。
# The row that clones what was typed. $repository is the text typed.
setup-clone-typed = 克隆 { $repository }
# The pill of a private repository. Keep it short.
setup-private = 私有

# Quick start's title.
setup-quick-start-title = 创建项目
# Quick start's one line.
setup-quick-start-note = 创建本地文件夹，并初始化新的 Git 仓库。
# Its name field's label.
setup-name = 项目名称
# The name field's placeholder.
# Same as English.
setup-name-placeholder = my-new-project
# Its parent folder row.
setup-parent = 上级文件夹
# The Environment picker's tooltip in the flows that add a Project.
setup-environment-tip = 选择存放项目的计算机
# Quick start's line when asking `gh` for the owners failed. $why is the reason `gh` gave.
setup-kept-local = 项目将保留在本机：{ $why }
# Its confirm button. Keep it short.
setup-create = 创建
# The Create button while the repository is made. Keep it short.
setup-creating = 正在创建…
# Why an organization can't take a new repository: no access. Keep it short.
setup-blocked-no-access = 无访问权限
# Why an organization can't take a new repository: only owners may. Keep it short.
setup-blocked-owners-only = 仅限所有者
# A GitHub account the user owns, among the owners. $login is the account.
setup-owner-you = { $login }（你）

# A fact under a forge CLI's check: its git protocol, https or ssh. $protocol is it in capitals.
setup-fact-git-protocol = Git 协议 { $protocol }

# Same as English.
setup-name-kaneo = Kaneo
setup-passed-kaneo = 已连接
setup-word-kaneo-reconnect = 需要重新连接
setup-word-kaneo-spec-refused = 规范被拒绝
setup-word-kaneo-unreachable = 无法访问
setup-word-kaneo-key-ambiguous = 键不唯一
setup-problem-kaneo-not-connected = Kaneo 为可选项。请在设置 › 集成中连接账户。
setup-problem-kaneo-reconnect = 请在设置 › 集成中重新连接 Kaneo 账户。
setup-problem-kaneo-spec-refused = 此 Kaneo 实例缺少必要的 API 操作。从 v2.29.3 起支持。
setup-problem-kaneo-unreachable = 无法访问 Kaneo。请检查地址后重试。
setup-problem-kaneo-key-ambiguous = 多个 Kaneo 项目使用键 { $key }。请在设置 › { settings-rows-repository } › { settings-pane-issues } 中选择你要的那个项目。
