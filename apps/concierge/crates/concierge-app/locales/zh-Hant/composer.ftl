## The composer: its buttons, popups, strips, the model picker's words, and the dialogs that move things between Accounts.

# The composer button that opens the file chooser. Tooltip.
composer-attach-files = 附加檔案
# The Remove button on an Attachment chip. Tooltip.
composer-attachment-remove = 移除此附件
# The composer's Stop button, while a turn runs. Tooltip and accessibility label.
composer-stop = 停止
# The composer's Send button. Accessibility label; the tooltip is the send key.
composer-send = 傳送

# What the empty field says: $agent is the Harness's agent name, such as Claude. Keep it on one line.
composer-placeholder = 想問 { $agent } 什麼都可以。輸入 / 選擇指令，輸入 @ 選擇檔案。

# Shown when a directory is dropped on the composer.
composer-attachments-no-folders = 資料夾無法隨訊息傳送。請用輸入框下方的 + 將它附加到任務。

# Shown when a directory is dropped on the Quick panel, which has no button that attaches a Folder.
composer-attachments-no-folders-quick = 資料夾無法隨訊息傳送。請在主視窗中打開任務，在那裡附加。

# Shown when more files are added than a message takes. $max is the limit.
composer-attachments-too-many = 一則訊息最多可附加 { $max } 個附件。

## The "/" and "@" popups.

# The tag on a slash command that only works in Claude Code's terminal; keep it short.
composer-popup-terminal-only = 僅限終端機
# The file popup, while the first search runs.
composer-popup-searching = 正在搜尋檔案…
# The file popup, when nothing matched.
composer-popup-no-files = 沒有檔案
# What the "@" popup calls where a file was found; keep it short.
composer-place-folder = 資料夾
composer-place-project = 專案
composer-place-scratch = 暫存區
composer-place-output = 輸出
composer-place-home = 家目錄

## The model picker.

# What the model picker says for a model or thinking level left to the Harness when it can't name it.
composer-model-default = 預設
# The model button's tooltip before the Harness has started and listed its models. $agent is the Harness's agent name.
composer-model-tip-empty = { $agent } 啟動後會顯示模型
# The model button's tooltip once models are listed.
composer-model-tip = 從下一則訊息開始，此任務會使用所選的模型和思考程度
# The picker's empty state. $agent is the Harness's agent name.
composer-model-empty = { $agent } 啟動後會顯示模型。
# Why another Harness's models can't be picked once the Task has sent. $harness is the Harness's name.
composer-model-held = 開始新任務以使用 { $harness }
# The picker's footer menu heading for the Task's Access level.
composer-footer-access = 存取層級
# The picker's footer menu heading for the Task's Approval mode.
composer-footer-approval = 核准模式

## The context window meter.

# The meter popover's title.
composer-context-title = 上下文視窗
# How much of the context window is used. $percent is a whole number.
composer-context-used = 已使用 { $percent }%

## The Folders this Machine hasn't mapped, above the composer.

# What the strip says when the daemon refused a message for Folders it can't name here.
composer-unmapped-refused = 有資料夾不在此裝置上。
# The strip's button that sends the message anyway, when one Folder is unmapped.
composer-unmapped-send-without-one = 略過並傳送
# The same button when several Folders are unmapped.
composer-unmapped-send-without-many = 全部略過並傳送
# The button that asks for the directory a Folder is in here, when several Folders are listed. $name is the Folder's name.
composer-unmapped-map-named = 對應 { $name }…
# The same button when one Folder is listed.
composer-unmapped-map = 對應…
# That button's tooltip for a Folder attached on another Machine. $machine is that Machine's name, $path where it sits.
composer-unmapped-attached-on = 已在 { $machine } 上附加為 { $path }

## The voice button's status line.

# A failed dictation's button that tries again.
composer-voice-retry = 重試
# A failed dictation's button that downloads the speech model again.
composer-voice-redownload = 重新下載

## The Ensemblr Bridge strip.

# The button that opens Settings' Ensemblr Bridge section; keep it short.
composer-bridge-defaults = 預設值…
# That button's tooltip.
composer-bridge-defaults-tip = 開啟設定中的「Ensemblr 橋接」

## Where a Task syncs: the Account chip and its menu, and the sign-out and move dialogs.

# The line under This Machine only in a picker.
composer-placement-this-machine-detail = 僅保留在此裝置，不會傳送到同步伺服器。
# What a group, a picker or a mark calls a thing whose Account this Machine has left.
composer-placement-unknown-account = 其他帳號
# The composer's Account chip tooltip, after the Account's name and detail.
composer-placement-chip-tooltip = 設定此任務的同步位置。請在傳送前選擇。
# The name of the place for things that never sync.
composer-placement-this-machine-only = 僅限此裝置
# The line under an Account this Machine has left, in a picker.
composer-placement-account-gone = 此裝置已登出該帳號。
# The line under an Account that has an Alias. $email is its address, $host its server.
composer-placement-detail-alias = { $host } 上的 { $email }
# The line under an Account in a picker. $host is its server.
composer-placement-detail-syncs = 透過 { $host } 同步

# A count in the sign-out line.
composer-placement-count-project = { $count } 個專案
composer-placement-count-task = { $count } 個任務
composer-placement-count-automation = { $count } 項自動化
composer-placement-count-skill = { $count } 項技能
# Joins the counts in the sign-out line. $rest is the earlier counts, already separated by commas.
composer-placement-list-end = { $rest } 和 { $last }

# The sign-out dialog's line when nothing of the Account is here.
composer-placement-leaving-none = 此裝置沒有此帳號的資料。
# What signing out removes. $list is the counts, such as "2 Projects and 1 Task". The Sync server keeps them.
composer-placement-leaving-kept = { $list } 將從此裝置移除。同步伺服器會保留這些資料，之後用復原金鑰重新登入即可取回。
# The same when a Project is among them.
composer-placement-leaving-kept-projects = { $list } 將從此裝置移除。同步伺服器會保留這些資料，之後用復原金鑰重新登入即可取回。移除專案時也會移除其中的任務、記憶和自動化。
# What signing out removes when this is the Account's last Machine, so the server keeps nothing.
composer-placement-leaving-last = { $list } 將從此裝置移除。
# The same when a Project is among them.
composer-placement-leaving-last-projects = { $list } 將從此裝置移除。移除專案時也會移除其中的任務、記憶和自動化。

# The warning when this Machine is the Account's last.
composer-placement-last-machine = 這是此帳號最後一部裝置。登出後，同步伺服器將刪除帳號及其中所有資料。此操作無法復原。
# The warning when the server's list of Machines hasn't been read.
composer-placement-last-machine-maybe = 同步伺服器尚未提供裝置清單，此裝置可能是帳號最後一部裝置。若是如此，登出後同步伺服器將刪除帳號及其中所有資料。此操作無法復原。
# The sign-out dialog's title. $account is the Account's address.
composer-placement-sign-out-question = 要登出 { $account } 嗎？
# The sign-out dialog's title once the sign-out failed.
composer-placement-sign-out-failed = 無法登出 { $account }
# The sign-out dialog's checkbox, followed by a picker of where to move things.
composer-placement-move-first = 先將資料移至
# The sign-out dialog's body while it counts what leaves.
composer-placement-counting = 正在統計將從此裝置移除的資料…
# The sign-out dialog's button while things move. $done is the one being moved, $total how many.
composer-placement-signing-progress = 正在移動第 { $done } 項，共 { $total } 項…
# The sign-out dialog's button while it signs out.
composer-placement-signing-out = 正在登出…
# The sign-out dialog's button when this is the Account's last Machine.
composer-placement-sign-out-delete = 登出並刪除帳號
# The sign-out dialog's button.
composer-placement-sign-out = 登出

# The move dialog's line for a Project: what moves with it. Nothing is removed from a server.
composer-placement-move-project = 其中的任務、指示、記憶和自動化會一起移動。
# The same for a Project that syncs through $host, whose first copy is removed.
composer-placement-move-project-removed = 其中的任務、指示、記憶和自動化會一起移動。原資料將從 { $host } 永久移除。
# The move dialog's line for an Automation.
composer-placement-move-automation = 其中的執行記錄會一起移動。
# The same for an Automation that syncs through $host.
composer-placement-move-automation-removed = 其中的執行記錄會一起移動。原資料將從 { $host } 永久移除。
# The move dialog's line for a Task or a Skill that syncs through $host.
composer-placement-move-removed = 原資料將從 { $host } 永久移除。
# The move dialog's title. $name is the thing's name.
composer-placement-move-question = 移動「{ $name }」
# The move dialog's title once the move failed.
composer-placement-move-failed = 無法移動「{ $name }」
# The move dialog's label before the picker of where to move to.
composer-placement-move-to = 移至
# The move dialog's button while it moves.
composer-placement-moving = 正在移動…
# The move dialog's button after a refusal.
composer-placement-move-retry = 重試
# The move dialog's button.
composer-placement-move = 移動

# The strip above the composer for a message that takes files from another Account's things to the Task's server. $count is the number of files, $from picks the source (machine, others or account), $name is the Account's name, $host the server.
composer-placement-reach = 這則訊息會將{ $from ->
    [machine] 僅保留在此裝置上的
    [others] 其他帳號中的
   *[account] { $name } 中的
    } { $count } 個檔案傳送到 { $host }。

## The Quick panel, the file right-click menu and the daemon start notices.

# Quick panel, Account picker button tooltip. $account is the Account the next click moves to.
composer-quick-account-tip = 此聊天的同步位置。按一下可選擇 { $account }。

# Quick panel, line under the box while no Harness is set up.
composer-quick-setup-missing = Concierge 尚未設定。

# Quick panel, button beside that line; opens Concierge's Setup screen. Keep it short.
composer-quick-setup-open = 開啟 Concierge

# Quick panel, button that moves the Chat to the Main window. Keep it short.
composer-quick-pop-out = 在獨立視窗開啟

# Quick panel, the agent's name before the daemon names a Harness; the subject of the sentences below.
composer-quick-agent-generic = 代理程式

# Quick panel, working line while the agent has not answered yet. $agent is its name.
composer-quick-thinking = { $agent } 正在思考…

# Quick panel, card title when the Chat waits for a permission. $agent is its name.
composer-quick-permission-title = { $agent } 需要你的允許才能繼續

# Quick panel, the card's explanation.
composer-quick-permission-why = 請在主視窗回答。

# Quick panel, the card's button; opens the permission in the Main window.
composer-quick-permission-review = 檢視權限請求

# File menu, item that opens the file.
composer-menu-open = 開啟

# File menu, item that shows the file in the file manager.
composer-menu-show-in-folder = 在資料夾中顯示

# File menu, item that asks which app opens the file.
composer-menu-open-with = 開啟方式…

# File menu, item that puts the file's path on the clipboard.
composer-menu-copy-path = 複製路徑

# File menu, item that puts the picture on the clipboard.
composer-menu-copy-image = 複製圖片

# File menu, item that makes a SKILL.md a new Skill.
composer-menu-add-to-skills = 加入技能…

# File menu, greyed-out line when the file is gone.
composer-menu-missing = 磁碟上已找不到此檔案

# Error notice when copying a picture fails. $reason is the system's reason.
composer-menu-copy-image-failed = 無法複製圖片。請重試。（{ $reason }）

# Settings note under Restart on macOS: what restarting goes through.
composer-parts-service-restarts-launchd = 重新啟動背景服務程式的 launchd 代理程式。

# Settings note under Restart on Linux: what restarting goes through.
composer-parts-service-restarts-systemd = 重新啟動背景服務程式的 systemd 使用者單元。

# Notice title when the app could not start the daemon.
composer-parts-service-failed-title = 無法在背景啟動 Concierge。

# Notice detail. $reason is why it failed.
composer-parts-service-failed-detail = 選擇「重試」或等待 Concierge 自動重試。（{ $reason }）

# Notice title when the daemon starts but keeps stopping.
composer-parts-service-stopping-title = Concierge 在背景執行時一再停止。

# Notice detail. $log says where to look: a file path on macOS, a command on Linux.
composer-parts-service-stopping-detail = 請選擇「重試」。如果仍然停止，可查看記錄了解原因：{ $log }。

# Notice title while the app starts the daemon.
composer-parts-service-starting = 正在啟動 Concierge…

# Shown in the history when Edit can't put a message back. $held is how many Attachments the message box holds, $most how many a message takes.
composer-too-many-attachments = 訊息輸入區有 { $held } 個附件，但一則訊息最多只能附加 { $most } 個。請先移除部分附件，再選擇「編輯」。
