
## Settings: the model and state layers (defaults, storage, network, about, shortcuts, skills, open at login, keys)

# Defaults for new Tasks, line at the top of the pane. `concierge chat` is a command; keep it in backticks.
settings-m-defaults-applies-to = 適用於從主視窗、快速面板和 `concierge chat` 開始的新任務。自動化會保留各自的設定。

# Defaults for new Tasks, note under the "Follow my last choice" switch.
settings-m-defaults-follow-note = 變更任務的存取層級或核准模式時，新任務也會採用此設定。

# Note after a change switched Grants off. { $name } is a Grant such as Browser control, { $level } the Access level.
settings-m-defaults-off-one = 「{ $level }」不允許使用 { $name }，因此已關閉。

# Same for several Grants. { $names } is a list of Grants.
settings-m-defaults-off-many = 「{ $level }」不允許使用 { $names }，因此已關閉。

# Confirm dialog title before every new Task starts at Full access.
settings-m-defaults-full-title = 要讓所有新任務使用「完整存取」嗎？

# Confirm dialog text for Full access.
settings-m-defaults-full-detail = 新任務會以你的身分操作，無隔離限制。

# Confirm button for Full access.
settings-m-defaults-full-confirm = 使用「完整存取」

# Confirm dialog title before every new Task starts in Never ask mode.
settings-m-defaults-never-ask-title = 要讓所有新任務使用「一律不詢問」嗎？

# Confirm dialog title before every new Task starts in Auto mode.
settings-m-defaults-auto-title = 要讓所有新任務使用「自動」嗎？

# Confirm dialog text for Auto mode.
settings-m-defaults-auto-detail = 新任務會直接執行存取層級內的任何操作，不會先詢問。

# Confirm button for Auto mode.
settings-m-defaults-auto-confirm = 使用「自動」

# Confirm dialog title before a Grant is on for every new Task. { $grant } is the Grant's name.
settings-m-defaults-grant-title = 要讓所有新任務啟用 { $grant } 嗎？

# Confirm dialog text for the browser control Grant.
settings-m-defaults-grant-detail-browser = 新任務將能使用你目前已登入的瀏覽器。

# Confirm dialog text for the computer use Grant.
settings-m-defaults-grant-detail-computer = 每輪經你允許後，新任務就能查看螢幕並操作滑鼠與鍵盤。

# Confirm button for a Grant. { $grant } is the Grant's name.
settings-m-defaults-grant-confirm = 開啟 { $grant }

# Access level row note. { $note } is what the level allows, { $names } the Grants it switches off.
settings-m-defaults-level-switches-off = { $note } 會關閉 { $names }。

# Approval mode row note for Ask.
settings-m-defaults-mode-ask = 每次寫入、執行 Shell 指令或對外操作前都會詢問。

# Approval mode row note for Auto.
settings-m-defaults-mode-auto = 可直接操作，但永久刪除任務暫存區以外的檔案前會先詢問。

# Approval mode row note for Never ask. Ask first is a Connector setting.
settings-m-defaults-mode-never-ask = 直接執行，只有使用設為「先詢問」的連接器時才會詢問。

# Model and thinking level lists, first row: Claude Code's own default.
settings-m-defaults-claude-code-default = Claude Code 預設值

# Model list, shown while Claude Code has not said which models it offers.
settings-m-defaults-models-unknown = Claude 啟動後會顯示模型。

# Model list, line under the first row when Claude Code gives no description.
settings-m-defaults-whichever-model = 使用 Claude Code 選擇的模型。

# Model list, line under the first row when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-in-use-until = 會持續使用，直到 Claude Code 再次提供 { $name }。

# Model list, warning when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-no-longer-offered = Claude Code 已不再提供 { $name }。新任務將使用 Claude Code 的預設值。

# Model name with the 1M token context suffix. { $name } is the model alias, such as Sonnet.
settings-m-defaults-wide-context = { $name }（100 萬詞元上下文）

# Thinking level row, line under Claude Code default.
settings-m-defaults-think-default-detail = 由 Claude Code 決定思考時間。

# Thinking level row name.
settings-m-defaults-think-low = 低

# Thinking level row, line under Low.
settings-m-defaults-think-low-detail = 最快

# Thinking level row name.
settings-m-defaults-think-medium = 中

# Thinking level row, line under Medium.
settings-m-defaults-think-medium-detail = 均衡

# Thinking level row name.
settings-m-defaults-think-high = 高

# Thinking level row, line under High.
settings-m-defaults-think-high-detail = 深入

# Thinking level row name.
settings-m-defaults-think-xhigh = 極高

# Thinking level row, line under Extra high.
settings-m-defaults-think-xhigh-detail = 更深入

# Thinking level row name.
settings-m-defaults-think-max = 最高

# Thinking level row, line under Max.
settings-m-defaults-think-max-detail = 最深入

# Storage settings, line at the top of the pane.
settings-m-storage-intro = 查看任務以及 Concierge 和任務在此電腦儲存的所有資料，包括已刪除的任務。在此移除的檔案會移到垃圾桶。

# Storage settings, line under the "Clean up deleted Tasks" button: what it takes and what it leaves.
settings-m-storage-cleanup-line = 包括任務暫存區及其代理程式的工作階段檔案。任務在你的資料夾或家目錄建立的檔案會保留，可在「任務」逐一移除。

# Storage settings, line above the list of Tasks.
settings-m-storage-tasks-line = 列出所有現有任務及仍有檔案留在磁碟上的已刪除任務，並顯示各自保留的資料。勾選多個任務即可一併刪除。

# Storage settings, line above the orphans: files that belong to no Task.
settings-m-storage-orphans-line = 找不到對應任務的暫存資料夾和 Claude Code 檔案。

# Storage settings, note under the speech model row: what removing it costs.
settings-m-storage-speech-model-note = 下次使用聽寫時會重新下載所需的模型。

# Storage settings, tooltip on a disabled Move to trash button for a live Task's Scratch or Claude Code files.
settings-m-storage-in-use = 任務仍在使用此項目。刪除任務即可移除。

# Storage settings, tooltip on a disabled Move to trash button for an Output outside the cleanable folders.
settings-m-storage-outside = 此項目位於 Concierge 可清理的資料夾範圍之外。

# Storage settings, title for a Task that has no title yet.
settings-m-storage-untitled = 未命名

# Storage settings, filter choice: all Tasks, live and deleted.
settings-m-storage-shown-all = 全部

# Storage settings, filter choice: only Tasks that were not deleted.
settings-m-storage-shown-live = 現有

# Storage settings, filter choice: only deleted Tasks.
settings-m-storage-shown-deleted = 已刪除

# Storage settings, sort choice: largest first.
settings-m-storage-sort-size = 大小

# Storage settings, sort choice: latest first.
settings-m-storage-sort-date = 日期

# Storage settings, Project filter choice for a Project without a name.
settings-m-storage-unnamed-project = 未命名的專案

# Storage settings, Project filter choice for Tasks in no Project.
settings-m-storage-no-project = 無專案

# Storage settings, Project filter button when no Project is picked.
settings-m-storage-all-projects = 所有專案

# Dialog title before a deleted Task is removed from the Sync server. { $title } is the Task's title.
settings-m-storage-remove-title = 要從伺服器移除「{ $title }」嗎？

# Dialog text under that title. { $server } is the Sync server's host.
settings-m-storage-remove-note = 記錄、檔案和已發佈的副本會從 { $server } 永久刪除。你的裝置和協作者的裝置會在下次同步時移除各自的副本，同步前仍會保留。這項操作無法復原。

# Task title used inside the remove-from-server question when the Task has no title.
settings-m-storage-untitled-task = 未命名的任務

# Line under a Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-active = 上次活動：{ $when }

# Line under a deleted Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-deleted = 刪除時間：{ $when }

# Storage totals bar legend: Task Scratch folders.
settings-m-storage-share-scratch = 暫存區

# Storage totals bar legend: files attached to messages.
settings-m-storage-share-attachments = 附件

# Storage totals bar legend: Outputs kept outside a Scratch folder.
settings-m-storage-share-outputs-elsewhere = 暫存區以外的輸出

# Storage totals bar legend: Claude Code session files.
settings-m-storage-share-claude-sessions = Claude Code 工作階段

# Storage totals bar legend: Codex session files.
settings-m-storage-share-codex-sessions = Codex 工作階段

# Storage totals bar legend: Pi session files.
settings-m-storage-share-pi-sessions = Pi 工作階段

# Storage totals bar legend: Muse Code session files.
settings-m-storage-share-muse-sessions = Muse Code 工作階段

# Storage totals bar legend: downloaded speech models.
settings-m-storage-share-speech-models = 語音模型

# Storage totals bar legend: Concierge's database.
settings-m-storage-share-database = 資料庫

# Storage item kind label: a Scratch folder.
settings-m-storage-kind-scratch = 暫存區

# Storage item kind label: an Output the Task created.
settings-m-storage-kind-created = 已建立

# Storage item kind label: an Output the Task changed.
settings-m-storage-kind-changed = 已變更

# Storage item kind label: a folder the Task works in.
settings-m-storage-kind-work-folder = 工作資料夾

# Storage item kind label: the downloaded speech model.
settings-m-storage-kind-speech-model = 語音模型

# Storage item line when the file is gone.
settings-m-storage-missing = 找不到

# Storage item line. { $size } is a size such as 2.1 MB.
settings-m-storage-in-attachments = 附件共 { $size }

# Storage item line for an Output or work folder inside the Task's Scratch.
settings-m-storage-in-scratch = 位於任務的暫存區

# Summary of files a bulk action moves to the trash, such as "3 items, 2.1 MB".
settings-m-storage-batch-summary = { $count } 個項目，共 { $size }

# Count of files, such as "3 items".
settings-m-storage-items = { $count } 個項目

# Message after files were moved to the trash. { $size } is the space freed.
settings-m-storage-trashed = 已將 { $count } 個項目（{ $size }）移到垃圾桶。

# Storage settings, tooltip on a deleted Task that can't be picked for bulk cleanup.
settings-m-storage-nothing-to-clean = 只剩你的資料夾或家目錄中的檔案，請逐一移除。

settings-m-storage-hidden-tasks = 已隱藏 { $count } 個磁碟上沒有任何內容的已刪除任務。

# Storage settings, bulk summary under the list. "Tasks" are Concierge Tasks.
settings-m-storage-bulk-summary = { $count } 個任務，共 { $size }

# Dialog title before deleting one picked Task. { $title } is the Task's title.
settings-m-storage-bulk-delete-one = 要刪除「{ $title }」嗎？

# Dialog title before deleting several picked Tasks.
settings-m-storage-bulk-delete-many = 要刪除 { $count } 個任務嗎？

# Dialog text when the one picked Task was deleted already. { $size } is the space its files take.
settings-m-storage-bulk-description-already-one = 此任務已刪除。暫存區和工作階段檔案（{ $size }）會移到垃圾桶。任務在你的資料夾或家目錄建立的檔案會保留。

# Dialog text when every picked Task was deleted already.
settings-m-storage-bulk-description-already-many = 這些任務已刪除。暫存區和工作階段檔案（{ $size }）會移到垃圾桶。任務在你的資料夾或家目錄建立的檔案會保留。

# Dialog text when the one picked Task is live.
settings-m-storage-bulk-description-live-one = 對話會刪除，暫存區和工作階段檔案（{ $size }）會移到垃圾桶。任務在你的資料夾或家目錄建立的檔案會保留。

# Dialog text when several live Tasks are picked.
settings-m-storage-bulk-description-live-many = 對話會刪除，暫存區和工作階段檔案（{ $size }）會移到垃圾桶。任務在你的資料夾或家目錄建立的檔案會保留。

# Dialog text when live Tasks are picked together with exactly one that was deleted already.
settings-m-storage-bulk-description-mixed-one = 對話會刪除，暫存區和工作階段檔案（{ $size }）會移到垃圾桶。其中 1 個任務已刪除，目前只剩檔案。任務在你的資料夾或家目錄建立的檔案會保留。

# Dialog text when live Tasks are picked together with { $already } that were deleted already (two or more).
settings-m-storage-bulk-description-mixed-many = 對話會刪除，暫存區和工作階段檔案（{ $size }）會移到垃圾桶。其中 { $already } 個任務已刪除，目前只剩檔案。任務在你的資料夾或家目錄建立的檔案會保留。

# Storage settings, row over the list while nothing is picked.
settings-m-storage-select-all = 全選

# Storage settings, row over the list. { $picked } of { $selectable } Tasks are picked and take { $size }.
settings-m-storage-selection-line = 已選 { $picked }／{ $selectable } · { $size }

# Message after Tasks were deleted from the Storage list.
settings-m-storage-bulk-deleted = 已刪除 { $count } 個任務。

# Error when the one live Task could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-one = 無法刪除任務。（{ $error }）

# Error when some of several live Tasks could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-many = { $asked } 個任務中有 { $failed } 個無法刪除。（{ $error }）

# Delete Task dialog text when the Task's storage was not read yet.
settings-m-storage-deletion-general = 對話會刪除，暫存區和工作階段檔案會移到垃圾桶。任務在你的資料夾中變更的檔案會保留。

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-scratch = 暫存區（{ $size }）

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-claude = Claude Code 工作階段（{ $size }）

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-codex = Codex 工作階段（{ $size }）

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-pi = Pi 工作階段（{ $size }）

# Part of the delete question: the Muse Code session. { $size } is its size, such as 48 KB.
settings-m-storage-deletion-muse = Muse Code 工作階段（{ $size }）

# Delete Task dialog text when no files go to the trash.
settings-m-storage-deletion-nothing = 對話會刪除。

# Delete Task dialog text when one thing goes to the trash. { $what } is such as "its Scratch (2.1 MB)".
settings-m-storage-deletion-one = 對話會刪除，{ $what } 會移到垃圾桶。

# Delete Task dialog text when two things go to the trash.
settings-m-storage-deletion-two = 對話會刪除，{ $first } 和 { $second } 會移到垃圾桶。

# Delete Task dialog, added after the text above when the Task created Outputs outside its Scratch.
settings-m-storage-deletion-with-outputs = { $moved } 此任務也建立了下列檔案。勾選的檔案才會移除。

# Network settings, line at the top of the pane: what the lists are for and when a change takes hold.
settings-m-network-applies-to = 低於「家目錄存取」的任務和執行會在代理程式下次啟動時套用此設定。已在執行的代理程式仍使用啟動時的主機清單。

# Network settings note on what no list can do. `:28981` is a port.
settings-m-network-ports-note = 低於「家目錄存取」的任務只能連線至 80 和 443 連接埠。若需要其他連接埠，例如 Paperless 的 `:28981`，請使用「家目錄存取」。

# Network settings note on why a host on this computer can stay blocked after it was added.
settings-m-network-localhost-note = 只指向此電腦的名稱會繼續封鎖，除非清單也列出 `localhost` 或其位址。

# Network settings line above the user's own hosts. Folder access and Sandboxed are access levels.
settings-m-network-your-hosts-line = 「資料夾存取」可連線至這些主機。「沙盒」只能連線至代理程式執行工具所需的主機。

# Network settings line above a Connector's hosts. Home access, Sandboxed are access levels.
settings-m-network-servers-line = 在低於「家目錄存取」的所有層級（包括「沙盒」），每個連接器都能連線至自己的主機。

# Network settings line above the built-in hosts.
settings-m-network-built-in-line = 所有任務都已可連線至這些主機。

# Network settings line above the hosts a Task's proxy refused.
settings-m-network-refused-line = 任務曾嘗試連線至這些主機，但遭到拒絕。加入主機後，「資料夾存取」也能連線。

# Alert note when the network settings file is invalid; what is wrong with the file shows under it.
settings-m-network-problem-note = 修復網路設定檔前，低於「完整存取」的任務無法開始。請開啟設定檔、修正下方的問題，再重試。

# Placeholder of the host field while it is empty.
# Same as English.
settings-m-network-placeholder = example.com

# Refusal under the host field when the host is already listed. { $host } is the typed host.
settings-m-network-already-in-list = 清單中已有 `{ $host }`。

# Refusal under the host field when a listed pattern covers the typed host.
settings-m-network-list-covers = 清單中的 `{ $listed }` 已涵蓋 `{ $host }`。

settings-m-network-invalid = `{ $host }` 不是主機名稱、`*.` 萬用字元或 IP 位址。
settings-m-network-apex = 這涵蓋 { $apex } 的子網域，但不包括 { $apex } 本身。如果也需要，請另外加入 { $apex }。
settings-m-network-shared-service = { $service } 為任何人代管網站，因此 *.{ $service } 會讓任務連到其中所有網站，包括陌生人的。請改填確切的主機。
settings-m-network-top-level = *.{ $domain } 涵蓋 .{ $domain } 底下的所有網站。請改填你需要的主機。

# Refusal under the host field when a built-in host is reached at every access level.
settings-m-network-reached-every-level = 所有層級都已可連線至 `{ $host }`。

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-every-level-through = 所有層級都已可透過 `{ $through }` 連線至 `{ $host }`。

# Refusal under the host field when a built-in host is reached by Folder access.
settings-m-network-reached-folder-access = 「資料夾存取」已可連線至 `{ $host }`。

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-folder-access-through = 「資料夾存取」已可透過 `{ $through }` 連線至 `{ $host }`。

# About, and the copied version info: the build of a development build.
settings-m-about-development-build = 開發版本

# About, "Installed" row: the app was built from source, not installed as an AppImage or from Nix.
settings-m-about-install-mac-app = Mac 應用程式
settings-m-about-install-source = 從原始碼建置

# Copied version info line. { $build } is a commit and date, or the development build text.
settings-m-about-build-line = 建置版本：{ $build }

# Copied version info line. { $install } is AppImage, Nix or the built-from-source text.
settings-m-about-installed-line = 安裝方式：{ $install }

# Copied version info line. { $id } is the app id, such as dev.ensemblr.concierge.
settings-m-about-app-id-line = 應用程式 ID：{ $id }

# Copied version info line. { $version } is the daemon's version.
settings-m-about-service-line = 背景服務：{ $version }

# Row label in the report's App section.
settings-m-about-row-version = 版本

# Row label in the report's App section.
settings-m-about-row-build = 建置版本

# Row label in the report's App section.
settings-m-about-row-installed = 安裝方式

# Row label in the report's App section.
settings-m-about-row-app-id = 應用程式 ID

# Shortcuts settings, command name: start a new chat.
settings-m-shortcuts-label-new-chat = 新增聊天

# Shortcuts settings, command name: open Settings.
settings-m-shortcuts-label-open-settings = 開啟設定

# Shortcuts settings, command name: search across all Tasks.
settings-m-shortcuts-label-search-tasks = 搜尋所有任務

# Shortcuts settings, command name: go to the previous Task in the sidebar.
settings-m-shortcuts-label-previous-task = 上一個任務

# Shortcuts settings, command name: go to the next Task in the sidebar.
settings-m-shortcuts-label-next-task = 下一個任務

# Shortcuts settings, command name: scroll to the message the user wrote before.
settings-m-shortcuts-label-previous-prompt = 上一則提示詞

# Shortcuts settings, command name: scroll to the message the user wrote after.
settings-m-shortcuts-label-next-prompt = 下一則提示詞

# Shortcuts settings, command name: toggle the sidebar.
settings-m-shortcuts-label-toggle-sidebar = 顯示或隱藏側邊欄

# Shortcuts settings, command name: toggle the Outputs panel.
settings-m-shortcuts-label-toggle-outputs = 顯示或隱藏輸出

# Shortcuts settings, command name on macOS: the app stays in the menu bar, so this closes windows only.
settings-m-shortcuts-label-close-all-windows = 關閉所有視窗

# Shortcuts settings, command name on Linux: quit the app.
settings-m-shortcuts-label-quit = 結束

# Shortcuts settings, line under the search command.
settings-m-shortcuts-description-search-tasks = 將游標移到側邊欄的搜尋欄。

# Shortcuts settings, line under the previous and next prompt commands.
settings-m-shortcuts-description-prompt-jump = 在目前的任務中捲動到你寫的上一則或下一則訊息。

# Shortcuts settings, line under the close-all-windows command on macOS.
settings-m-shortcuts-description-quit-mac = Concierge 會繼續在選單列執行。可從選單列圖示結束應用程式。

# Shortcuts settings, line under the quit command on Linux.
settings-m-shortcuts-description-quit = 可在任何 Concierge 視窗使用。

# Shortcuts settings, warning under a command whose keystroke another command has. { $command } is that command's name.
settings-m-shortcuts-clash-command = 也是 { $command } 的快速鍵

# Shortcuts settings, warning under a command whose keystroke text fields act on.
settings-m-shortcuts-clash-text-fields = 文字欄位會使用這個按鍵

# Send key setting, detail under the Enter option on Linux.
settings-m-shortcuts-detail-enter-linux = 按 Shift+Enter 可換行。

# Send key setting, detail under the Enter option on macOS. ⇧ is the Shift key glyph.
settings-m-shortcuts-detail-enter-mac = 按 ⇧Enter 可換行。

# Send key setting, detail under the Ctrl+Enter (⌘Enter on macOS) option.
settings-m-shortcuts-detail-ctrl-enter = 按 Enter 可換行。

# Composer hint. { $keys } is the key that sends, such as Enter or Ctrl+Enter.
settings-m-shortcuts-hint-send = 按 { $keys } 傳送

# Quick panel hint under an answer. { $keys } is the key that sends.
settings-m-shortcuts-hint-quick-panel = { $keys } 提問 · Esc 關閉

# Skills section, text under the section title. Scratch is a Task's own folder.
settings-m-skills-intro = 技能是在工作適用時由所有代理程式載入的指示，會同步到你的其他裝置。低於「完整存取」的任務會將新的技能放在暫存區，供你手動加入。

# Skills section, line under the Concierge Skills title.
settings-m-skills-concierge-line = 新任務可使用已開啟的技能，以及各代理程式本身的技能。

# Skills section, shown when the list of Concierge Skills is empty.
settings-m-skills-none-yet = 尚無 Concierge 技能。新增後，所有代理程式都能使用。

# Skills section, line under the agents' own skills title.
settings-m-skills-harnesses-line = 這些技能由各代理程式管理。Concierge 只會顯示清單，請在各代理程式中新增或移除。

# Skills section, shown when an agent's list holds none.
settings-m-skills-no-own = 尚無自己的技能。

# Delete dialog title. { $name } is the Skill's name.
settings-m-skills-delete-title = 要刪除「{ $name }」嗎？

# Delete dialog text under the title.
settings-m-skills-delete-note = 此帳號所有裝置上的新任務都將無法使用此技能。這項操作無法復原。

# Count of an agent's own skills, next to its name.
settings-m-skills-counted = { $count ->
    [0] 沒有技能
   *[other] { $count } 項技能
    }

# Where an agent keeps its skills, one folder. { $directory } is a path in backticks, drawn as code.
settings-m-skills-looks-in-one = 在 { $directory } 中搜尋。

# Where an agent keeps its skills, several folders. { $first } is a comma-separated list of paths in backticks, { $last } the final one.
settings-m-skills-looks-in-many = 在 { $first } 和 { $last } 中搜尋。

# Skill editor title for a new Skill.
settings-m-skills-new-title = 新增技能

# Skill editor title for an existing Skill. { $name } is the Skill's name.
settings-m-skills-edit-title = 編輯 { $name }

# Where on macOS the user turns Concierge back on after turning it off. Match the wording of the system's own Settings app.
settings-m-open-at-login-login-items = 系統設定 › 一般 › 登入項目與延伸功能

# Open at login row where a Nix configuration decides.
settings-m-open-at-login-managed-by-nix = 由你的 Nix 設定管理。

# Open at login row when the user turned the Mac app off in System Settings. { $where } is the System Settings path.
settings-m-open-at-login-system-settings = Concierge 已在 { $where } 關閉。請到該處重新開啟。

# Open at login row on Linux where home-manager decides. { $option } is a home-manager option name.
settings-m-open-at-login-nix-linux = 使用 `{ $option }` 變更。

# Open at login row on macOS where a Nix configuration decides.
settings-m-open-at-login-nix-mac = 請在 Nix 設定中啟動 Concierge 的地方變更。

# Open at login row when the AppImage leaves the autostart entry to another installation.
settings-m-open-at-login-other-installation = 此電腦還透過其他方式安裝了 Concierge，例如 home-manager。AppImage 不會變更該安裝，請透過原本的安裝方式調整設定。

# Open at login row on Linux for a build that is neither the AppImage nor started by Nix.
settings-m-open-at-login-nothing-linux = 只有透過 AppImage 或 Nix 安裝的 Concierge 可在登入時開啟。目前的版本不適用。

# Open at login row on macOS for a binary run outside its app bundle.
settings-m-open-at-login-nothing-mac = 只有「應用程式」中的 Concierge.app 可在登入時開啟。目前執行的版本位於應用程式套件之外。

# Recovery key field, while it is empty. Shows the shape of the key; keep the groups of four.
# Same as English.
settings-m-keys-placeholder = XXXX-XXXX-XXXX-…

# Recovery key row while signing in to an Account that exists already.
settings-m-keys-sign-in-key-line = 帳號中的所有資料都用它加密。沒有這把金鑰，此裝置仍可登入，但無法同步資料。

# Row that unlocks an Account. The key is 32 letters and digits.
settings-m-keys-unlock-line = 輸入你先前記下的 32 個英文字母與數字。

# Fingerprint row in Settings. Collaborators are the people a Task is shared with.
settings-m-keys-fingerprint-line = 這是協作者看到的你的指紋。如果與對方看到的不同，請等到確認相符再分享。

# Recovery key row of an Account that can make a new key.
settings-m-keys-recovery-row-line = 在新裝置上開啟此帳號。

# Dialog title before a new Recovery key replaces the old one.
settings-m-keys-new-key-title = 要建立新的復原金鑰嗎？

# Dialog note under the new-key question.
settings-m-keys-new-key-note = 目前的復原金鑰會失效。新裝置必須使用新金鑰才能讀取帳號資料。已登入的裝置會繼續同步。

# Title of the screen that shows a Recovery key made with the Account.
settings-m-keys-save-title = 儲存你的復原金鑰

# Title of the screen that shows a Recovery key that replaced another.
settings-m-keys-save-new-title = 儲存你的新復原金鑰

# Line on the Recovery key screen saying what the key is for.
settings-m-keys-save-line = 新裝置需要這把金鑰才能讀取帳號資料。請存入密碼管理工具或抄寫下來。金鑰只會顯示這一次。

# Line on the Recovery key screen saying the old key no longer works.
settings-m-keys-old-key-gone = 舊的復原金鑰已失效。

# Warning on the Recovery key screen about losing the key.
settings-m-keys-loss-warning = 如果遺失這把金鑰以及所有已登入此帳號的裝置，資料將永久遺失。連伺服器管理員也無法復原。

# Checkbox label that has to be ticked before the Recovery key screen closes.
settings-m-keys-kept-label = 我已將金鑰妥善保管

# Line above the fingerprints in a shared Task's Collaborator list.
settings-m-keys-compare-line = 請在 Concierge 以外的管道與對方核對各個指紋。若不相符，金鑰可能已被替換，請先停止分享，直到確認相符。

# Warning under a Collaborator whose key changed after they were invited.
settings-m-keys-changed-since-invited = 對方的金鑰在受邀後已變更。請先與對方核對指紋，再繼續分享。

# Warning under the Task's starter whose key changed after the Collaborator joined.
settings-m-keys-changed-since-joined = 對方的金鑰在你加入後已變更。請先與對方核對指紋，再繼續分享。

# Line under the Recovery key screen's title. { $email } is the Account's email, { $host } the server.
settings-m-keys-for-line = 適用於 `{ $host }` 上的 `{ $email }`。

# Defaults for new Tasks, error line when a change failed. { $error } is the daemon's reason.
settings-m-defaults-change-failed = 無法變更預設值。請重試。（{ $error }）

# Network settings, error line when a change to the hosts failed. { $error } is the daemon's reason.
settings-m-network-change-failed = 無法變更主機清單。請重試。（{ $error }）

# Skills section, error line when turning a Skill on or off failed. { $error } is the daemon's reason.
settings-m-skills-toggle-failed = 無法切換技能開關。請重試。（{ $error }）

# Skills section, error line when deleting a Skill failed. { $error } is the daemon's reason.
settings-m-skills-delete-failed = 無法刪除技能。請重試。（{ $error }）

# Skills section, error line when reading a Skill failed. { $error } is the daemon's reason.
settings-m-skills-read-failed = 無法讀取技能。（{ $error }）

# Storage settings, error line when removing a Task from the Sync server failed. { $error } is the reason.
settings-m-storage-remove-failed = 無法從伺服器移除。請重試。（{ $error }）

# Storage settings, error line when moving files to the trash failed. { $error } is the reason.
settings-m-storage-trash-failed = 無法移到垃圾桶。請重試。（{ $error }）

# Storage settings, error line when moving deleted Tasks' files to the trash failed. { $error } is the reason.
settings-m-storage-bulk-trash-failed = 無法將檔案移到垃圾桶。（{ $error }）

# Open at login row, error line when changing the setting failed. { $error } is the reason.
settings-m-open-at-login-change-failed = 無法變更 Concierge 是否在登入時開啟。請重試。（{ $error }）

# Open at login row, error line when reading what starts at login failed. { $error } is the reason.
settings-m-open-at-login-read-failed = 無法讀取登入項目。（{ $error }）

## Settings panes: General, Hotkeys, Network, Storage, Skills, About, Defaults, Ensemblr Bridge, Connectors, and the parts they share.

# General pane, the Open at login row's description.
settings-general-open-at-login-description = 登入時啟動 Concierge。

# General pane, under the Startup heading (macOS).
settings-general-startup-line-macos = 登入時，Concierge 會在選單列啟動，且不開啟視窗。自動化仍會在登入時執行，不受此設定影響。

# General pane, under the Startup heading (Linux).
settings-general-startup-line-other = 登入時，Concierge 會在系統匣啟動，且不開啟視窗。自動化仍會在登入時執行，不受此設定影響。

# General pane, shown while the system hasn't answered yet.
settings-general-checking = 正在檢查登入項目…

# General pane, the locked value when a Nix configuration turns Open at login on; keep it short.
settings-general-on = 開啟

# General pane, the locked value when a Nix configuration turns Open at login off; keep it short.
settings-general-off = 關閉

# General pane, the label of the Open at login row.
settings-general-open-at-login = 登入時開啟

# General pane, button that reads the login list again after a failure.
settings-general-try-again = 重試

# General pane, the section heading.
settings-general-startup = 啟動

# Settings panes, button that loads a pane again after a failure.
settings-parts-try-again = 重試

# Settings panes, the failure line: what failed, then why. $what is the pane's own sentence, $reason the daemon's words.
settings-parts-failed-with-reason = { $what }：{ $reason }

# About pane, under the name. { $version } is the version number.
settings-about-version = 版本 { $version }

# About pane, row label for the build.
settings-about-build = 建置版本

# About pane, row label for how Concierge was installed.
settings-about-installed = 安裝方式

# About pane, row label for who made Concierge.
settings-about-creator = 作者

# About pane, row label for the application id.
settings-about-app-id = 應用程式 ID

# About pane, row label for the background service.
settings-about-background-service = 背景服務

# About pane, row label for the license.
settings-about-license = 授權條款

# About pane, row label for the Rust crates' licenses.
settings-about-rust-crates = Rust 套件

# About pane, heading of the open source software section.
settings-about-open-source = 開放原始碼軟體

# About pane, button that copies the version info; keep it short.
settings-about-copy-version = 複製版本資訊

# About pane, shown beside the Copy button for a moment after copying.
settings-about-copied = 已複製

# About pane, tooltip of the Quit button. { $keys } is the shortcut.
settings-about-quit-tooltip = 結束 Concierge（{ $keys }）

# About pane, button that quits the app; keep it short.
settings-about-quit = 結束 Concierge

# Connectors pane, heading of the section with the default for every Task.
settings-connectors-default-title = 所有任務的預設值

# Connectors pane, shown when reading the Connectors failed, before the reason.
settings-connectors-waiting-failed = 無法讀取連接器

# Connectors pane, shown while the Connectors load.
settings-connectors-waiting-loading = 正在讀取連接器…

# Connectors pane, button that shows or hides how a Connector starts and its tools' own names.
settings-connectors-technical = 技術細節

# Connectors pane, shown under an open Connector that listed no tools.
settings-connectors-no-tools = 上次連線時未提供工具。

# Connectors pane, in an opened Connector that isn't connected and has no known tools.
settings-connectors-tools-once-connected = 連線後會顯示它的工具。

# Connectors pane, button that shows or hides a Connector's tools. { $count } is how many.
settings-connectors-tools-count = 工具 · { $count }

# Ensemblr Bridge pane, the line under the default section's heading.
settings-ensemblr-default-line = 這些是每個任務的預設值，專案或任務可另行設定。任務也需要已連結的 Ensemblr 專案。可在專案的「Ensemblr」分頁連結，或使用訊息輸入區的橋接按鈕。

# Ensemblr Bridge pane, the line under the Messages heading.
settings-ensemblr-messages-line = Ensemblr 的代理程式可以向此處的任務傳送訊息。

# Ensemblr Bridge pane, heading of the section that says how Ensemblr is.
settings-ensemblr-status = 狀態

# Ensemblr Bridge pane, heading of the section with the default for every Task.
settings-ensemblr-default-title = 所有任務的預設值

# Ensemblr Bridge pane, heading of the section that picks the Task that takes Ensemblr's agents' messages.
settings-ensemblr-messages = 訊息

# Defaults pane, shown when reading the defaults failed, before the reason.
settings-defaults-waiting-failed = 無法讀取預設值

# Defaults pane, shown while the defaults load.
settings-defaults-waiting-loading = 正在讀取預設值…

# Defaults pane, the Harness row's description.
settings-defaults-harness-line = 新任務預設使用的代理程式。傳送第一則訊息前可以切換。

# Defaults pane, under the model section's heading.
settings-defaults-model-line = 設定新 Claude Code 任務使用的模型，以及回答前的思考程度。其他代理程式的任務使用各自的預設值。如果模型未提供所選的思考程度，就會使用最接近的選項。

# Defaults pane, heading of the Access level section.
settings-defaults-access-title = 存取層級

# Defaults pane, under the Access level heading.
settings-defaults-access-line = 設定新任務的存取範圍。

# Defaults pane, heading of the Approval mode section.
settings-defaults-approval-title = 核准模式

# Defaults pane, under the Approval mode heading. Ask, Auto and Never ask are the mode names.
settings-defaults-approval-line = 設定新任務操作前是否詢問。「詢問」和「自動」會對超出存取層級的操作先詢問，「一律不詢問」會直接拒絕這類操作。

# Defaults pane, heading of the Grants section.
settings-defaults-grants-title = 授權

# Defaults pane, under the Grants heading.
settings-defaults-grants-line = 設定新任務可超出存取層級使用的資源。

# Defaults pane, the Model row's description when the chosen model has none.
settings-defaults-model-fallback = 新任務預設使用的模型。

# Defaults pane, label of the Model row.
settings-defaults-model = 模型

# Defaults pane, title of the section on the Subagents a Task's agent starts.
settings-defaults-agents-title = 子代理程式

# Defaults pane, under that title.
settings-defaults-agents-line = 任務的代理程式為分擔工作而啟動的代理程式。變更會從下一輪起套用到這部電腦上的所有任務。

# Defaults pane, label of the switch that lets a Task's agent start Subagents on other agents than its own, such as Codex from Claude Code.
settings-defaults-cross-harness = 跨執行工具協作

# Defaults pane, that switch's description.
settings-defaults-cross-harness-line = 任務的代理程式可以用這裡安裝的任何代理程式啟動子代理程式。關閉後，只能用自己的代理程式啟動。

# Defaults pane, label of the switch for the Subagents an agent has itself. `{ $harness }` is its name, such as Codex.
settings-defaults-native-subagents = { $harness } 內建的子代理程式

# Defaults pane, that switch's description.
settings-defaults-native-subagents-line = { $harness } 也可以用自己的工具啟動子代理程式。關閉後，只能透過 Concierge 啟動。

# Defaults pane, label of the row for Muse Code's Contributor mode, a setting of Muse Code's own.
settings-defaults-contributor = Contributor 模式

# Defaults pane, the Contributor mode row's description.
settings-defaults-contributor-line = 使用 Muse 訂閱時，Meta 可能會用你的提示詞、程式碼和回答訓練其模型。作為回報，你會獲得更多用量。

# Defaults pane, Contributor mode: the choice that follows Muse Code's own setting.
settings-defaults-contributor-as-in-muse = 依 Muse Code 中的設定

# Under that choice in the menu. /settings is a command in Muse Code; keep it.
settings-defaults-contributor-as-in-muse-line = 沿用 Muse 本身 /settings 中的設定。

# Defaults pane, Contributor mode: the choice that turns it off for every Muse Code Task.
settings-defaults-contributor-off = 關閉

# Under that choice in the menu.
settings-defaults-contributor-off-line = Meta 不會用你的任務傳送的內容進行訓練。下次啟動任務時生效。

# Defaults pane, heading of the model and thinking level section.
settings-defaults-model-title = 模型與思考程度

# Defaults pane, label of the Harness row.
settings-defaults-harness = 代理程式執行工具

# Defaults pane, label of the Thinking level row.
settings-defaults-thinking = 思考程度

# Defaults pane, label of the switch that makes a Task's last level or mode the default.
settings-defaults-follow = 沿用上次選擇

# Hotkeys pane, the recorder's button text while it waits for the new keys; keep it short, it sits in a button.
settings-hotkeys-recording = 按下新的快速鍵 · Esc 取消

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Linux keyboards.
settings-hotkeys-needs-modifier-linux = 請搭配 Ctrl、Alt 或 Super，或使用 F 功能鍵。

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Mac keyboards.
settings-hotkeys-needs-modifier-mac = 請搭配 Control、Option 或 Command，或使用 F 功能鍵。

# Hotkeys pane, what an unbound global shortcut shows; keep it short.
settings-hotkeys-not-set = 尚未設定

# Hotkeys pane, under a global shortcut whose keys change only in the desktop's settings.
settings-hotkeys-change-in-desktop = 請在桌面環境的鍵盤設定中變更。

# Hotkeys pane, macOS: under a global shortcut that couldn't be registered.
settings-hotkeys-keys-taken = 其他應用程式已使用這組快速鍵。仍可從選單列圖示開啟快速面板。

# Hotkeys pane, macOS: under a shortcut other than the Quick panel's that couldn't be registered.
settings-hotkeys-keys-taken-other = 其他應用程式已使用這組快速鍵。

# Hotkeys pane, heading of the global shortcuts section.
settings-hotkeys-global-title = 全域快速鍵

# Hotkeys pane, under the global shortcuts heading.
settings-hotkeys-global-line = 這些快速鍵由桌面環境管理。Concierge 執行時，可在任何應用程式中使用。

# Hotkeys pane, macOS: under the global shortcuts heading.
settings-hotkeys-global-line-mac = 這些快速鍵由 Concierge 設定。Concierge 執行時，可在任何應用程式中使用。

# Hotkeys pane, heading of the section that picks the key that sends a message.
settings-hotkeys-send-title = 傳送訊息的按鍵

# Hotkeys pane, under the Send messages with heading.
settings-hotkeys-send-line = 適用於主視窗及快速面板。

# Hotkeys pane, button that resets every in-app shortcut.
settings-hotkeys-reset-all = 全部還原為預設值

# Hotkeys pane, heading of the in-app shortcuts section.
settings-hotkeys-in-app-title = 應用程式內快速鍵

# Hotkeys pane, under the in-app shortcuts heading.
settings-hotkeys-in-app-line = 按一下快速鍵或選取後按 Enter，再按下新的按鍵組合。

# Hotkeys pane, tooltip of a shortcut's keys button. { $command } is the command's name.
settings-hotkeys-change-for = 變更 { $command } 的快速鍵

# Hotkeys pane, tooltip of the button that resets one shortcut. { $keys } are its default keys.
settings-hotkeys-back-to = 還原為 { $keys }

# Hotkeys pane, shown while the global shortcuts are being set up.
settings-hotkeys-setting-up = 正在設定…

# Hotkeys pane, button that opens the desktop's shortcut settings; keep it short.
settings-hotkeys-change = 變更…

# Hotkeys pane, warning when the desktop's shortcut settings couldn't be opened. { $failure } is the reason.
settings-hotkeys-settings-failed = 無法開啟桌面環境的快速鍵設定。（{ $failure }）

# Hotkeys pane, the value of a global shortcut that is turned off; keep it short.
settings-hotkeys-off = 關閉

# Hotkeys pane, under a turned-off global shortcut. { $switch } is an environment variable name.
settings-hotkeys-turned-off = 已由 { $switch } 關閉。

# Hotkeys pane, above the command to bind by hand.
settings-hotkeys-bind-by-hand = 請在桌面環境的設定中，為下列指令設定快速鍵：

# Network pane, button that adds a refused host to the allowed hosts; keep it short.
settings-network-add = 新增

# Network pane, button that hides the refused hosts; keep it short.
settings-network-dismiss = 關閉

# Network pane, heading of the section that lists hosts a Task's proxy refused.
settings-network-refused-title = 任務連線遭拒的主機

# Network pane, shown in an empty host list the user can add to.
settings-network-none-yet = 目前沒有。

# Network pane, shown in an empty host list the user can't change.
settings-network-none = 無。

# Network pane, heading of the section with the hosts the user allows.
settings-network-your-hosts-title = 你的主機

# Network pane, heading of the section with the hosts each Connector may reach.
settings-network-connectors-title = 連接器

# Network pane, row label for the hosts every level may reach.
settings-network-every-level = 所有層級

# Network pane, row label for the hosts Folder access adds.
settings-network-folder-access-adds = 「資料夾存取」新增的主機

# Network pane, heading of the section with the hosts that are always allowed.
settings-network-built-in-title = 內建

# Network pane, row label for the path of the settings file.
settings-network-file = 檔案

# Network pane, row label for the path a settings file link points to.
settings-network-links-to = 指向

# Network pane, button that opens the settings file; keep it short.
settings-network-open-settings-file = 開啟設定檔

# Network pane, note under the lists. { $path } is where the list is kept; the backticks show it in the code font.
settings-network-kept-in = Concierge 將此清單儲存在 `{ $path }`。

# Network pane, button that reads the network settings again; keep it short.
settings-network-try-again = 重試

# Network pane, shown when the settings couldn't be read. { $failure } is the reason.
settings-network-load-failed = 無法讀取網路設定。請重試。（{ $failure }）

# Network pane, shown while the network settings load.
settings-network-loading = 正在讀取網路設定…

# Network pane, tooltip of the button that takes a host out of a list.
settings-network-remove = 移除

# Network pane, label before the paths a Connector may read; keep it short, it has a fixed width.
settings-network-reads = 讀取

# Network pane, label before the paths a Connector may write; keep it short, it has a fixed width.
settings-network-writes = 寫入

# Network pane, Pictures section, the switch row's description.
settings-network-pictures-load-line = 顯示回覆中連結的圖片。Concierge 會透過安全連線下載每張圖片一次，不傳送 Cookie，並將圖片與任務一起保留。關閉時，你可以逐張選擇「載入圖片」。

# Network pane, Pictures section, under its heading.
settings-network-pictures-line = 回覆中的圖片可來自你的資料夾、任務檔案或網路。

# Network pane, Pictures section, label of the switch row.
settings-network-pictures-load = 載入網路圖片

# Network pane, heading of the Pictures section.
settings-network-pictures-title = 圖片

# Skills pane, shown when listing the Skills failed, before the reason.
settings-skills-waiting-failed = 無法列出技能

# Skills pane, shown while the Skills load.
settings-skills-waiting-loading = 正在讀取技能…

# Skills pane, button that starts a new Skill; keep it short.
settings-skills-new = 新增技能

# Skills pane, heading of the section with the Skills every agent gets.
settings-skills-concierge-title = Concierge 技能

# Skills pane, heading of the section with the skills each installed agent keeps itself.
settings-skills-harnesses-title = 各代理程式的技能

# Skills pane, button that hides a refusal message; keep it short.
settings-skills-dismiss = 關閉

# Skills pane, under a Skill's description when the Machine has several Accounts. { $account } is the Account's name.
settings-skills-in-account = 位於 { $account }

# Skills pane, tooltip of the button that moves a Skill to another Account.
settings-skills-move = 移至帳號…

# Skills pane, tooltip of the button that edits a Skill.
settings-skills-edit = 編輯

# Skills pane, tooltip of the button that deletes a Skill. The dots mean a question follows.
settings-skills-delete = 刪除…

# Skills pane, the editor's line under its title. name: and description: are the SKILL.md front matter keys, which stay as they are.
settings-skills-editor-line = 請輸入完整的 SKILL.md。檔案開頭的 name: 是技能名稱，description: 說明代理程式何時應使用此技能。

# Skills pane, the editor's label before the Account picker.
settings-skills-account = 帳號

# Skills pane, editor button that saves the Skill; keep it short.
settings-skills-save = 儲存

# Skills pane, editor button that closes the editor without saving; keep it short.
settings-skills-cancel = 取消

# Skills pane, the confirm button of the dialog that deletes a Skill; keep it short.
settings-skills-delete-confirm = 刪除

# Storage pane, shown when measuring failed, before the reason.
settings-storage-waiting-failed = 無法計算 Concierge 在磁碟上使用的空間

# Storage pane, shown while the daemon measures.
settings-storage-waiting-loading = 正在計算 Concierge 在磁碟上使用的空間…

# Storage pane, label of the measure-again button while it measures; keep it short.
settings-storage-measuring = 計算中…

# Storage pane, label of the button that measures again; keep it short.
settings-storage-refresh = 重新整理

# Storage pane, button that hides the notices after a move to the trash; keep it short.
settings-storage-dismiss = 關閉

# Storage pane, warning heading over the files the daemon kept. { $what } is a count with its noun, such as "2 files".
settings-storage-stayed = { $what } 仍保留在原處：

# Storage pane, the cleanup row's description when no deleted Task has files left.
settings-storage-nothing-to-clean = 沒有可清理的項目。

# Storage pane, button that opens the question about cleaning up deleted Tasks; keep it short.
settings-storage-clean-up = 清理…

# Storage pane, label of the cleanup row.
settings-storage-deleted-files = 已刪除任務的檔案

# Storage pane, heading of the cleanup section.
settings-storage-cleanup-title = 清理已刪除的任務

# Storage pane, button that opens the question about removing every orphan; keep it short.
settings-storage-remove-all = 全部移除…

# Storage pane, title of the question about removing every orphan.
settings-storage-remove-orphans-title = 要移除所有無對應任務的檔案嗎？

# Storage pane, heading of the orphans section.
settings-storage-orphans-title = 無對應任務的檔案

# Storage pane, heading of the speech model section.
settings-storage-speech-title = 語音模型

# Storage pane, title of the question about cleaning up deleted Tasks.
settings-storage-cleanup-question = 要清理已刪除的任務嗎？

# Storage pane, tooltip of the button that opens a file or folder.
settings-storage-open = 開啟

# Storage pane, tooltip of the button that shows a file or folder in the file manager.
settings-storage-show = 在檔案管理員中顯示

# Storage pane, tooltip of the button that moves a file or folder to the trash.
settings-storage-move-to-trash = 移到垃圾桶

# Storage pane, title of the question before moving one file or folder to the trash. { $name } is its name.
settings-storage-move-question = 要將「{ $name }」移到垃圾桶嗎？

# Storage pane, button that opens the question about deleting the picked Tasks; keep it short.
settings-storage-delete = 刪除…

# Storage pane, heading of the totals section.
settings-storage-on-disk = 磁碟用量

# Storage pane, small text after the total size, as in "1.2 GB in total".
settings-storage-in-total = 合計

# Storage pane, the confirm button of the question about moving files to the trash; keep it short.
settings-storage-confirm-trash = 移到垃圾桶

# Storage pane, the confirm button of the question about deleting the picked Tasks; keep it short.
settings-storage-confirm-delete = 刪除

# Storage pane, beside a Task in the delete question when the Task is already deleted.
settings-storage-deleted-already = 已刪除

# Storage pane, under the list in the trash questions. { $summary } is a count and a size, such as "3 items, 2.1 MB".
settings-storage-total = 合計：{ $summary }

# Storage pane, shown in the Tasks list when the filters match no Task.
settings-storage-no-match = 沒有符合的任務。

# Storage pane, shown in the Tasks list when the Tasks that remain keep no files.
settings-storage-no-files = 沒有任務在磁碟上儲存資料。

# Storage pane, shown in the Tasks list when there are no Tasks.
settings-storage-no-tasks = 尚無任務。

# Storage pane, heading of the Tasks section.
settings-storage-tasks-title = 任務

# Storage pane, label before the sort buttons.
settings-storage-sort-by = 排序依據

# Storage pane, button on a deleted Task that removes it from the Sync server.
settings-storage-remove-from-server = 從伺服器移除

# Storage pane, the confirm button of the question about removing a Task from the Sync server; keep it short.
settings-storage-remove = 移除

# Storage pane, small mark beside a deleted Task's title; keep it short.
settings-storage-deleted = 已刪除

# Storage pane, shown under an open Task that keeps no files.
settings-storage-nothing-on-disk = 磁碟上沒有資料。

# Settings, the line under the Ensemblr Bridge page's title.
settings-view-ensemblr-intro = 允許這裡的任務啟動及操控 Ensemblr 中的代理程式，也允許這些代理程式回傳訊息。

# Settings, tooltip of the Back button in the narrow header. (Esc) is the key that does the same.
settings-view-back-tip = 返回（Esc）

# Settings, the word before the section's name in the narrow header; keep it short.
settings-view-title = 設定

# Settings, the Back button at the top of the section list; keep it short.
settings-view-back = 返回

## Settings, General pane: the Language section (ADR 0212).

# General pane, heading of the Language section.
settings-language-title = 語言

# General pane, the label of the row that picks the language.
settings-language-row = 語言

# General pane, the line under the Language row's label.
settings-language-description = Concierge 介面使用的語言。

# General pane, first choice of the language picker: follow the computer's language. Other choices are language names in their own language and are not translated.
settings-language-system = 跟隨系統

# General pane, heading of the dictation section.
settings-dictation-title = 聽寫

# General pane, label of the row that picks the speech model dictation uses.
settings-dictation-model = 語音模型
