## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = 欢迎使用 Ensemblr
onboarding-title-harness = 选择智能体
onboarding-title-forge = { $forge ->
    [github] 设置 GitHub
    [gitlab] 设置 GitLab
   *[other] 设置 GitHub 和 GitLab
}
onboarding-title-linear = 连接 Linear
onboarding-title-ready = 准备就绪

# The sentence under a step's title.
onboarding-line-welcome = 每个智能体都在自己的工作区中运行。你想如何开始？
onboarding-line-harness = Ensemblr 使用你已有的智能体程序。安装并登录其中一个即可。
onboarding-line-forge = { $forge ->
    [github] Ensemblr 使用 git 和 gh 克隆仓库，并在工作区中创建拉取请求。请安装两者，并登录 gh。
    [gitlab] Ensemblr 使用 git 和 glab 克隆仓库，并在工作区中创建合并请求。请安装两者，并登录 glab。
   *[other] Ensemblr 使用 git、gh 和 glab 克隆仓库，并在工作区中创建拉取请求和合并请求。请安装它们并完成登录。
}
# The forge step's question, over its choice.
onboarding-forge-label = 你的仓库存放在哪里？
# The forge step's choices: the forge to set up. "Both" sets up GitHub and GitLab.
# Same as English.
onboarding-forge-github = GitHub
# Same as English.
onboarding-forge-gitlab = GitLab
onboarding-forge-both = 两者都有
onboarding-line-linear = 这一步可跳过。连接后，智能体可以读取并更新自己负责的事项。
onboarding-line-ready = 以下是当前设置。稍后可在设置中更改。

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = 第 { $number } 步，共 { $of } 步

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = 已就绪 { $resolved } 项，共 { $of } 项
# A start card's title. $forge is the forge picked on the forge step: github, gitlab, or other when none or both.
onboarding-start-forge = { $forge ->
    [github] 打开 GitHub 项目
    [gitlab] 打开 GitLab 项目
   *[other] 打开托管项目
}

onboarding-start-folder = 打开项目
onboarding-start-new = 快速开始

# The line under a start card's title.
onboarding-start-line-github = 克隆你自己的仓库，也可通过 URL 克隆其他仓库。
onboarding-start-line-folder = 直接使用本机已检出的仓库。
onboarding-start-line-new = 为你创建一个新的私有仓库。
# Ready's primary button for the start picked. $forge is the forge picked on the forge step: github, gitlab, or other when both.
onboarding-perform-forge = { $forge ->
    [github] 打开 GitHub 项目
    [gitlab] 打开 GitLab 项目
   *[other] 克隆项目
}

onboarding-perform-folder = 打开文件夹
onboarding-perform-new = 创建项目

# Ready's primary button when no start was picked: finishes the wizard.
onboarding-open-ensemblr = 打开 Ensemblr

# Footer button: goes back a step.
onboarding-back = 返回
# Footer button: defers a step.
onboarding-later = 稍后设置
# Footer button: runs the checks again.
onboarding-check-again = 重新检查
# Footer button: goes on.
onboarding-continue = 继续
# Welcome's one way out: finishes the wizard at once, leaving every step. Settings opens it again.
onboarding-skip = 暂时跳过

# Why Continue is off on the agent step. Sits beside "Do this later".
onboarding-blocked-harness = 请先设置一个智能体。
# Why Continue is off on the forge step. $forge is the forge picked: github, gitlab, or other when both.
onboarding-blocked-forge = { $forge ->
    [github] 请先安装 git 和 gh，并登录 GitHub。
    [gitlab] 请先安装 git 和 glab，并登录 GitLab。
   *[other] 请先安装 git、gh 和 glab，并登录 GitHub 和 GitLab。
}

# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = 尚未检查
onboarding-state-running = 正在检查…
onboarding-state-passed = 就绪

# What an agent card says when its program isn't there.
onboarding-no-program = 在 PATH 中未找到

# A fix's button; keep it short. Copy puts a command on the clipboard.
onboarding-fix-copy = 复制
onboarding-fix-open-guide = 打开指南
onboarding-fix-open-settings = 打开设置
onboarding-fix-open-file = 打开文件

# Linear's row name on its step.
# Same as English.
onboarding-linear = Linear
# What a disconnected Linear row says.
onboarding-linear-later = 立即连接，也可稍后在设置中连接。
# Linear, connected.
onboarding-connected = 已连接
# Linear, not connected.
onboarding-not-connected = 未连接

# A gated step's name in Ready's summary.
onboarding-summary-harness = 智能体
onboarding-summary-forge = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] GitHub 和 GitLab
}
# Same as English.
onboarding-summary-linear = Linear

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = { $harness } 已就绪。
# Forge step resolved, in Ready's summary.
onboarding-done-forge = 已登录。
# Linear step resolved, in Ready's summary.
onboarding-done-linear = 已连接。
# Any other step resolved, in Ready's summary.
onboarding-done-other = 已设置。

# Ready's title while no agent can start yet.
onboarding-almost-ready = 即将就绪

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = 请先安装并登录至少一个智能体程序，才能启动智能体。
# $forge is the forge picked on the forge step: github, gitlab, or other when both.
onboarding-consequence-pull-requests = { $forge ->
    [github] 登录 GitHub 后才能使用拉取请求功能。
    [gitlab] 登录 GitLab 后才能使用合并请求功能。
   *[other] 登录 GitHub 和 GitLab 后才能使用拉取请求和合并请求功能。
}
onboarding-consequence-issues = 工作区将无法关联 Linear 事项。

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = 打开

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = 连接 Linear 前，请先在设置中选择机密存储方式。
