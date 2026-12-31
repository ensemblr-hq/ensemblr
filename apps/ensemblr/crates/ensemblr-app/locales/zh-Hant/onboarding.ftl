## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = 歡迎使用 Ensemblr
onboarding-title-harness = 選擇代理程式
onboarding-title-forge = 連接 Git 代管平台
onboarding-title-linear = 追蹤器
onboarding-title-ready = 準備就緒

# The sentence under a step's title.
onboarding-line-welcome = 每個代理程式都有自己的工作區。你想怎麼開始？
onboarding-line-harness = Ensemblr 會使用你現有的代理程式。只要安裝並登入其中一個即可。
onboarding-line-forge = Ensemblr 使用 git，並搭配 GitHub 的 gh 或 GitLab 的 glab，來複製你的儲存庫，並從工作區建立拉取請求或合併請求。安裝並登入其中一個平台即可。
onboarding-line-linear = 連線 Linear 或 Kaneo 以處理議題。你也可以稍後連線。
onboarding-line-ready = 以下是目前的設定。你之後可以在設定中變更。

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = 步驟 { $number }／{ $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $resolved }／{ $of } 項已就緒
# A start card's title.
onboarding-start-remote = 複製專案

onboarding-start-folder = 開啟專案
onboarding-start-new = 快速開始
# The line under a start card's title.
onboarding-start-line-remote = 來自 GitHub、GitLab 或任意 git 網址。

onboarding-start-line-folder = 直接使用已在此電腦上的工作目錄。
onboarding-start-line-new = 為你建立新的私人儲存庫。
# Ready's primary button for the start picked.
onboarding-perform-remote = 複製專案

onboarding-perform-folder = 開啟資料夾
onboarding-perform-new = 建立專案

# Ready's primary button when no start was picked: finishes the wizard.
onboarding-open-ensemblr = 開啟 Ensemblr

# Footer button: goes back a step.
onboarding-back = 返回
# Footer button: defers a step.
onboarding-later = 稍後再做
# Footer button: runs the checks again.
onboarding-check-again = 重新檢查
# Footer button: goes on.
onboarding-continue = 繼續
# Welcome's one way out: finishes the wizard at once, leaving every step. Settings opens it again.
onboarding-skip = 暫時略過

# Why Continue is off on the agent step. Sits beside "Do this later".
onboarding-blocked-harness = 請先設定好一個代理程式。
# Why Continue is off on the forge step.
onboarding-blocked-forge = 請先安裝 git，再安裝 gh 或 glab 並登入。

# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = 尚未檢查
onboarding-state-running = 正在檢查…
onboarding-state-passed = 已就緒

# What an agent card says when its program isn't there.
onboarding-no-program = 在 PATH 中找不到

# A line on Muse Code's card. Settings and Harnesses are the names of the window and its pane.
onboarding-muse-training = 使用訂閱時，Meta 可能會用你傳送的內容來訓練。可在設定的「代理程式執行工具」關閉。

# A fix's button; keep it short. Copy puts a command on the clipboard.
onboarding-fix-copy = 複製
onboarding-fix-open-guide = 開啟指南
onboarding-fix-open-settings = 開啟設定
onboarding-fix-open-file = 開啟檔案

# Linear's row name on its step.
# Same as English.
onboarding-linear = Linear
# What a disconnected Linear row says.
onboarding-linear-later = 立即連線，也可以稍後在設定中連線。
# Linear, connected.
onboarding-connected = 已連線
# Linear, not connected.
onboarding-not-connected = 未連線

# A gated step's name in Ready's summary.
onboarding-summary-harness = 代理程式
onboarding-summary-forge = Git 代管平台
# Same as English.
onboarding-summary-linear = 追蹤器

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = { $harness } 已就緒。
# Forge step resolved, in Ready's summary. $forge is the forge that is ready: github, gitlab, or other when both.
onboarding-done-forge = { $forge ->
    [github] GitHub 已就緒。
    [gitlab] GitLab 已就緒。
   *[other] GitHub 和 GitLab 已就緒。
}
# Linear step resolved, in Ready's summary.
onboarding-done-linear = 已連線。
# Any other step resolved, in Ready's summary.
onboarding-done-other = 已設定。

# Ready's title while no agent can start yet.
onboarding-almost-ready = 即將就緒

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = 至少要安裝並登入一個代理程式，才能開始使用。
onboarding-consequence-pull-requests = 安裝並登入 gh 或 glab 後，才能使用拉取請求和合併請求。
onboarding-consequence-issues = 工作區將無法連結 Linear 或 Kaneo 議題。

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = 開啟

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = 連線至 Linear 前，請先在設定中選擇機密資料儲存方式。

# The forge step's button that opens a forge the user doesn't use, to set it up on purpose. $forge is github, gitlab or other.
onboarding-forge-set-up-too = { $forge ->
    [github] 也設定 GitHub
    [gitlab] 也設定 GitLab
   *[other] 也設定其他託管服務
}
