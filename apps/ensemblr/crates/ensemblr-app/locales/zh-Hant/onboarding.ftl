## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = 歡迎使用 Ensemblr
onboarding-title-harness = 選擇代理程式
onboarding-title-forge = { $forge ->
    [github] 設定 GitHub
    [gitlab] 設定 GitLab
   *[other] 設定 GitHub 和 GitLab
}
onboarding-title-linear = 連線至 Linear
onboarding-title-ready = 準備就緒

# The sentence under a step's title.
onboarding-line-welcome = 每個代理程式都有自己的工作區。你想怎麼開始？
onboarding-line-harness = Ensemblr 會使用你現有的代理程式。只要安裝並登入其中一個即可。
onboarding-line-forge = { $forge ->
    [github] Ensemblr 使用 git 和 gh 複製你的儲存庫，並從工作區建立拉取請求。請安裝這兩個工具，並登入 gh。
    [gitlab] Ensemblr 使用 git 和 glab 複製你的儲存庫，並從工作區建立合併請求。請安裝這兩個工具，並登入 glab。
   *[other] Ensemblr 使用 git、gh 和 glab 複製你的儲存庫，並從工作區建立拉取請求和合併請求。請安裝這些工具並完成登入。
}
# The forge step's question, over its choice.
onboarding-forge-label = 你的儲存庫存放在哪裡？
# The forge step's choices: the forge to set up. "Both" sets up GitHub and GitLab.
# Same as English.
onboarding-forge-github = GitHub
# Same as English.
onboarding-forge-gitlab = GitLab
onboarding-forge-both = 兩者都有
onboarding-line-linear = 選用。代理程式可以讀取處理中的議題並更新進度。
onboarding-line-ready = 以下是目前的設定。你之後可以在設定中變更。

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = 步驟 { $number }／{ $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $resolved }／{ $of } 項已就緒
# A start card's title. $forge is the forge picked on the forge step: github, gitlab, or other when none or both.
onboarding-start-forge = { $forge ->
    [github] 開啟 GitHub 專案
    [gitlab] 開啟 GitLab 專案
   *[other] 開啟代管專案
}

onboarding-start-folder = 開啟專案
onboarding-start-new = 快速開始

# The line under a start card's title.
onboarding-start-line-github = 複製你自己的儲存庫，或輸入網址來複製其他儲存庫。
onboarding-start-line-folder = 直接使用已在此電腦上的工作目錄。
onboarding-start-line-new = 為你建立新的私人儲存庫。
# Ready's primary button for the start picked. $forge is the forge picked on the forge step: github, gitlab, or other when both.
onboarding-perform-forge = { $forge ->
    [github] 開啟 GitHub 專案
    [gitlab] 開啟 GitLab 專案
   *[other] 複製專案
}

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
# Why Continue is off on the forge step. $forge is the forge picked: github, gitlab, or other when both.
onboarding-blocked-forge = { $forge ->
    [github] 請先安裝 git 和 gh，再登入 GitHub。
    [gitlab] 請先安裝 git 和 glab，再登入 GitLab。
   *[other] 請先安裝 git、gh 和 glab，再登入 GitHub 和 GitLab。
}

# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = 尚未檢查
onboarding-state-running = 正在檢查…
onboarding-state-passed = 已就緒

# What an agent card says when its program isn't there.
onboarding-no-program = 在 PATH 中找不到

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
onboarding-summary-forge = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] GitHub 和 GitLab
}
# Same as English.
onboarding-summary-linear = Linear

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = { $harness } 已就緒。
# Forge step resolved, in Ready's summary.
onboarding-done-forge = 已登入。
# Linear step resolved, in Ready's summary.
onboarding-done-linear = 已連線。
# Any other step resolved, in Ready's summary.
onboarding-done-other = 已設定。

# Ready's title while no agent can start yet.
onboarding-almost-ready = 即將就緒

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = 至少要安裝並登入一個代理程式，才能開始使用。
# $forge is the forge picked on the forge step: github, gitlab, or other when both.
onboarding-consequence-pull-requests = { $forge ->
    [github] 登入 GitHub 後才能使用拉取請求。
    [gitlab] 登入 GitLab 後才能使用合併請求。
   *[other] 登入 GitHub 和 GitLab 後才能使用拉取請求和合併請求。
}
onboarding-consequence-issues = 工作區將無法連結 Linear 議題。

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = 開啟

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = 連線至 Linear 前，請先在設定中選擇機密資料儲存方式。
