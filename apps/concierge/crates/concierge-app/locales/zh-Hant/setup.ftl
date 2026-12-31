## Setup: the cards for Claude Code, Codex and Muse Code, installing and signing in, and Computer use's prompt and overlay.

# Status on a harness card: found, but Concierge has to restart to check it.
setup-status-found = 已找到

# Status on a harness card.
setup-status-not-installed = 未安裝

# Status on a harness card.
setup-status-not-signed-in = 未登入

# Status on a harness card.
setup-status-signed-in = 已登入

# Status on a harness card when the check couldn't tell.
setup-status-unknown = 未知

# Detail under the Found status.
setup-detail-checks-after-restart = Concierge 重新啟動後會檢查

# Detail on a harness card. $version is a version number such as 2.1.296.
setup-detail-version = 版本 { $version }

# Shown while an install runs. $harness is Claude Code, Codex or Muse Code.
setup-fix-installing = 正在安裝 { $harness }…

# Shown while signing in happens in the browser.
setup-fix-finish-signing-in = 請在瀏覽器中完成登入。

# Shown for a moment while a sign-in with a code asks for that code.
setup-fix-getting-code = 正在取得登入代碼…

# Over the one-time code of a sign-in. The page opens with the button under it.
setup-fix-enter-code = 在頁面上輸入此代碼：

# Button that opens the page that takes the code, in the browser.
setup-fix-open-page = 開啟頁面

# Headline when an install failed.
setup-fix-install-failed = 安裝未完成。

# Primary install button.
setup-fix-install = 安裝

# Second install button. It says only how it differs from the first.
setup-fix-use-homebrew = 使用 Homebrew

# Where no install button is offered. $harness is Claude Code, Codex or Muse Code.
setup-fix-guide = { $harness } 有多種安裝方式。請依照指南完成安裝，Concierge 就會繼續設定。

# Button that opens the setup guide in the browser.
setup-fix-open-guide = 開啟設定指南

# Primary sign-in button.
setup-fix-sign-in = 登入

# Second sign-in button for Claude Code.
setup-fix-use-console = 使用 Console 帳號

# Tooltip on that button.
setup-fix-use-console-tip = 需要 Anthropic Console 帳號，不適用訂閱方案

# Headline when signing in failed.
setup-fix-sign-in-failed = 登入未完成。請重試。

# Button that stops a running install.
setup-fix-stop = 停止

# Button that cancels a running sign-in.
setup-fix-cancel = 取消

# Button that closes the output of a run.
setup-fix-hide-details = 隱藏詳細資料

# Button that opens the output of a run.
setup-fix-show-details = 顯示詳細資料

# Under a sign-in that runs in the browser. The command shows below it.
setup-fix-browser-didnt-open = 瀏覽器沒開啟嗎？可改在終端機執行：

# Over the command of a failed run.
setup-fix-or-run-in-terminal = 也可在終端機執行：

# Shown in an output box with no lines.
setup-fix-nothing-printed = 尚無輸出。

# The keys that stop Computer use on Linux, before the desktop names its own. Shown inside a sentence.
setup-kill-switch-default-linux = Ctrl+Alt+Shift+Esc（若未變更）

# The keys that stop Computer use on macOS. Shown inside a sentence.
# Same as English.
setup-kill-switch-default-macos = Control-Option-Shift-Escape

# Title of the Computer use consent prompt. $agent is Claude or Codex.
setup-computer-use-question = 要允許 { $agent } 使用你的電腦嗎？

# Body of the consent prompt. $title is the Task's title, $agent is Claude or Codex.
setup-computer-use-body = 「{ $title }」要求電腦操作。在這一輪結束前，{ $agent } 可以查看螢幕、移動指標，並在應用程式中按一下和輸入文字。

# The overlay's line while Computer use runs. $agent is Claude or Codex, $title the Task's title.
setup-computer-use-overlay-line = { $agent } 正在為「{ $title }」使用你的電腦

# Under the consent prompt. $kill_switch names the keys that stop it.
setup-computer-use-bar-note = 操作期間，螢幕頂端會持續顯示控制列。按下「停止」或 { $kill_switch } 即可結束。

# Button on the consent prompt.
setup-computer-use-deny = 不允許

# Button on the consent prompt.
setup-computer-use-allow = 允許本輪操作

# Hint on the overlay. $kill_switch names the keys that stop it.
setup-computer-use-overlay-hint = 按下「停止」或 { $kill_switch } 即可結束。

# Button on the overlay that stops Computer use. Keep it short.
setup-computer-use-stop = 停止
