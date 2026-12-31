## Install and Sign-in fixes: their buttons, the line under them, what a run in progress says and how a failure reads.

# The main button of an Install. Keep it short.
fixes-install = 安装

# The main button of an install, when the program is there but too old.
fixes-update = 更新
# The main button of a Sign-in. Keep it short.
fixes-sign-in = 登录
# The main button of a Sign-in the user already has. Keep it short.
fixes-sign-in-again = 重新登录
# The button of Claude Code's second way to sign in: an Anthropic Console account.
fixes-use-console = 使用 Console 账户
# Ends a run. Keep it short.
fixes-stop = 停止
# Starts a failed run again. Keep it short.
fixes-try-again = 重试
# Clears a failed run. Keep it short.
fixes-dismiss = 忽略
# Opens the page the code goes to. Keep it short.
fixes-open-page = 打开页面
# Under a failure's last lines; a command in a terminal follows.
fixes-run-yourself = 也可在终端中运行：
# Over a code to type on a page; the code follows.
fixes-code-head = 在页面中输入此代码：
# The empty output of a run that printed nothing yet.
fixes-no-output = 尚无输出。
# The account a Harness is signed in as. $account is its name.
fixes-signed-in-as = 已登录为 { $account }

# The button of a way that isn't the first. $from names the package manager or the place the daemon uses.
fixes-use-from = 使用 { $from }

# What a run says while it goes on: Git's installer is open in a window.
fixes-working-git-installer = 正在等待 macOS 安装程序。请在打开的窗口中完成安装。
# What an install run says while it goes on.
fixes-working-installing = 正在安装…
# What an update of a program that is too old says while it goes on.
fixes-working-updating = 正在更新…
# What a sign-in run says before the browser opens.
fixes-working-starting-sign-in = 正在启动登录…
# What a sign-in run says while it waits for the browser.
fixes-working-finish-signing-in = 请在浏览器中完成登录。
# The same, for a named program. $name is the Harness's name or GitHub.
fixes-working-finish-signing-in-to = 请在浏览器中完成 { $name } 的登录。

# The line under a way's buttons: Git's install opens Apple's installer.
fixes-says-install-git = 打开 Apple 的命令行工具安装程序
# The line under a way's buttons: a forge's CLI through Homebrew. $forge is the forge: github, gitlab or other.
fixes-says-install-forge-homebrew = { $forge ->
    [gitlab] 通过 Homebrew 安装 glab
   *[other] 通过 Homebrew 安装 gh
}
# The line under a way's buttons: a forge's CLI from its releases. $forge is the forge: github, gitlab or other.
fixes-says-install-forge = { $forge ->
    [gitlab] 从 GitLab 的发布页面下载 glab 并验证签名
   *[other] 从 GitHub 的发布页面下载 gh 并验证签名
}
# The line under a way's buttons: a Harness through Homebrew. $cask is the cask's name.
fixes-says-install-harness-homebrew = 通过 Homebrew 安装 { $cask }
# The line under a way's buttons: Codex's own installer.
fixes-says-install-codex = 运行 chatgpt.com 提供的 OpenAI 安装程序
# What Install does for Muse Code: whose installer it runs, and from where.
fixes-says-install-muse = 运行 dev.meta.ai 提供的 Meta 安装程序
# The line under a way's buttons: Claude Code's own installer.
fixes-says-install-claude-code = 运行 claude.ai 提供的 Anthropic 安装程序
# The line under a way's buttons: another Harness's own installer. $harness is its name.
fixes-says-install-harness = 运行 { $harness } 的安装程序
# The line under a way's buttons: a forge's CLI sign-in. $forge is the forge: github, gitlab or other.
fixes-says-sign-in-forge = { $forge ->
    [gitlab] 在浏览器中打开 GitLab CLI 登录页面
   *[other] 在浏览器中打开 GitHub CLI 登录页面
}
# The line under a way's buttons: Claude Code's Console sign-in.
fixes-says-sign-in-console = 使用 Anthropic Console 账户，而非订阅
# The line under a way's buttons: a Harness's sign-in. $harness is its name.
fixes-says-sign-in-harness = 在浏览器中打开 { $harness } 的登录页面
# What Sign in does for Muse Code: a code shows here, and the user enters it on Meta's page.
fixes-says-sign-in-muse = 显示一个代码，需在 Meta 的页面中输入
# The line over one GitLab host's sign-in command in Setup. $host is the host, such as gitlab.com.
fixes-sign-in-host = 登录 { $host }
# The tooltip of Run in a terminal on a GitLab host's sign-in: glab asks how to sign in there, so Ensemblr never sees the token.
fixes-says-sign-in-terminal = 打开终端并输入 glab 的登录命令。你在终端中选择浏览器、代码或令牌方式。
# Under a GitLab sign-in command while no Workspace is open to run it in.
fixes-terminal-needs-workspace = 复制该命令并在你自己的终端中运行，或打开一个此电脑上的工作区在此运行。
