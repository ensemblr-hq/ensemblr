## Setup: each check's name, its pill and problem, its fix buttons, the footer's rollup, and the wizard's two project dialogs (Clone GitHub repo, Create Project).

# A setup check's name, in Setup, Diagnostics and the wizard.
# Same as English.
setup-name-config = config.json
setup-name-store = Ensemblr 資料庫
setup-name-root = 根資料夾
setup-name-shell = 登入 Shell
setup-name-keyring = 鑰匙圈
# Same as English.
setup-name-git = Git
# Same as English.
setup-name-forge-installed = { $forge ->
    [gitlab] GitLab CLI
   *[other] GitHub CLI
}
setup-name-forge-signed-in = { $forge ->
    [gitlab] GitLab 登入
   *[other] GitHub 登入
}
# Same as English.
setup-name-linear = Linear

# The name of Ensemblr's built-in test agent, shown where a Harness is named.
setup-harness-fake = 測試代理程式

# A check's state, as its pill says it. Keep each pill short.
setup-state-pending = 尚未檢查
setup-state-running = 正在檢查
setup-state-passed = 已就緒
setup-state-failed = 需要修正

# A check's problem in a pill's few words, the same in Setup, Diagnostics and the wizard. Keep each short.
setup-word-config-unparseable = 無法讀取
setup-word-root = 無法使用
setup-word-root-shared = 資料夾使用中
setup-word-shell-fallback = 預設 PATH
setup-word-low-disk = 空間不足
setup-word-keyring-unavailable = 未回應
setup-word-keyring-fallback = 已儲存在檔案中
setup-word-not-installed = 未安裝
setup-word-git-old = 版本太舊，無法使用工作樹
setup-word-too-old = 版本過舊
setup-word-not-signed-in = 未登入
setup-word-not-connected = 未連線
setup-word-linear-reconnect = 需要重新登入
setup-word-timed-out = 未回應
setup-word-exited = 失敗

# A Harness check's problem in a pill's few words. Keep each short.
setup-word-harness-not-executable = 無法執行
setup-word-harness-version-unreadable = 版本未知
setup-word-harness-no-models = 沒有模型

# A Harness that runs on a version older than any Ensemblr was tested with: muted, the same words in Setup, Diagnostics and Settings › Harnesses.
setup-untested = 可執行 · 版本未測試

# The tooltip of the small mark beside a Harness whose version is newer than any Ensemblr was tested with. Reassuring: the Harness is Ready.
setup-newer = 此版本比 Ensemblr 測試過的版本還要新。它應該可以正常使用，但 Ensemblr 可能無法完全支援部分新功能。

# A Harness that answered but whose models couldn't be read, under its name in Setup and on the onboarding card.
setup-models-unreadable = 已回應，但 Ensemblr 無法讀取其模型。
# The pill of that Harness: quiet, as the footer says it. Keep it short.
setup-models-unreadable-state = 無法讀取模型
# What Check again does for it, the line after that sentence.
setup-models-unreadable-next = 「重新檢查」會再次取得模型清單。

# The line over a sign-in command for a Workspace on another Environment, whose daemon this computer's Sign in can't reach. $environment is the Environment's name.
setup-run-on = 請在 { $environment } 執行此指令：

# What a check that passed found, when it says nothing else.
setup-passed-config = 讀取正常。
setup-passed-store = 已開啟。
setup-passed-root = Ensemblr 可以在這裡存放複製的儲存庫和工作區。
setup-passed-shell = 所有代理程式都可使用登入 Shell 的 PATH。
setup-passed-keyring = 機密資料儲存在系統鑰匙圈。
setup-passed-installed = 已安裝。
# $forge is the forge the CLI is for: github, gitlab or other.
setup-passed-forge-signed-in = { $forge ->
    [gitlab] 已登入 GitLab。
   *[other] 已登入 github.com。
}
setup-passed-harness = 已安裝並登入。
setup-passed-linear = 已連線。

# What a pending check waits for.
setup-pending-later = 將在後續版本提供。
setup-pending-not-checked = 尚未檢查。

# What a check that warns or fails found. $line and $column say where config.json stopped reading.
setup-problem-config-unparseable = 無法讀取 config.json（第 { $line } 行，第 { $column } 欄）。修正前，Ensemblr 會使用上次可讀取的版本。
# $dirs names the managed folders, such as "repos/ and workspaces/"; $count is how many there are.
setup-problem-root-shared = { $dirs } 已有內容（共 { $count } 個資料夾），可能有另一份 Ensemblr 正在使用此位置。
setup-problem-shell-fallback = 無法讀取登入 Shell 的 PATH，代理程式將使用 Ensemblr 的 PATH。
# $free is a size such as "1.5 GB".
setup-problem-low-disk = Ensemblr 資料庫所在位置只剩 { $free } 的可用空間。
setup-problem-keyring-unavailable = 系統鑰匙圈未回應。
setup-problem-keyring-fallback = 依你的設定，機密資料儲存在 Ensemblr 自己的檔案中。
# $version is the installed Git version; $major and $minor the oldest one that works.
setup-problem-git-old = Git { $version } 早於 { $major }.{ $minor }，無法將子工作樹合併回根工作樹。
setup-problem-git-missing = 尚未安裝 Git。Ensemblr 需要它來使用工作區。
# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-missing = { $forge ->
    [gitlab] 尚未安裝 GitLab CLI（glab）。安裝後才能使用合併請求。
   *[other] 尚未安裝 GitHub CLI（gh）。安裝後才能使用拉取請求。
}
# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-signed-out = { $forge ->
    [gitlab] GitLab CLI 尚未登入。登入後才能使用合併請求。
   *[other] GitHub CLI 尚未登入。登入後才能使用拉取請求。
}
# $hosts lists the GitLab hosts a Project needs glab to be signed in to, such as "gitlab.com, git.acme.dev".
setup-problem-glab-signed-out-hosts = GitLab CLI 尚未登入 { $hosts }。登入後才能在那裡使用合併請求。
# $minimum is the oldest glab version that works, such as 1.122.0.
setup-problem-glab-old = glab 的版本低於 { $minimum }，而這是 Ensemblr 能讀取登入帳號的最低版本。請用 Homebrew 或從 GitLab 的安裝頁面更新。
setup-problem-linear-not-connected = 尚未連線至任何 Linear 帳號。
setup-problem-linear-reconnect = 有 { $count } 個 Linear 帳號需要重新連線。
setup-problem-timed-out = 10 秒內未收到回應。
# $status is the exit status of the check's command.
setup-problem-exited = 檢查指令執行失敗，狀態碼為 { $status }。
setup-problem-exited-unknown = 無法執行檢查。

# A Harness check's problem, as a sentence.
setup-harness-problem-not-installed = 尚未安裝。
# $path is where Ensemblr looked for the program.
setup-harness-problem-not-executable = 無法執行 { $path }。
setup-harness-problem-version-unreadable = 已執行，但未回報版本。
setup-harness-problem-not-signed-in = 尚未登入。
setup-harness-problem-no-models = 目前沒有模型可供 Ensemblr 執行。
setup-harness-problem-probe-timed-out = 未在時限內回應。
setup-harness-problem-untested = Ensemblr 尚未測試過 { $version } 版。

# A Harness older than Ensemblr can run, under its name. version: the oldest that works.
setup-harness-problem-too-old = Ensemblr 需要 { $version } 或更新版本。

# The managed folders, named, when there are none.
setup-managed-none = 該資料夾
# The managed folders, named, when there are two or more. $rest is the earlier names joined by commas, $last the final name.
setup-managed-list = { $rest } 和 { $last }

# A fix's button: runs a command the user copies. Keep it short.
setup-fix-run-in-terminal = 在終端機執行
# Says where a sign-in's terminal opened. $workspace is the Workspace's name.
setup-fix-terminal-started = 在「{ $workspace }」中開啟底部面板，以完成登入。
# A fix's button: opens a page of instructions. Keep it short.
setup-fix-open-instructions = 開啟說明
# A fix's button; $pane is a Settings pane's name. Keep it short.
setup-fix-open-pane = 開啟{ $pane }
# A fix's button: opens config.json in the editor. Keep it short.
setup-fix-open-config = 開啟 config.json
# A fix's button: picks a program from disk. Keep it short.
setup-fix-choose-program = 選擇程式
# A fix's button: picks another root folder. Keep it short.
setup-fix-choose-root = 選擇其他資料夾

# The toast after a fix's command was copied.
setup-copied = 已複製。在終端機執行後，再重新檢查。
# Runs one check again. Keep it short.
setup-retry = 重新檢查
# Diagnostics' one button that runs every check again. Keep it short.
setup-check-all = 重新檢查全部
# Under a command a fix offers.
setup-run-then-check = 請在終端機執行此指令，再選「重新檢查」：

# A fact under a check: a version. $version is the version number.
setup-fact-version = 版本 { $version }
# A fact under a check: the account a tool is signed in as.
setup-fact-account = 已以 { $account } 身分登入
# One GitLab account in a signed-in row. $user is the login, $host the host such as gitlab.com.
setup-fact-host-account = { $host } 上的 { $user }
# A GitLab host glab is signed in to when it didn't say the user. $host is the host.
# Same as English.
setup-fact-host = { $host }
# A GitLab host whose token comes from the environment. $host is the host, $variable the variable's name, such as GITLAB_TOKEN.
setup-fact-host-environment = { $host }，來自 { $variable }
# The same with the login. $user is the login.
setup-fact-host-account-environment = { $host } 上的 { $user }，來自 { $variable }

# A size in bytes; $value is a whole number.
setup-bytes-plain = { $value } 位元組
# A size in a larger unit; $value is a number such as 15 or 1.5, $unit is KB, MB, GB or TB.
# Same as English.
setup-bytes-unit = { $value } { $unit }

# The footer popover's setup line while checks run.
setup-summary-checking = 正在檢查設定…
# The footer popover's setup line when everything is fine.
setup-summary-ready = 已完成設定
# The footer popover's setup line when something deserves a look.
setup-summary-looking = 已就緒，另有 { $count } 項待查看
# The footer popover's setup line when no agent works.
setup-summary-not-ready = 尚無代理程式就緒

# The popover's heading over the checks.
setup-heading = 初始設定
# Opens Settings → Diagnostics.
setup-open-diagnostics = 開啟診斷
# Opens Settings.
setup-settings = 設定

# The toast after the diagnostics bundle was copied. $path is where it was saved.
setup-bundle-copied = 已複製診斷套件，並儲存至 { $path }。
# Shows the saved bundle in its folder.
setup-show-in-folder = 在資料夾中顯示

## The wizard's project dialogs (phase 15 §1.6).

# Its Location row.
setup-location = 位置
# Where a clone or a new project goes when no folder was chosen and the root isn't known yet.
setup-default-folder = Ensemblr 的 repos 資料夾
# Picks another folder. Keep it short.
setup-browse = 瀏覽
# The clone dialog's confirm button. Keep it short.
setup-clone = 複製儲存庫
# Its confirm button while the clone runs. Keep it short.
setup-cloning = 正在複製…
# The clone dialog closed while its clone runs.
setup-clone-goes-on = 仍在複製中。完成後會開啟第一個工作區。
# Create project closed while the Project is made.
setup-create-goes-on = 仍在建立專案。完成後會開啟第一個工作區。
# Recent repos while the daemon is away.
setup-recent-offline = Ensemblr 重新連線後，會在這裡顯示你的儲存庫。
# The row that clones what was typed. $repository is the text typed.
setup-clone-typed = 複製 { $repository }
# The pill of a private repository. Keep it short.
setup-private = 私人

# Quick start's title.
setup-quick-start-title = 建立專案
# Quick start's one line.
setup-quick-start-note = 建立本機資料夾，並初始化新的 git 儲存庫。
# Its name field's label.
setup-name = 專案名稱
# The name field's placeholder.
# Same as English.
setup-name-placeholder = my-new-project
# Its parent folder row.
setup-parent = 上層資料夾
# The Environment picker's tooltip in the flows that add a Project.
setup-environment-tip = 選擇存放專案的電腦
# Quick start's line when asking `gh` for the owners failed. $why is the reason `gh` gave.
setup-kept-local = 專案會留在此電腦：{ $why }
# Its confirm button. Keep it short.
setup-create = 建立
# The Create button while the repository is made. Keep it short.
setup-creating = 正在建立…
# Why an organization can't take a new repository: no access. Keep it short.
setup-blocked-no-access = 無存取權
# Why an organization can't take a new repository: only owners may. Keep it short.
setup-blocked-owners-only = 僅限擁有者
# A GitHub account the user owns, among the owners. $login is the account.
setup-owner-you = { $login }（你）

# A fact under a forge CLI's check: its git protocol, https or ssh. $protocol is it in capitals.
setup-fact-git-protocol = Git 通訊協定 { $protocol }

# Same as English.
setup-name-kaneo = Kaneo
setup-passed-kaneo = 已連線
setup-word-kaneo-reconnect = 需要重新連線
setup-word-kaneo-spec-refused = 規格遭拒絕
setup-word-kaneo-unreachable = 無法存取
setup-word-kaneo-key-ambiguous = 鍵不唯一
setup-problem-kaneo-not-connected = Kaneo 為選用項目。請在設定 › 整合中連線帳戶。
setup-problem-kaneo-reconnect = 請在設定 › 整合中重新連線 Kaneo 帳戶。
setup-problem-kaneo-spec-refused = 此 Kaneo 執行個體缺少必要的 API 操作。從 v2.29.3 起支援。
setup-problem-kaneo-unreachable = 無法存取 Kaneo。請檢查位址後重試。
setup-problem-kaneo-key-ambiguous = 多個 Kaneo 專案使用鍵 { $key }。請在設定 › { settings-rows-repository } › { settings-pane-issues } 中選擇你要的那個專案。
