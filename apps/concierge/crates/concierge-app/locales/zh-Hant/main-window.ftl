## The main window: its sidebar, title bar, welcome screen, confirmations, notices, and the words the composer's meter and Harness-specific lines use.

# The composer's context meter, to a screen reader and in its tooltip. $percent is a whole number.
main-window-context-window-full = 已使用 { $percent }% 的上下文視窗
# The context panel once the window is mostly full. $harness is the Harness's name.
main-window-context-window-compacts = 上下文視窗用滿時，{ $harness } 就會壓縮對話。

# Above the composer when this Machine lacks the Task's Harness: the history reads, nothing can be sent. $harness is the Harness's name.
main-window-harness-missing = 此任務使用 { $harness }，這部電腦尚未安裝。請安裝 { $harness } 以繼續此任務。
# Under a Harness in a picker. $program is the command's name.
main-window-harness-pick-detail = 在此電腦上執行 { $program } 指令。
# How the history names a Harness's own pick of a model or thinking level. $harness is the Harness's name.
main-window-harness-default = { $harness } 的預設值
# The composer's placeholder. $agent is the agent's name.
main-window-harness-ask-anything = 想問 { $agent } 什麼都可以…
# The question card's note field. $agent is the agent's name.
main-window-harness-note-placeholder = 給 { $agent } 留個備註
# The welcome line. $agent is the agent's name.
main-window-harness-welcome-question = 你想請 { $agent } 做什麼？
# The Connectors button's tooltip. $count is already worded, such as "2 Connectors"; $agent is the agent's name.
main-window-harness-connectors-tooltip = 此任務中的 { $agent } 可使用其中 { $count } 個
# The Outputs panel's Work files heading tooltip. $agent is the agent's name.
main-window-harness-work-files-tooltip = { $agent } 自行保留的檔案，例如快照和記錄
# The tooltip of "Send without it" in the composer's strip. $agent is the agent's name.
main-window-harness-wont-reach-folder = { $agent } 無法存取這則訊息中的資料夾
# The tooltip of "Send without it" under a message the daemon refused. $agent is the agent's name.
main-window-harness-wont-reach-unmapped = { $agent } 無法存取尚未在此裝置上對應的資料夾

## Notices about the daemon, Claude Code, the tray icon and the keyboard shortcut.

# The reason shown when nothing answers on the daemon's socket. $socket is its path.
main-window-status-nothing-answers = { $socket } 未回應
# A notice's headline when the Mac has no menu-bar icon.
main-window-status-menu-bar-missing = Concierge 無法加入選單列圖示。
# A notice's headline when the desktop has no tray icon.
main-window-status-tray-missing = Concierge 無法加入系統匣圖示。
# What a missing menu-bar icon means for closing the window, when the Dock icon brings the app back.
main-window-status-tray-mac-returns = 關閉視窗後，Concierge 會繼續執行。按一下 Dock 圖示可重新開啟視窗，或從圖示選單結束應用程式。
# What a missing menu-bar icon means for closing the window, when nothing brings the app back.
main-window-status-tray-mac-quits = 關閉此視窗會結束 Concierge。
# What a missing tray icon means for closing the window on Linux, when the app can be started again.
main-window-status-tray-linux-returns = 關閉視窗後，Concierge 會繼續執行。再次啟動 Concierge 可重新開啟視窗，按 Ctrl+Q 可結束應用程式。在 GNOME 中，安裝並啟用 AppIndicator 擴充功能即可顯示系統匣圖示。
# What a missing tray icon means for closing the window on Linux, when nothing brings the app back.
main-window-status-tray-linux-quits = 關閉此視窗會結束 Concierge。在 GNOME 中，請安裝並啟用 AppIndicator 擴充功能，再啟動 Concierge。
# What to do when the global shortcut couldn't be bound, on the Mac.
main-window-status-hotkey-mac = 仍可從選單列圖示開啟快速面板。
# What to do when the global shortcut couldn't be bound, on Linux. Keep the quoted command as it is.
main-window-status-hotkey-linux = 在桌面環境的鍵盤設定中，為「concierge-app --quick-panel」設定快速鍵。
# A notice's headline when the global keyboard shortcut couldn't be set up.
main-window-status-hotkey-failed = Concierge 無法設定快速鍵。
# A notice's headline while the UI reaches the daemon for the first time.
main-window-status-connecting = 正在連線…
# A notice's headline while the connection to the daemon is coming back.
main-window-status-reconnecting = 正在重新連線…
# A notice's headline when the daemon isn't running.
main-window-status-not-running = Concierge 未在背景執行。
# The notice's detail when the daemon isn't running. $reason says why.
main-window-status-not-running-detail = 選擇「重試」或等待 Concierge 自動重試。（{ $reason }）
# A notice's headline when the daemon doesn't answer.
main-window-status-not-responding = Concierge 未回應。
# The notice's detail when the daemon doesn't answer. $reason says why.
main-window-status-not-responding-detail = 請重新啟動服務。進行中的任務會暫停，並在你傳送下一則訊息時繼續。（{ $reason }）
# A notice's headline when the daemon can't be reached for another reason.
main-window-status-cant-reach = 無法連線至背景執行的 Concierge。
# A notice's headline when the check couldn't tell whether Claude Code is signed in.
main-window-status-claude-unknown = Concierge 無法確認 Claude Code 是否已登入。
# A notice's headline when the installed Claude Code is too old and its version is unknown. $oldest is a version number.
main-window-status-claude-old = 此 Claude Code 的版本低於 Concierge 支援的最低版本 { $oldest }。
# A notice's headline when the installed Claude Code is too old. $version and $oldest are version numbers.
main-window-status-claude-old-version = Claude Code { $version } 低於 Concierge 支援的最低版本 { $oldest }。
# The notice's detail for an old Claude Code. Keep the quoted command as it is.
main-window-status-claude-update = 請執行「claude update」，或使用原本的安裝方式更新，再重新檢查。
# A notice's headline when a Harness's check couldn't tell whether it is ready. $harness is its name.
main-window-status-harness-unknown = Concierge 無法確認 { $harness } 是否可用。
# A notice's headline when the daemon couldn't be asked about Claude Code.
main-window-status-claude-check-failed = 無法檢查 Claude Code。

## The line under the Task header while changes wait for the turn at work to end.

# A waiting change, the first or a later one of the line below. $first is "yes" for the line's start, which takes a capital in English. $project is the Project's name.
main-window-waiting-moves = { $first ->
    [yes] 移至 { $project }
   *[no] 移至 { $project }
    }
# A waiting change when the Project's name isn't known yet. $first is "yes" for the line's start.
main-window-waiting-moves-unnamed = { $first ->
    [yes] 移至新專案
   *[no] 移至新專案
    }
# A waiting change. $first is "yes" for the line's start. $level is an Access level's name.
main-window-waiting-access-level = { $first ->
    [yes] 切換至「{ $level }」
   *[no] 切換至「{ $level }」
    }
# A waiting change. $first is "yes" for the line's start. $grant is a Grant's name.
main-window-waiting-grant = { $first ->
    [yes] 開啟 { $grant }
   *[no] 開啟 { $grant }
    }
# A waiting change. $first is "yes" for the line's start.
main-window-waiting-connectors = { $first ->
    [yes] 套用新連接器設定
   *[no] 套用新連接器設定
    }
# A waiting change. $first is "yes" for the line's start.
main-window-waiting-writable = { $first ->
    [yes] 將資料夾設為可讀寫
   *[no] 將資料夾設為可讀寫
    }
# Adds one more waiting change to the earlier ones of the line. $rest is what came before, $next the change.
main-window-waiting-comma = { $rest }、{ $next }
# Joins the waiting changes. $rest is the earlier ones, already joined, $last the final one.
main-window-waiting-and = { $rest } 和 { $last }
# The line under the Task header. $changes lists what waits, as "Moves into Taxes and switches to Full access".
main-window-waiting-line = 這一輪結束後會{ $changes }。

# What the sidebar calls a Task that has no title yet.
main-window-untitled-task = 新任務

## The Task rows: what a turn did and what the Task is doing now.

# What a turn did to its files, when it only changed some. $count is how many.
main-window-tally-changed = 已變更 { $count } 個檔案
# What a turn did to its files, when it only created some. $count is how many.
main-window-tally-created = 已建立 { $count } 個檔案
# What a turn did to its files, when it created some and changed others.
main-window-tally-created-changed = 已建立 { $created } 個檔案，已變更 { $changed } 個
# What the Task is doing, in a word: its message is on its way.
main-window-activity-sending = 正在傳送
# What the Task is doing, in a phrase: it asked a question.
main-window-activity-waiting = 等待你的回答
# What the Task is doing, in a word: the agent is writing its answer.
main-window-activity-writing = 正在撰寫
# What the Task is doing when several tools run at once. $count is how many.
main-window-activity-running-tools = 正在執行 { $count } 個工具
# What the Task is doing, in a word: the agent is thinking.
main-window-activity-thinking = 正在思考
# The name a failure gives a tool call whose tool has no name.
main-window-failed-last-tool = 上次工具呼叫
# What a failed turn says. $name is the tool's name.
main-window-tool-failed = { $name } 失敗
# What a failed turn says, with the reason. $name is the tool's name, $why the first line of its output.
main-window-tool-failed-why = { $name } 失敗：{ $why }

## The settings list's groups and sections.

# A heading over a group of settings sections.
main-window-group-app = 應用程式
# A heading over a group of settings sections.
main-window-group-tasks = 任務
# A heading over a group of settings sections.
main-window-group-you = 個人
# A heading over a group of settings sections.
main-window-group-help = 輔助說明
# A settings section's name in the list; keep it short.
main-window-section-general = 一般
# A settings section's name in the list; keep it short.
main-window-section-hotkeys = 快速鍵
# A settings section's name in the list; keep it short.
main-window-section-defaults = 新任務預設值
# A settings section's name in the list; keep it short.
main-window-section-account = 帳號
# A settings section's name in the list; keep it short.
main-window-section-connectors = 連接器
# A settings section's name in the list; keep it short.
main-window-section-ensemblr = Ensemblr 橋接
# A settings section's name in the list; keep it short.
main-window-section-skills = 技能
# A settings section's name in the list; keep it short.
main-window-section-network = 網路
# A settings section's name in the list; keep it short.
main-window-section-storage = 任務與儲存空間
# A settings section's name in the list; keep it short.
main-window-section-diagnostics = 診斷
# A settings section's name in the list; keep it short.
main-window-section-about = 關於

## The sidebar's foot and the notice banner.

# A Task mark's tooltip while it works.
main-window-mark-working = 進行中
# A Task mark's tooltip while it waits for the user.
main-window-mark-needs-you = 需要你處理
# A Task mark's tooltip when its last turn failed.
main-window-mark-failed = 失敗
# At the foot of the sidebar while the connection to the daemon comes back; keep it short.
main-window-problem-reconnecting = 正在重新連線…
# At the foot of the sidebar when the daemon isn't running; keep it short.
main-window-problem-not-running = Concierge 未執行
# At the foot of the sidebar when the daemon doesn't answer; keep it short.
main-window-problem-not-responding = Concierge 未回應
# At the foot of the sidebar when the daemon can't be reached; keep it short.
main-window-problem-cant-reach = 無法連線至 Concierge
# The Settings button's tooltip. $keys is its keyboard shortcut.
main-window-settings-tip = 設定（{ $keys }）
# The tooltip of a notice's close button.
main-window-dismiss = 關閉
# A notice's button; keep it short.
main-window-remedy-try-again = 重試
# A notice's button; keep it short.
main-window-remedy-check-again = 重新檢查
# A notice's button; keep it short.
main-window-remedy-got-it = 知道了
# A notice's button; keep it short.
main-window-remedy-restart-when-idle = 閒置時重新啟動
# A notice's button; keep it short.
main-window-remedy-restart-now = 立即重新啟動
# A notice's button; keep it short.
main-window-remedy-cancel = 取消
# A notice's button; keep it short.
main-window-remedy-restart-service = 重新啟動服務

# A Task mark's label while it waits for the user's answer to a question.
main-window-mark-needs-your-answer = 需要你的回答
# What a Task says while another Machine is at work on a message from another Account. $by is that Account, $machine the Machine.
main-window-elsewhere-working-on = 正在 { $machine } 上處理 { $by } 的訊息
# What a Task says while another Machine is at work on it. $machine is the Machine's name.
main-window-elsewhere-at-work = 正在 { $machine } 上處理
# The note under a long tool text that was cut. $count is how many characters are not shown.
main-window-more-characters = …另有 { $count } 個字元

## The sidebar's Automations and the row menus shared by Automations, Projects and Tasks.

# The question when the user leaves the Automation editor with unsaved edits.
main-window-automation-discard-question = 要儲存此自動化的變更嗎？
# A button in that question; keep it short.
main-window-automation-keep-editing = 繼續編輯
# A button in that question; keep it short.
main-window-automation-discard = 捨棄
# A button in that question; keep it short.
main-window-automation-save = 儲存
# The sidebar's placeholder when there are no Automations.
main-window-automations-none = 尚無自動化
# The sidebar section's heading over the Automations.
main-window-automations-heading = 自動化
# The sidebar row that starts a new Automation.
main-window-new-automation = 新增自動化
# A row menu's item that renames the row.
main-window-rename = 重新命名
# A row menu's item that turns an Automation's Trigger off.
main-window-automation-disable = 停用
# A row menu's item that turns an Automation's Trigger on.
main-window-automation-enable = 啟用
# A row menu's item that opens the dialog moving a thing to another Account.
main-window-move-to-account = 移至帳號…
# A row menu's item that deletes the row; the question follows.
main-window-delete = 刪除…
# A row menu's submenu that moves a thing into a Project.
main-window-move-to-project = 移至專案
# The submenu's item that takes a thing out of any Project.
main-window-no-project = 無專案

## The title bar's buttons.

# The tooltip of the title bar's button while the sidebar is shown.
main-window-title-hide-sidebar = 隱藏側邊欄
# The tooltip of the title bar's button while the sidebar is hidden.
main-window-title-show-sidebar = 顯示側邊欄
# The tooltip of the window's minimize button.
main-window-title-minimize = 最小化
# The tooltip of the window's restore button.
main-window-title-restore = 還原大小
# The tooltip of the window's maximize button.
main-window-title-maximize = 最大化
# The tooltip of the window's close button.
main-window-title-close = 關閉

## The sidebar's Projects.

# The label of the dialog button that confirms a deletion; keep it short.
main-window-confirm-delete = 刪除
# The placeholder of the box a new Project is named in.
main-window-project-name-placeholder = 為專案命名
# The sidebar's placeholder when there are no Projects.
main-window-projects-none = 尚無專案
# The sidebar section's heading over the Projects.
main-window-projects-heading = 專案
# The tooltip of the button that starts a new Project.
main-window-project-new-tip = 新增專案
# The tooltip of the line under the naming box, which moves the new Project to the next Account. $account is that Account's name.
main-window-project-account-tip = 按一下可選擇 { $account }
# The tooltip of a Project row's button that starts a Task in it.
main-window-project-new-task-tip = 在此專案新增任務
# The tooltip of a Project row's menu button.
main-window-project-actions = 專案操作
# The tooltip of a folded Project's chevron.
main-window-project-show-tasks = 展開任務
# The tooltip of an open Project's chevron.
main-window-project-fold-tasks = 收合任務
# A Project menu's item that opens the Project.
main-window-project-open = 開啟專案
# A Project menu's item that opens the Project's Connectors.
main-window-project-connectors = 連接器…
# A Project menu's item that opens the Project's Instructions.
main-window-project-instructions = 指示
# A Project menu's item that attaches a Folder.
main-window-project-attach-folder = 附加資料夾
# A Project menu's item that attaches a Folder the agent can only read.
main-window-project-attach-folder-read-only = 以唯讀方式附加資料夾
# A Project menu's item that asks where the Project goes.
main-window-project-move-to = 移至…
# A Project row's tooltip when it has no Folders. $name is the Project's name; the name goes on the first line.
main-window-project-tooltip-no-folders = { $name }
    尚無資料夾
# The tooltip of the arrow beside New Chat.
main-window-new-menu-tip = 其他開始方式
# An item of the menu beside New Chat.
main-window-new-cowork-task = 新增協作任務
# An item of the menu beside New Chat.
main-window-new-project = 新增專案

## The sidebar's Tasks.

# The sidebar section's heading over the pinned Tasks.
main-window-tasks-pinned = 已釘選
# The sidebar's placeholder when there are no Tasks.
main-window-tasks-none = 你的任務會顯示在這裡
# The sidebar section's heading over the Tasks.
main-window-tasks-heading = 任務
# A Task menu's item that unpins the Task.
main-window-task-unpin = 取消釘選
# A Task menu's item that pins the Task.
main-window-task-pin = 釘選
# A Task menu's item that opens its Project's directory in the file manager.
main-window-task-open-project-directory = 開啟專案目錄
# The Move to Project submenu's disabled item when there are no Projects.
main-window-task-no-projects = 尚無專案
# The Move to Project submenu's item that takes the Task out of its Project.
main-window-task-remove-from-project = 從專案移除
# The question before deleting a Task. $title is the Task's title.
main-window-task-delete-question = 要刪除「{ $title }」嗎？

## The Setup screen and the welcome screen.

# The Setup screen's title.
main-window-setup-title = 設定 Concierge
# The Setup screen's first paragraph.
main-window-setup-intro = 請在此電腦安裝並登入 Claude Code、Codex 或 Pi。可在下方設定 Claude Code 或 Codex。
# What the Setup screen says while the daemon restarts to use a Harness it found. $harness is the Harness's name.
main-window-setup-restarting = 已找到 { $harness }。Concierge 正在重新啟動背景服務以使用它…
# The line beside the Pi documentation button.
main-window-setup-pi-works = 也可以用 Pi。請參閱 Pi 的文件完成設定。
# The button that opens Pi's documentation.
main-window-setup-pi-docs = Pi 文件
# The Setup screen's button that checks the Harnesses again; keep it short.
main-window-setup-check-again = 重新檢查
# The welcome screen's hint under the question.
main-window-welcome-hint = 開始聊天、在資料夾中工作，或從側邊欄繼續任務。
# The welcome screen's button that starts a Chat; keep it short.
main-window-welcome-new-chat = 新增聊天
# The welcome screen's button that starts a Cowork task; keep it short.
main-window-welcome-new-cowork = 新增協作任務
# The title of the pane shown while nothing answers for the daemon.
main-window-offline-title = Concierge 無法連線至背景服務
# The line under that title.
main-window-offline-detail = 服務回應後，你的聊天、任務和自動化就會重新顯示。Concierge 會繼續嘗試連線。
# The pane's button that reaches for the daemon again; keep it short.
main-window-offline-try-again = 重試

## The sidebar's search.

# The placeholder of the sidebar's search box.
main-window-search-placeholder = 搜尋所有任務
# The sidebar section's heading over the search hits.
main-window-search-results = 搜尋結果
# The sidebar's placeholder when a search matches nothing.
main-window-search-no-match = 沒有符合的結果
# The sidebar's placeholder in an Account group with nothing in it.
main-window-nothing-here = 目前沒有內容
# The tooltip over an Account's heading when the Account syncs. $name is the Account's name, $host the server it syncs through.
main-window-account-syncs-through = { $name }
    透過 { $host } 同步

# The line under the new Project's naming box. $account is the Account it will go in.
main-window-project-in-account = 位於 { $account }

## Notices about an app and a background service of different versions.

# The notice's title when the background service is newer than the app.
main-window-skew-newer-title = 請結束並重新開啟 Concierge 以完成更新。
# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-newer-detail = 此應用程式的版本為 { $app }，背景服務的版本為 { $daemon }。
# The notice's title when the app was updated under a running background service.
main-window-skew-older-title = Concierge 已更新。請重新啟動背景服務以完成更新。
# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-older-detail = 此應用程式的版本為 { $app }，背景服務仍在執行 { $daemon }。選擇閒置時重新啟動，會等進行中的任務結束；立即重新啟動則會停止這些任務，並在你傳送下一則訊息時繼續。
# The notice's title while the app asks the service to restart.
main-window-skew-asking = 正在要求背景服務重新啟動…
# Under the waiting title: when the restart happens.
main-window-skew-waiting-detail = 任務結束後就會立即重新啟動。
# The notice's title while the service restarts.
main-window-skew-restarting = 正在重新啟動背景服務…
# The notice's title when the service couldn't be asked to restart.
main-window-skew-failed = Concierge 無法要求背景服務重新啟動。
# The notice's title while the restart waits for working Tasks. $busy is how many.
main-window-skew-waiting-title = 將在 { $busy } 個任務結束後重新啟動…
# The notice's title when the app is older than a service that speaks another protocol.
main-window-skew-incompatible-newer-title = 請更新 Concierge 以繼續使用。
# Under that title. $app and $daemon are the two protocol versions.
main-window-skew-incompatible-newer-detail = 更新後再重新開啟。此應用程式比背景服務舊（{ $app } 與 { $daemon }）。
# The notice's title when the service speaks an older protocol than the app.
main-window-skew-incompatible-older-title = 請重新啟動服務以完成更新。
# Under that title.
main-window-skew-incompatible-older-detail = 進行中的任務會停止，並在你傳送下一則訊息時繼續。
# The notice's title when the protocol versions are equal but the service refuses.
main-window-skew-incompatible-equal-title = 請重新啟動 Concierge，讓版本一致。

# The header's menu entry for the Task's own scratch folder.
main-window-place-scratch = 暫存區
# The header's menu entry for the Project's own folder.
main-window-place-project-directory = 專案目錄
