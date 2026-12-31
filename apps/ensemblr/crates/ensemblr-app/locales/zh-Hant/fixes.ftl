## Install and Sign-in fixes: their buttons, the line under them, what a run in progress says and how a failure reads.

# The main button of an Install. Keep it short.
fixes-install = 安裝

# The main button of an install, when the program is there but too old.
fixes-update = 更新
# The main button of a Sign-in. Keep it short.
fixes-sign-in = 登入
# The main button of a Sign-in the user already has. Keep it short.
fixes-sign-in-again = 重新登入
# The button of Claude Code's second way to sign in: an Anthropic Console account.
fixes-use-console = 使用 Console 帳號
# Ends a run. Keep it short.
fixes-stop = 停止
# Starts a failed run again. Keep it short.
fixes-try-again = 重試
# Clears a failed run. Keep it short.
fixes-dismiss = 關閉
# Opens the page the code goes to. Keep it short.
fixes-open-page = 開啟頁面
# Under a failure's last lines; a command in a terminal follows.
fixes-run-yourself = 也可在終端機中執行：
# Over a code to type on a page; the code follows.
fixes-code-head = 在頁面上輸入此代碼：
# The empty output of a run that printed nothing yet.
fixes-no-output = 尚無輸出。
# The account a Harness is signed in as. $account is its name.
fixes-signed-in-as = 已以 { $account } 身分登入

# The button of a way that isn't the first. $from names the package manager or the place the daemon uses.
fixes-use-from = 使用 { $from }

# What a run says while it goes on: Git's installer is open in a window.
fixes-working-git-installer = 正在等候 macOS 安裝程式。請在開啟的視窗中完成安裝。
# What an install run says while it goes on.
fixes-working-installing = 正在安裝…
# What an update of a program that is too old says while it goes on.
fixes-working-updating = 正在更新…
# What a sign-in run says before the browser opens.
fixes-working-starting-sign-in = 正在啟動登入…
# What a sign-in run says while it waits for the browser.
fixes-working-finish-signing-in = 請在瀏覽器中完成登入。
# The same, for a named program. $name is the Harness's name or GitHub.
fixes-working-finish-signing-in-to = 請在瀏覽器中完成 { $name } 的登入。

# The line under a way's buttons: Git's install opens Apple's installer.
fixes-says-install-git = 開啟 Apple 的命令列工具安裝程式
# The line under a way's buttons: a forge's CLI through Homebrew. $forge is the forge: github, gitlab or other.
fixes-says-install-forge-homebrew = { $forge ->
    [gitlab] 透過 Homebrew 執行 glab formula
   *[other] 透過 Homebrew 執行 gh formula
}
# The line under a way's buttons: a forge's CLI from its releases. $forge is the forge: github, gitlab or other.
fixes-says-install-forge = { $forge ->
    [gitlab] 從 GitLab 發佈頁面下載 glab 並檢查其簽章
   *[other] 從 GitHub 發佈頁面下載 gh 並檢查其簽章
}
# The line under a way's buttons: a Harness through Homebrew. $cask is the cask's name.
fixes-says-install-harness-homebrew = 透過 Homebrew 執行 { $cask } cask
# The line under a way's buttons: Codex's own installer.
fixes-says-install-codex = 執行 chatgpt.com 提供的 OpenAI 安裝程式
# What Install does for Muse Code: whose installer it runs, and from where.
fixes-says-install-muse = 執行 dev.meta.ai 提供的 Meta 安裝程式
# The line under a way's buttons: Claude Code's own installer.
fixes-says-install-claude-code = 執行 claude.ai 提供的 Anthropic 安裝程式
# The line under a way's buttons: another Harness's own installer. $harness is its name.
fixes-says-install-harness = 執行 { $harness } 的安裝程式
# The line under a way's buttons: a forge's CLI sign-in. $forge is the forge: github, gitlab or other.
fixes-says-sign-in-forge = { $forge ->
    [gitlab] 在瀏覽器中開啟 GitLab CLI 的登入頁面
   *[other] 在瀏覽器中開啟 GitHub CLI 的登入頁面
}
# The line under a way's buttons: Claude Code's Console sign-in.
fixes-says-sign-in-console = 使用 Anthropic Console 帳號，而非訂閱方案
# The line under a way's buttons: a Harness's sign-in. $harness is its name.
fixes-says-sign-in-harness = 在瀏覽器中開啟 { $harness } 的登入頁面
# What Sign in does for Muse Code: a code shows here, and the user enters it on Meta's page.
fixes-says-sign-in-muse = 顯示一組代碼，需在 Meta 的頁面上輸入
# The line over one GitLab host's sign-in command in Setup. $host is the host, such as gitlab.com.
fixes-sign-in-host = 登入 { $host }
# The tooltip of Run in a terminal on a GitLab host's sign-in: glab asks how to sign in there, so Ensemblr never sees the token.
fixes-says-sign-in-terminal = 開啟終端機並輸入 glab 的登入指令。你在終端機中選擇瀏覽器、代碼或權杖方式。
# Under a GitLab sign-in command while no Workspace is open to run it in.
fixes-terminal-needs-workspace = 複製該指令並在你自己的終端機中執行，或開啟一個這台電腦上的工作區在此執行。
