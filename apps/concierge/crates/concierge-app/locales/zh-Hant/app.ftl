## The app shell: the tray icon, and the notices the app raises when a request fails.

# The tray menu's first item: brings the Main window forward.
app-tray-open = 開啟 Concierge
# The tray menu's item that opens the Quick panel.
app-tray-quick-panel = 快速面板
# The tray menu's item that starts a new Chat.
app-tray-new-chat = 新增聊天
# The tray menu's item that opens Settings.
app-tray-settings = 設定…
# The tray menu's last item: the only way to end the app (it keeps running with its windows closed).
app-tray-quit = 結束
# The tray icon's tooltip while Tasks wait for the user to allow something or answer.
app-tray-waiting = 有 { $count } 個任務需要你處理

# The error notice or empty-state line when a request has no daemon to go to.
app-cant-reach-concierge-in-the-background = 無法連線至背景執行的 Concierge。

# The notice when a Task is started while another is still being started.
app-concierge-is-already-starting-a-task = Concierge 正在啟動另一個任務。

# The start of a failure notice: starting a new Chat failed. A reason follows it.
app-couldnt-start-a-chat = 無法開始聊天

# The start of a failure notice: starting a Cowork task failed. A reason follows it.
app-couldnt-start-a-cowork-task = 無法開始協作任務

# The start of a failure notice: starting a Task in a Project failed. A reason follows it.
app-couldnt-start-a-task = 無法開始任務

# A failure notice: what failed (a sentence without its full stop, one of the "Couldn't ..." messages), then the reason from the daemon.
app-failed-try-again = { $failure }。請重試。（{ $error }）

# The start of a failure notice: saving an Automation failed. A reason follows it.
app-couldnt-save-the-automation = 無法儲存自動化

# The start of a failure notice: turning an Automation on failed. A reason follows it.
app-couldnt-enable-the-automation = 無法啟用自動化

# The start of a failure notice: turning an Automation off failed. A reason follows it.
app-couldnt-disable-the-automation = 無法停用自動化

# The start of a failure notice: renaming an Automation failed. A reason follows it.
app-couldnt-rename-the-automation = 無法重新命名自動化

# The start of a failure notice: moving an Automation failed. A reason follows it.
app-couldnt-move-the-automation = 無法移動自動化

# The start of a failure notice: deleting an Automation failed. A reason follows it.
app-couldnt-delete-the-automation = 無法刪除自動化

# The start of a failure notice: starting a Run of an Automation failed. A reason follows it.
app-couldnt-start-a-run = 無法開始執行

# The start of a failure notice: making a new secret for an Automation's trigger failed. A reason follows it.
app-couldnt-make-a-new-secret = 無法建立新密鑰

# The notice when the Task's Project is gone from the daemon, so its folder can't be opened.
app-this-task-isnt-in-a-project-any = 此任務已不在專案中。

# The start of a failure notice: opening a folder in the file manager failed. A reason follows it.
app-couldnt-open-the-file-manager = 無法開啟檔案管理員

# The start of a failure notice: opening a file failed. A reason follows it.
app-couldnt-open-the-file = 無法開啟檔案

# The start of a failure notice: showing a file in its folder failed. A reason follows it.
app-couldnt-show-the-file-in-its-folder = 無法在所在的資料夾中顯示檔案

# The notice when a file the user asked to open is gone. `name` is its file name.
app-file-gone = 磁碟上已找不到 { $name }。可能已移動或刪除。

# What the picker says about a Share for a Task the daemon doesn't have. `task` is its id.
app-no-such-task = Concierge 找不到任務 { $task }。請選擇其他任務。

# The reason shown when Settings can't open the global shortcuts' settings because the shortcut service isn't running. Lowercase: it follows a lead-in.
app-global-shortcuts-not-running = 全域快速鍵未啟用

# The start of a failure notice: restarting the daemon's service failed. A reason follows it.
app-couldnt-restart-the-service = 無法重新啟動服務

# The notice when a file chosen as a Skill couldn't be added. `name` is its file name, `reason` why.
app-couldnt-add-skill = 無法將 { $name } 加入技能。（{ $reason }）

# Why a chosen file isn't added as a Skill. Lowercase: it follows a lead-in.
app-skill-too-big = 檔案過大，無法作為技能

# The start of a failure notice: renaming a Task failed. A reason follows it.
app-couldnt-rename-the-task = 無法重新命名任務

# The start of a failure notice: pinning a Task failed. A reason follows it.
app-couldnt-pin-the-task = 無法釘選任務

# The start of a failure notice: unpinning a Task failed. A reason follows it.
app-couldnt-unpin-the-task = 無法取消釘選任務

# The start of a failure notice: moving a Task failed. A reason follows it.
app-couldnt-move-the-task = 無法移動任務

# The start of a failure notice: deleting a Task failed. A reason follows it.
app-couldnt-delete-the-task = 無法刪除任務

# The start of a failure notice: creating a Project failed. A reason follows it.
app-couldnt-create-the-project = 無法建立專案

# The start of a failure notice: renaming a Project failed. A reason follows it.
app-couldnt-rename-the-project = 無法重新命名專案

# The start of a failure notice: deleting a Project failed. A reason follows it.
app-couldnt-delete-the-project = 無法刪除專案

# The start of a failure notice: moving a Project failed. A reason follows it.
app-couldnt-move-the-project = 無法移動專案

# The start of a failure notice: attaching a Folder to a Project failed. A reason follows it.
app-couldnt-attach-the-folder = 無法附加資料夾

# The start of a failure notice: detaching a Folder from a Project failed. A reason follows it.
app-couldnt-detach-the-folder = 無法卸下資料夾

# The start of a failure notice: mapping a Folder to a place on this computer failed. A reason follows it.
app-couldnt-map-the-folder = 無法對應資料夾

# The start of a failure notice: forgetting where a Folder is on this computer failed. A reason follows it.
app-couldnt-forget-where-the-folder-is = 無法清除資料夾的位置

# The start of a failure notice: opening a Project's Instructions failed. A reason follows it.
app-couldnt-open-the-instructions = 無法開啟指示

# The notice when something is asked of Concierge before its setup is finished.
app-concierge-isnt-set-up-yet-finish-on = Concierge 尚未設定。請先在初始設定畫面完成設定。

# The start of a failure notice: starting the install of Claude Code failed. A reason follows it.
app-couldnt-start-installing = 無法開始安裝

# The start of a failure notice: stopping the install of Claude Code failed. A reason follows it.
app-couldnt-stop-installing = 無法停止安裝

# The start of a failure notice: starting Claude's sign-in failed. A reason follows it.
app-couldnt-start-signing-in = 無法開始登入

# The start of a failure notice: cancelling Claude's sign-in failed. A reason follows it.
app-couldnt-cancel-signing-in = 無法取消登入

# The name of the global shortcut that opens or closes the Quick panel, in the desktop's own shortcut settings.
app-open-or-close-the-concierge-quick-panel = 開啟或關閉 Concierge 快速面板

# The name of the global shortcut that sends the copied text to Concierge (macOS), in the desktop's shortcut settings.
app-send-copied-text-to-concierge = 將複製的文字傳送至 Concierge

# The name of the global shortcut that sends the selected text to Concierge (Linux), in the desktop's shortcut settings.
app-send-selection-to-concierge = 將選取的內容傳送至 Concierge

# Why the daemon can't start: the app's code signature was refused. Shown in Settings after a lead-in.
app-bad-signature = macOS 不接受此副本的簽章。請重新安裝 Concierge

# A refusal from macOS's background-service manager. `said` is the system's description, `code` its error code to look up.
app-service-error = { $said }（SMAppService 錯誤 { $code }）

# Why the daemon can't start from an app without its launch agent. Shown in Settings after a lead-in.
app-missing-part = 此 Concierge 副本缺少元件。請重新安裝

# Why the daemon doesn't start while the user has its launch agent turned off. `where` names the macOS settings page.
app-agent-turned-off = Concierge 未獲准在背景執行。請到 { $where } 開啟權限

# Shown when a pasted picture can't be kept (Linux). The two names are environment variables and stay as written.
app-nowhere-for-pictures-linux = 未設定 XDG_CACHE_HOME 或 HOME，無法儲存貼上的圖片。

# Shown when a pasted picture can't be kept (macOS). HOME is an environment variable and stays as written.
app-nowhere-for-pictures-macos = 未設定 HOME，無法儲存貼上的圖片。

# Shown when a picture can't be copied because the desktop has no clipboard Concierge can reach.
app-no-clipboard = 無法將圖片複製到剪貼簿。桌面環境未提供 Wayland 資料控制或 X11。

# What the Automation form says once a save went through.
app-saved = 已儲存。

# What the Automation form says once Run now started a Run on this computer.
app-started-a-run-it-shows-under-runs = 已開始執行。可在「執行」查看。

# What the Automation form says once its trigger's secret was replaced.
app-made-a-new-secret-the-old-one = 已建立新密鑰，舊密鑰已失效。

# What the Automation editor says when there is nowhere to write the prompt file.
app-concierge-cant-find-your-cache-directory-so = Concierge 找不到快取目錄，無法在編輯器中開啟提示詞。

# The start of a failure notice: opening an Automation's prompt in the user's editor failed. A reason follows it.
app-couldnt-open-the-prompt-in-your-editor = 無法在編輯器中開啟提示詞

# What the Automation editor says once it took in a save from the user's editor.
app-took-in-the-prompt-you-saved-in = 已讀取你在編輯器中儲存的提示詞。選擇「儲存」即可保留。

app-couldnt-read-the-prompt-you-saved = 無法讀取你在編輯器中儲存的提示詞

# The notice when the composer's @ file search failed. `error` says why.
app-couldnt-look-for-files = 無法搜尋檔案。（{ $error }）

# The start of a failure notice: sending the user's answer to a Computer use request failed. A reason follows it.
app-couldnt-send-your-answer = 無法送出你的回答

# The start of a failure notice: stopping a Computer use session failed. A reason follows it.
app-couldnt-stop-computer-use = 無法停止電腦操作

# The start of a failure notice: starting a Computer use session failed. A reason follows it.
app-couldnt-start-computer-use = 無法開始電腦操作

# What "Couldn't change ..." names when several Connectors were changed at once. Lowercase: it sits inside a sentence.
app-the-connectors = 連接器

# The notice when saving a Connector's setting failed. `subject` is the Connector's name, or "the Connectors"; `error` says why.
app-couldnt-change-connectors = 無法變更{ $subject }。請重試。（{ $error }）

# The notice when reading Ensemblr's Projects failed. `what` is the sentence saying it, `error` why.
app-links-read-failed = { $what }。（{ $error }）

# The folder chooser's confirm button (it attaches the chosen Folder).
app-attach = 附加

# What the UI says when the folder chooser can't open on Linux. The portal package names stay as written.
app-no-file-chooser-linux = Concierge 無法開啟檔案選擇器。請安裝提供檔案選擇器的 XDG 桌面入口，例如 xdg-desktop-portal-gtk 或 xdg-desktop-portal-kde。

# What the UI says when the folder chooser can't open on macOS.
app-no-file-chooser-macos = Concierge 無法開啟檔案選擇器。

# What a picture's placeholder says when the daemon couldn't be asked about it.
app-couldnt-ask-for-it-it-shows-once = 無法送出請求。Concierge 恢復後就會顯示。

# Why a picture isn't shown: it is outside the Task's Folders.
app-picture-its-outside-this-tasks-folders = 圖片位於此任務的資料夾範圍之外。

# Why a picture isn't shown: loading pictures from the web is off.
app-picture-pictures-from-the-web-are-off-in = 設定中已關閉網路圖片。

# Why a picture isn't shown: its web address isn't https.
app-picture-its-address-isnt-secure-so-it-wasnt = 位址不安全，未載入圖片。

# Why a picture isn't shown: the Task's Access level can't reach the web.
app-picture-this-tasks-access-level-doesnt-reach-the = 此任務的存取層級無法連上網路。

# Why a picture isn't shown: the file doesn't exist.
app-picture-theres-no-such-file = 找不到檔案。

# Why a picture isn't shown: the file is over the size limit.
app-picture-its-larger-than-10-mb = 大小超過 10 MB。

# Why a picture isn't shown: the file isn't an image.
app-picture-it-isnt-a-picture = 這不是圖片。

# Why a picture isn't shown: the address didn't answer.
app-picture-couldnt-reach-it = 無法存取。

# Why a picture isn't shown: its address is on the local network, which answers can't reach.
app-picture-local-address = 圖片位於此電腦的區域網路，回覆無法存取。

# What the dialog says when the Accounts pane was busy at its last step.
app-another-request-about-the-accounts-is-running = 正在處理另一項帳號請求。請稍後重試。

# The notice when deleting a Memory file failed. `name` is the file's name, `error` why.
app-couldnt-delete-memory-file = 無法刪除 { $name }。請重試。（{ $error }）

# The start of a failure notice: changing the Task's model failed. A reason follows it.
app-couldnt-change-the-model = 無法變更模型

# The start of a failure notice: changing the Task's thinking level failed. A reason follows it.
app-couldnt-change-the-thinking-level = 無法變更思考程度

# The start of a failure notice: changing the Task's agent (Harness) failed. A reason follows it.
app-couldnt-change-the-agent-for-this-task = 無法變更此任務的代理程式

# The start of a failure notice: changing which Account a Task syncs to failed. A reason follows it.
app-couldnt-change-where-this-task-syncs = 無法變更此任務的同步位置

# The start of a failure notice: changing the Task's Access level; `access` is the level's name failed. A reason follows it.
app-couldnt-change-access = 無法將存取層級改為「{ $access }」

# The start of a failure notice: turning a Grant on for a Task failed. A reason follows it.
app-couldnt-switch-grant-on = 無法開啟 { $grant }

# The start of a failure notice: turning a Grant off for a Task failed. A reason follows it.
app-couldnt-switch-grant-off = 無法關閉 { $grant }

# The open panel's button when Open with… asks which app to use.
app-open = 開啟

# What the Share picker says when there is nothing to send.
app-theres-nothing-to-share = 沒有可分享的內容。

# What the Share picker says when the shortcut found no selected text and the clipboard is empty.
app-no-text-is-selected-and-the-clipboard = 未選取文字，剪貼簿也沒有文字。

# Notice when the AppImage couldn't install itself as the app started. { $reason } is the system's own error, in English.
app-couldnt-set-up-start-at-login = 無法將 Concierge 設定為登入時開啟。請在終端機使用 --install 執行 AppImage 以重試。（{ $reason }）
