## Setup: the cards for Claude Code, Codex and Muse Code, installing and signing in, and Computer use's prompt and overlay.

# Status on a harness card: found, but Concierge has to restart to check it.
setup-status-found = 已找到

# Status on a harness card.
setup-status-not-installed = 未安装

# Status on a harness card.
setup-status-not-signed-in = 未登录

# Status on a harness card.
setup-status-signed-in = 已登录

# Status on a harness card when the check couldn't tell.
setup-status-unknown = 未知

# Detail under the Found status.
setup-detail-checks-after-restart = Concierge 重启后检查

# Detail on a harness card. $version is a version number such as 2.1.296.
setup-detail-version = 版本 { $version }

# Shown while an install runs. $harness is Claude Code, Codex or Muse Code.
setup-fix-installing = 正在安装 { $harness }…

# Shown while signing in happens in the browser.
setup-fix-finish-signing-in = 请在浏览器中完成登录。

# Shown for a moment while a sign-in with a code asks for that code.
setup-fix-getting-code = 正在获取登录代码…

# Over the one-time code of a sign-in. The page opens with the button under it.
setup-fix-enter-code = 在页面中输入此代码：

# Button that opens the page that takes the code, in the browser.
setup-fix-open-page = 打开页面

# Headline when an install failed.
setup-fix-install-failed = 安装未完成。

# Primary install button.
setup-fix-install = 安装

# Second install button. It says only how it differs from the first.
setup-fix-use-homebrew = 使用 Homebrew

# Where no install button is offered. $harness is Claude Code, Codex or Muse Code.
setup-fix-guide = { $harness } 有多种安装方式。请按指南操作，安装完成后 Concierge 会继续设置。

# Button that opens the setup guide in the browser.
setup-fix-open-guide = 打开设置指南

# Primary sign-in button.
setup-fix-sign-in = 登录

# Second sign-in button for Claude Code.
setup-fix-use-console = 使用 Console 账户

# Tooltip on that button.
setup-fix-use-console-tip = 使用 Anthropic Console 账户登录，无需使用订阅账户

# Headline when signing in failed.
setup-fix-sign-in-failed = 登录未完成，请重试。

# Button that stops a running install.
setup-fix-stop = 停止

# Button that cancels a running sign-in.
setup-fix-cancel = 取消

# Button that closes the output of a run.
setup-fix-hide-details = 隐藏详情

# Button that opens the output of a run.
setup-fix-show-details = 显示详情

# Under a sign-in that runs in the browser. The command shows below it.
setup-fix-browser-didnt-open = 如果浏览器未打开，请在终端运行此命令：

# Over the command of a failed run.
setup-fix-or-run-in-terminal = 也可以在终端运行：

# Shown in an output box with no lines.
setup-fix-nothing-printed = 暂无输出。

# The keys that stop Computer use on Linux, before the desktop names its own. Shown inside a sentence.
setup-kill-switch-default-linux = 若未更改，则为 Ctrl+Alt+Shift+Esc

# The keys that stop Computer use on macOS. Shown inside a sentence.
# Same as English.
setup-kill-switch-default-macos = Control-Option-Shift-Escape

# Title of the Computer use consent prompt. $agent is Claude or Codex.
setup-computer-use-question = 允许 { $agent } 操作你的计算机吗？

# Body of the consent prompt. $title is the Task's title, $agent is Claude or Codex.
setup-computer-use-body = 「{ $title }」请求计算机操作权限。本轮结束前，{ $agent } 可以查看屏幕、移动指针，并在应用中点击和输入。

# The overlay's line while Computer use runs. $agent is Claude or Codex, $title the Task's title.
setup-computer-use-overlay-line = { $agent } 正在为「{ $title }」操作你的计算机

# Under the consent prompt. $kill_switch names the keys that stop it.
setup-computer-use-bar-note = 操作期间，屏幕顶部会一直显示控制栏。点击「停止」或按 { $kill_switch } 可结束操作。

# Button on the consent prompt.
setup-computer-use-deny = 不允许

# Button on the consent prompt.
setup-computer-use-allow = 允许本轮操作

# Hint on the overlay. $kill_switch names the keys that stop it.
setup-computer-use-overlay-hint = 点击「停止」或按 { $kill_switch } 可结束操作。

# Button on the overlay that stops Computer use. Keep it short.
setup-computer-use-stop = 停止
