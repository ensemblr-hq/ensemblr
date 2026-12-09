## The timeline's rows, cards, notices and every failure's sentence and next step.

# A thinking block still being written.
chat-timeline-thinking = 正在思考

# The working row, while the turn writes its answer.
chat-timeline-writing = 正在撰寫

# The working row, while a call's input is being written.
chat-timeline-preparing = 正在準備呼叫工具

# The working row, while a call of its kind runs.
chat-timeline-running-command = 正在執行指令

# See [`RUNNING_COMMAND`].
chat-timeline-reading = 正在讀取

# See [`RUNNING_COMMAND`].
chat-timeline-editing = 正在編輯

# See [`RUNNING_COMMAND`].
chat-timeline-searching = 正在搜尋

# See [`RUNNING_COMMAND`].
chat-timeline-on-the-web = 正在搜尋網路

# See [`RUNNING_COMMAND`].
chat-timeline-subagent-at-work = 子代理程式處理中

# The working row, when nothing says more.
chat-timeline-working = 處理中

# A prompt's menu item and button.
chat-timeline-branch = 從這裡建立分支

# The right click menu's items.
chat-timeline-copy = 複製

chat-timeline-select-all = 全選

# Under a prompt sent into a running turn.
chat-timeline-steered = 在代理程式處理期間傳送

# An open Subagent card with nothing to show yet.
chat-timeline-nothing-yet = 尚無結果。

# An open Subagent card that was stopped before it reported.
chat-timeline-stopped-early = 在回報任何內容前已停止。

# Questions that wait.
chat-timeline-waiting-answer = 等候你的回答

# A permission request the Harness withdrew.
chat-timeline-withdrawn = 已撤回

# A Question left unanswered.
chat-timeline-no-answer = 未回答

# An interrupted turn, as a notice.
chat-timeline-you-stopped = 你已停止這一輪

# The timeline, to a screen reader.
chat-timeline-timeline = 時間軸

# How the user answered a permission request. Case: ApprovalAnswer::Allow
chat-timeline-answered-allowed = 已允許

# How the user answered a permission request. Case: ApprovalAnswer::AllowForSession
chat-timeline-answered-allowed-for-this-session = 已在此工作階段允許

# How the user answered a permission request. Case: ApprovalAnswer::Deny
chat-timeline-answered-denied = 已拒絕

# What a notice says. Case: SessionNotice::Compacted
chat-timeline-notice-context-compacted = 上下文已壓縮

# What a notice says. Case: SessionNotice::SteerQueued
chat-timeline-notice-your-message-waits-in = 這一輪無法接收你的訊息，已將它加入佇列

# What a notice says. Case: SessionNotice::PlanSubmitted
chat-timeline-notice-plan-submitted-for-your = 計畫已送交你審查

# What a notice says. Case: SessionNotice::CheckpointFailed
chat-timeline-notice-this-turn-has-no = 無法為這一輪建立檢查點

# What a notice says. Case: SessionNotice::CheckpointRestored
chat-timeline-notice-files-restored-to-an = 檔案已還原至先前的檢查點

# What a notice says. Case: SessionNotice::LinkedDirectoriesApplied
chat-timeline-notice-linked-directories-updated = 已更新連結的目錄

# What a command's output is headed when the Harness names no command.
chat-timeline-command-output = 指令輸出

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, _, _, true)
chat-timeline-mode-change-switched-to-plan-mode = 已切換至計畫模式 · 離開模式已關閉

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, ..)
chat-timeline-mode-change-switched-to-plan-mode-2 = 已切換至計畫模式

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, true, _)
chat-timeline-mode-change-switched-to-afk-plan = 已切換至離開模式 · 計畫模式已關閉

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, ..)
chat-timeline-mode-change-switched-to-afk = 已切換至離開模式

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, true, _)
chat-timeline-mode-change-plan-mode-off = 計畫模式已關閉

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, true)
chat-timeline-mode-change-afk-off = 離開模式已關閉

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, false)
chat-timeline-mode-change-plan-mode-and-afk = 計畫模式和離開模式已關閉

# The Session's Harness by name, once its summary came. Case: agent.map_or
chat-timeline-agent-name-the-agent = 代理程式

# The Continue at reset switch's tooltip.
chat-timeline-continue-at-reset-tip = 用量上限重設後 30 秒，會自動傳送「繼續」。若你在此之前傳送任何內容，就會關閉這項設定。

# A recovery's button. Case: Recovery::Retry
chat-timeline-recovery-retry = 重試

# A recovery's button. Case: Recovery::EditPrompt
chat-timeline-recovery-edit-prompt = 編輯提示詞

# A recovery's button. Case: Recovery::ChangePermissionMode
chat-timeline-recovery-change-permission-mode = 變更權限模式

# A recovery's button. Case: Recovery::SignIn
chat-timeline-recovery-sign-in = 登入

# A recovery's button. Case: Recovery::SwitchModel
chat-timeline-recovery-switch-model = 切換模型

# A recovery's button. Case: Recovery::NewSession
chat-timeline-recovery-new-session = 新增工作階段

# A recovery's button. Case: Recovery::StatusPage
chat-timeline-recovery-open-status-page = 開啟狀態頁面

# A recovery's button. Case: Recovery::OpenDiagnostics
chat-timeline-recovery-open-diagnostics = 開啟診斷

# A recovery's button. Case: Recovery::OpenSetup
chat-timeline-recovery-open-setup = 開啟初始設定

# A recovery's button. Case: Recovery::OpenConnectors
chat-timeline-recovery-open-connectors = 開啟連接器

# A recovery's button. Case: Recovery::Restart
chat-timeline-recovery-restart = 重新啟動

# A recovery's button. Case: Recovery::TurnOffPlanMode
chat-timeline-recovery-turn-plan-mode-off = 關閉計畫模式

# A recovery's button. Case: Recovery::TurnOffAfk
chat-timeline-recovery-turn-afk-off = 關閉離開模式

# The Continue button's label while a Continue at reset is armed.
chat-timeline-continue-now = 立即繼續

# The empty tab's second line, before the branch it works on.
chat-timeline-works-on = 工作分支

# The empty tab when no Harness can take a message.
chat-timeline-no-agent = 目前沒有可用的代理程式。請安裝並登入。

# Why the user is asked. Case: AskReason::ApprovalRequired
chat-timeline-why-this-workspace-asks-before = 此工作區會在工具寫入前詢問。

# Why the user is asked. Case: AskReason::OutsideWorkspace
chat-timeline-why-it-would-write-outside = 這項操作會寫入工作區之外。

# Why the user is asked. Case: AskReason::ConnectorAskFirst
chat-timeline-why-you-set-this-connector = 你已將此連接器設為「先詢問」。

# The approval card's buttons.
chat-timeline-allow = 允許

chat-timeline-allow-for-session = 在此工作階段允許

chat-timeline-deny = 拒絕

# Under a Question that takes several options.
chat-timeline-pick-several = 可選取任意數量

# The field under the options.
chat-timeline-something-else = 其他…

# Opens the note.
chat-timeline-add-note = 新增備註

# The question card's buttons.
chat-timeline-decline = 拒絕

chat-timeline-back = 返回

# The last step's tab.
chat-timeline-review = 檢閱

# After a first Esc.
chat-timeline-esc-again = 再次按 Esc 即可拒絕

# The answers didn't reach the agent.
chat-timeline-not-sent = 無法傳送你的回答，請重試。

# An approval's answer didn't reach the agent.
chat-timeline-approval-not-sent = 無法傳送你的選擇，請重新選擇。

# What the button that goes on says. Case: Next::Question
chat-timeline-next-next = 下一步

# What the button that goes on says. Case: Next::Review
chat-timeline-next-review = 檢閱

# What the button that goes on says. Case: Next::SendOne
chat-timeline-next-send-answer = 傳送回答

# What the button that goes on says. Case: Next::SendAll
chat-timeline-next-send-answers = 傳送回答

# What Enter does, in a key hint. Case: Next::Question
chat-timeline-enter-hint-next = 下一步

# What Enter does, in a key hint. Case: Next::Review
chat-timeline-enter-hint-review = 檢閱

# What Enter does, in a key hint. Case: Next::SendOne | Next::SendAll
chat-timeline-enter-hint-send = 傳送

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-it-didn-t-say = 未提供用量上限的重設時間。請查看方案和帳務。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-check-the-plan-and = 請查看方案和帳務，再繼續。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-change-the-prompt-and = 請修改提示詞後重新傳送。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-sends-the-prompt = 重試會重新傳送提示詞。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-the-provider-says-why = 請查看詳細資料中的供應商說明，待問題排除後重試。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-in-a-moment = 請稍後重試。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-switch-to-another-model = 請切換模型後重試。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-shorten-the-prompt-or = 請縮短提示詞，或開啟新的工作階段。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-picks-up-where = 選擇繼續即可從中斷處接續，你也可以編輯提示詞。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-carries-on-or = 選擇繼續即可接續工作，選擇重試會重新傳送提示詞。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-run-pi-in-a = 請在終端機執行 pi 並輸入 /login，然後重試。

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-sign-in-then-retry = 請登入後重試。

# The working row, while an MCP server's tool runs. $server is the server's name.
chat-timeline-using = 正在使用 { $server }
# Why a test run failed. $count is how many tests.
chat-timeline-tests-failed = { $count } 項測試失敗

# The head of a panel of Questions the user left unanswered. $total is how many.
chat-timeline-questions-left = 你有 { $total } 個問題未回答
# The head of a panel of Questions the user answered.
chat-timeline-questions-answered = 你已回答 { $total } 個問題
# The head of a panel of Questions with some answered. $answered of $total.
chat-timeline-questions-answered-of = 共 { $total } 個問題，你已回答 { $answered } 個
# The head of a panel of Questions the user dismissed.
chat-timeline-questions-dismissed = 你已略過 { $total } 個問題
# The head of a panel of Questions the agent withdrew.
chat-timeline-questions-withdrawn = 已撤回 { $total } 個問題

# A notice: compacting the conversation failed.
chat-timeline-compaction-failed = 無法壓縮對話
# A notice: a Connector failed to start. $name is the Connector.
chat-timeline-connector-failed = { $name } 連接器啟動失敗
# A notice: a Connector needs a sign-in. $name is the Connector.
chat-timeline-connector-needs-sign-in = { $name } 連接器需要你登入
# A Harness warning's headline by where it came from.
chat-timeline-warning-hook = 掛鉤回報了問題
chat-timeline-warning-extension = 擴充功能回報了問題
chat-timeline-warning-config = 設定警告
chat-timeline-warning-harness = 代理程式發出警告
# A Harness warning with a name. $what is the headline, $name what it names.
chat-timeline-warning-named = { $what }：{ $name }

# The one notice for two or more Connectors that failed to start. $count is how many.
chat-timeline-connectors-failed = { $count } 個連接器啟動失敗
# The one notice for two or more Connectors that need a sign-in. $count is how many.
chat-timeline-connectors-sign-in = { $count } 個連接器需要你登入
# The one notice for Connectors down for both reasons. $total are down, $sign_in need a sign-in, $failed failed to start.
chat-timeline-connectors-both = { $total } 個連接器無法使用：{ $sign_in } 個需要你登入，{ $failed } 個啟動失敗
# One Connector's line in the notice's Details. $name is the Connector.
chat-timeline-connector-line-sign-in = { $name }（需要你登入）
chat-timeline-connector-line-failed = { $name }（啟動失敗）

# A goal notice. $objective is the goal.
chat-timeline-goal-set = 已設定目標：{ $objective }
chat-timeline-goal-cleared = 已清除目標
chat-timeline-goal-reached = 已達成目標
chat-timeline-goal-paused = 已暫停目標
chat-timeline-goal-resumed = 已繼續處理目標

# What a kind of background work is called, lowercase, inside a sentence.
chat-timeline-kind-subagent = 子代理程式
chat-timeline-kind-shell = Shell 指令
chat-timeline-kind-monitor = 監看
chat-timeline-kind-workflow = 工作流程
chat-timeline-kind-mcp-task = MCP 任務
# A kind of background work the app doesn't know. $name is what the Harness called it.
chat-timeline-kind-other = 任務（{ $name }）
# The line of background work that started, by kind.
chat-timeline-started-subagent = 已啟動子代理程式
chat-timeline-started-shell = 已啟動 Shell 指令
chat-timeline-started-monitor = 已開始監看
chat-timeline-started-workflow = 已啟動工作流程
chat-timeline-started-mcp-task = 已啟動 MCP 任務
# The line of background work of an unknown kind that started. $name is what the Harness called it.
chat-timeline-started-other = 已啟動任務（{ $name }）
# How a background task ended, lowercase, after its kind.
chat-timeline-outcome-completed = 已完成
chat-timeline-outcome-stopped = 已停止
chat-timeline-outcome-failed = 失敗
chat-timeline-outcome-replaced = 已被取代
# The line of background work that ended. $kind is its kind and $outcome how it ended, as words.
chat-timeline-background-ended = { $kind }{ $outcome }

# A failed turn's sentence. $agent is the Session's Harness, or "The agent" when unknown.
chat-timeline-failure-rate-limit = { $agent } 已達方案的頻率限制。
chat-timeline-failure-billing = 供應商帳號無法支付這一輪的費用。
chat-timeline-failure-refusal = 模型拒絕回答。
# $status is the exit status of its process.
chat-timeline-failure-crash-status = { $agent } 已停止，處理程序的結束狀態為 { $status }。
chat-timeline-failure-crash-killed = { $agent } 已停止，處理程序遭到強制終止。
chat-timeline-failure-disconnected = { $agent } 已失去與供應商的連線。
chat-timeline-failure-not-signed-in = { $agent } 尚未登入。
chat-timeline-failure-other = 這一輪失敗。
chat-timeline-failure-account-blocked = { $agent } 的供應商已封鎖這個帳號。
chat-timeline-failure-provider-unavailable = { $agent } 的供應商無法使用。
chat-timeline-failure-invalid-request = 供應商拒絕了要求。
chat-timeline-failure-model-unavailable = 這個帳號無法使用此模型。
chat-timeline-failure-context-full = 對話已超出模型的上下文視窗容量。
# The sentence for a turn that hit a limit.
chat-timeline-limit-output = 模型已達這一輪的輸出上限。
chat-timeline-limit-turns = { $agent } 已達輪數上限。
chat-timeline-limit-spend = { $agent } 已達這一輪的支出上限。
chat-timeline-limit-attempts = { $agent } 已用盡嘗試次數。
# The sentence for a turn that was cancelled.
chat-timeline-cancelled-harness = { $agent } 已取消這一輪。
chat-timeline-cancelled-hook = 掛鉤已停止這一輪。
# The second line of a rate-limit row whose reset has passed. $time is a clock time.
chat-timeline-reset-passed = 用量上限已於 { $time } 重設。

# A tool call the daemon refused without asking, and why. $tool is the tool.
chat-timeline-refused-read-only = 已拒絕 { $tool }，此工作區為唯讀。
chat-timeline-refused-plan-mode = 已拒絕 { $tool }，計畫模式已開啟，只允許讀取。
chat-timeline-refused-unvouched = 已拒絕 { $tool }，Ensemblr 無法確認此工具的安全性。
chat-timeline-refused-afk = 已拒絕 { $tool }，離開模式已開啟，無法等候你的回應。
chat-timeline-refused-afk-history = 已拒絕 { $tool }，離開模式禁止合併或改寫歷史記錄。
chat-timeline-refused-compute-queue = 已拒絕 { $tool }，高負載指令需透過運算佇列執行。
chat-timeline-refused-harness-launch = 已拒絕 { $tool }，代理程式需以 Ensemblr 工作階段的方式啟動其他代理程式。
chat-timeline-refused-linked-directory = 已拒絕 { $tool }，已連結的目錄為唯讀。
chat-timeline-refused-other-worktree = 已拒絕 { $tool }，子工作樹的代理程式只能寫入自己的工作樹。
chat-timeline-refused-not-planning = 已拒絕 { $tool }，計畫模式已關閉。
chat-timeline-refused-plan-enter = 已拒絕 { $tool }，只有你能開啟計畫模式。
chat-timeline-refused-descendant = 已拒絕 { $tool }，只有主要代理程式能提交計畫或向你提問。
chat-timeline-refused-unreachable = 已拒絕 { $tool }，Ensemblr 無法檢查此呼叫。
chat-timeline-refused-connector-off = 已拒絕 { $tool }，你已關閉此工作階段的連接器。
chat-timeline-refused-unanswered = 已拒絕 { $tool }，未及時收到回覆。

# The rule that refused a tool, as the Details of its row name it.
chat-timeline-rule-read-only = 權限模式：唯讀
chat-timeline-rule-plan-mode = 此工作階段已開啟計畫模式
chat-timeline-rule-unvouched = Ensemblr 無法確認工具的安全性
chat-timeline-rule-afk = 此工作階段已開啟離開模式
chat-timeline-rule-afk-history = 離開模式禁止合併和改寫歷史記錄
chat-timeline-rule-compute-queue = 高負載指令需透過運算佇列執行
chat-timeline-rule-harness-launch = 代理程式以 Ensemblr 工作階段的方式啟動其他代理程式
chat-timeline-rule-linked-directory = 已連結的目錄為唯讀
chat-timeline-rule-other-worktree = 子工作樹的代理程式只能寫入自己的工作樹
chat-timeline-rule-not-planning = 計畫模式已關閉，無法提交計畫
chat-timeline-rule-plan-enter = 只有使用者能開啟計畫模式
chat-timeline-rule-descendant = 只有主要代理程式能提交計畫或向使用者提問
chat-timeline-rule-unreachable = 背景服務程式無法檢查此呼叫
chat-timeline-rule-connector-off = 工具的連接器已在此工作階段關閉
chat-timeline-rule-unanswered = 等候核准已逾時
# The Details line naming that rule. $rule is one of the lines above.
chat-timeline-rule = 規則：{ $rule }

# The empty tab's first line. $agent is the Harness.
chat-timeline-new-chat = 與 { $agent } 開始新聊天
# The approval card's title. $agent is the Harness, or "The agent". $tool is the tool.
chat-timeline-wants-to-use = { $agent } 想使用 { $tool }
# Which of the waiting requests or Questions shows, such as "1 of 3"; keep it short.
chat-timeline-position = 第 { $index } 個，共 { $of } 個
# The question card's title with one Question. $agent is the Harness, or "The agent".
chat-timeline-has-a-question = { $agent } 有個問題
# The note field's placeholder. $agent is the Harness.
chat-timeline-note-for = 給 { $agent } 的備註…
# The note field's placeholder when no Harness is known.
chat-timeline-note-for-agent = 給代理程式的備註…
# A Question's step whose header is too long for a tab; keep it short. $number counts from 1.
chat-timeline-step-title = 問題 { $number }
# The review's progress when every question is answered.
chat-timeline-all-answered = 已全部回答
# The review's progress, such as "2 of 3 answered".
chat-timeline-answered-count = 共 { $of } 個，已回答 { $answered } 個
# The key hint under a Question: the keys that choose, such as "↑↓ 1-4". $max is the highest number key.
# Same as English.
chat-timeline-choose-keys = ↑↓ 1-{ $max }
# The key hint under a Question that takes several options: what the keys do.
chat-timeline-choose-toggle = 切換
# The key hint under a Question that takes one option: what the keys do.
chat-timeline-choose-choose = 選擇

# A search call's target. $pattern is what it searched for, $path where.
chat-timeline-grep-in = 在 { $path } 中搜尋 { $pattern }
# The last line of a long tool input cut short. $count is how many lines are left out.
chat-timeline-input-more-lines = …還有 { $count } 行
# A call row's sentence when it failed without saying why. $verb is the call's verb, such as Read.
chat-timeline-verb-failed = { $verb }失敗
# A background task row's tooltip. $id is the task's id.
chat-timeline-task-tip = 任務 { $id }
# Why a worktree merge was refused, as a clause inside the sentence about the merge.
chat-timeline-worktree-why-conflicts = 與根工作樹有衝突
chat-timeline-worktree-why-child-dirty = 有尚未提交的變更
chat-timeline-worktree-why-root-dirty = 根工作樹有尚未提交的變更
chat-timeline-worktree-why-child-busy = 其中一個工作階段仍在處理工作
chat-timeline-worktree-why-nothing-to-merge = 沒有可合併的變更
chat-timeline-worktree-why-git-too-old = Git 版本太舊
chat-timeline-worktree-why-not-live = 已不再啟用
chat-timeline-worktree-why-failed = 操作失敗
chat-timeline-tool-read = 讀取：{ $target }
chat-timeline-tool-write = 寫入：{ $target }
chat-timeline-tool-edit = 編輯：{ $target }
chat-timeline-tool-patch = 修補：{ $target }
chat-timeline-tool-bash = Bash：{ $target }
chat-timeline-tool-grep = 文字搜尋：{ $target }
chat-timeline-tool-glob = 檔案尋找：{ $target }
chat-timeline-tool-list = 列出目錄：{ $target }
chat-timeline-tool-fetch = 擷取：{ $target }
chat-timeline-tool-search = 網路搜尋：{ $target }
chat-timeline-tool-subagent = 子代理程式：{ $target }
chat-timeline-tool-tasks = 待辦清單

# A file's right click menu: a tool line's, or an opened picture's.
chat-timeline-open-in-tab = 在分頁中開啟
chat-timeline-open-diff-in-tab = 在分頁中開啟差異
chat-timeline-open-in-image-viewer = 在影像檢視器中開啟
chat-timeline-show-in-folder = 在資料夾中顯示
