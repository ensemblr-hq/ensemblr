## Projects and Folders: the Project view, Folder rows and menus, Folder modes and where a Folder is on this Machine.

# The Folder menu's Read and write choice, under its name.
projects-mode-read-write-detail = 代理程式可以讀取和變更其中的檔案。
# The Folder menu's Read only choice, under its name.
projects-mode-read-only-detail = 代理程式只能讀取其中的檔案。
# Why a Task can't make one of its Project's Folders read and write.
projects-mode-project-keeps-read-only = 專案將此資料夾設為唯讀。
# The error shown when the daemon refused to make a Folder read and write.
projects-mode-switch-failed-read-write = 無法將資料夾設為可讀寫
# The error shown when the daemon refused to make a Folder read only.
projects-mode-switch-failed-read-only = 無法將資料夾設為唯讀

# Under an unmapped Folder's name.
projects-folder-not-here = 不在此裝置上
# Under an unmapped Folder's name when it was attached on another Machine. $machine is that Machine's name.
projects-folder-not-here-attached-on = 不在此裝置上 · 已在 { $machine } 上附加
# The composer's warning about one Folder with no path here. $name is the Folder's name.
projects-folder-warning-one = { $name } 不在此裝置上。
# The composer's warning about several Folders with no path here. $names is a comma-separated list, $last the final name.
projects-folder-warning-many = { $names } 和 { $last } 不在此裝置上。

# The confirmation before deleting a Project says what goes with it.
projects-delete-note = 專案的指示和記憶將被刪除。任務會保留並移出專案。
# The confirmation's question before deleting a Project. $name is the Project's name.
projects-delete-question = 要刪除專案「{ $name }」嗎？

## The Folder chips and buttons in a Task's context line.

# The context line's button that attaches a Folder, shown with its label when the line has no Folder to read beside it.
projects-folder-add = 新增資料夾
# The tooltip of the button that attaches a Folder.
projects-folder-attach = 附加資料夾
# The tooltip and label of the button that opens the Task's Scratch. The Scratch isn't a Folder, so the words don't call it one.
projects-open-scratch = 開啟暫存區
# The tooltip of the arrow beside it, which opens the Task's other places.
projects-open-place = 開啟此任務的資料夾
# A Folder chip's note when the Folder comes from the Task's Project. $project is the Project's name.
projects-folder-from-project = 來自專案 { $project }
# A line of a Folder chip's tooltip. $path is where the Folder was attached.
projects-folder-attached-as = 已附加為 { $path }
# A line of a Folder chip's tooltip. $machine is the Machine it was attached on.
projects-folder-attached-on = 已在 { $machine } 上附加
# The button on a Folder chip that forgets where the Folder is on this Machine; keep it short.
projects-folder-forget = 清除對應
# The tooltip of that button.
projects-folder-forget-tip = 清除此裝置上的路徑
# The tooltip of the button that detaches a Folder from a Task.
projects-folder-detach-tip = 卸下此資料夾

# The tooltip of the button that opens an attached Folder's menu.
projects-mode-tooltip = 可讀寫或唯讀

## The Project view: its tabs' sections.

# The placeholder of the box a Project is renamed in.
projects-name-placeholder = 為此專案命名
# The button beside a list that couldn't be read; keep it short.
projects-try-again = 重試
# What the Instructions section says when it couldn't be read.
projects-read-failed-instructions = 無法讀取指示。
# What the Memory section says when it couldn't be read.
projects-read-failed-memory = 無法讀取記憶。
# What the Outputs section says when it couldn't be read.
projects-read-failed-outputs = 無法讀取輸出。
# The Project header's button that starts a Task; keep it short.
projects-new-task = 新增任務
# The tooltip of that button.
projects-new-task-tip = 在此專案開始任務，並套用專案的資料夾與指示
# The tooltip of the Project header's menu button.
projects-actions = 專案操作

## The Instructions and Memory sections.

# What the Instructions section says while they are empty.
projects-instructions-empty = 尚無指示。寫下代理程式在此專案中該如何工作：為誰服務、要注意什麼、應避免什麼。
# The Instructions section's heading.
projects-instructions-heading = 指示
# The line under the Instructions heading. Keep CLAUDE.md as it is.
projects-instructions-line = Claude Code、Codex 和 Pi 都會在此專案的每個任務遵循這些指示。指示存放於專案的 CLAUDE.md。
# The button that opens the Instructions in the user's editor.
projects-edit-in-editor = 在編輯器中編輯
# The Memory section's heading.
projects-memory-heading = 記憶
# The Connectors section's heading.
projects-connectors-heading = 連接器
# The note under a cut Instructions preview.
projects-instructions-truncated = 目前只顯示開頭。在編輯器中開啟可查看全文。

## The Outputs section.

# What the Outputs section says while it is empty.
projects-outputs-empty = 尚無輸出。此專案的任務所建立或變更的檔案會顯示在這裡。
# The Outputs section's heading.
projects-outputs-heading = 輸出
# The line under the Outputs heading.
projects-outputs-line = 此專案的任務所建立或變更的檔案，依最近變更順序排列。按右鍵可查看更多操作。

## The Tasks section.

# What the Tasks section says while it is empty.
projects-tasks-empty = 此專案尚無任務。選擇「新增任務」即可開始。
# How many Tasks the Project's list shows. $count is the number.
projects-tasks-summary = { $count } 個任務，最近有活動的任務優先
# The switch that lists the archived Tasks too. $count is how many are archived.
projects-show-archived = 顯示已封存的任務（{ $count }）
# The tag on an archived Task; keep it short.
projects-archived = 已封存

## The Automations section.

# What the Automations section says while it is empty.
projects-automations-empty = 此專案尚無自動化。
# The Automations section's heading.
projects-automations-heading = 自動化
# The line under the Automations heading.
projects-automations-line = 在此專案執行的自動化。每次執行都會成為此專案的一個任務。
# What an Automation row says when it never ran.
projects-automation-no-runs = 尚無執行記錄
# What an Automation row says about its last Run. $when is a relative time such as "2 hours ago".
projects-automation-last-run = 上次執行：{ $when }
# The tooltip of an Automation's switch while it is on.
projects-automation-pause-tip = 暫停觸發條件。仍可立即執行。
# The tooltip of an Automation's switch while it is off.
projects-automation-resume-tip = 恢復依觸發條件執行
# The tooltip of the button that starts a new Automation in this Project.
projects-new-automation-tip = 新增在此專案執行的自動化

## The Folders section.

# What the Folders section says while it is empty.
projects-folders-empty = 尚無資料夾。附加資料夾後，此專案的每個任務都能存取其中的檔案。
# The Folders section's heading.
projects-folders-heading = 資料夾
# The line under the Folders heading.
projects-folders-line = 此專案的每個任務都能存取這些資料夾，以及各自附加的資料夾。
# The button that maps a Folder to a path on this Machine; keep it short.
projects-folder-map = 對應…
# The tooltip of that button.
projects-folder-map-tip = 選擇此資料夾在此裝置上的位置
# The button that takes a Folder away from the Project; keep it short.
projects-folder-detach = 卸下
# The tooltip of that button.
projects-folder-detach-project-tip = 撤回此專案的任務對該資料夾的存取權
# The tooltip of the button that attaches a Folder to every Task in the Project.
projects-folder-attach-project-tip = 讓此專案的所有任務都能存取一個資料夾

## The Ensemblr section.

# The heading over the Ensemblr setting for this Project's Tasks.
projects-ensemblr-heading = 適用於此專案的任務

## The Project view's tab bar and summary line.

# A Project tab's name in the bar; keep it short.
projects-tab-tasks = 任務
# A Project tab's name in the bar; keep it short.
projects-tab-outputs = 輸出
# A Project tab's name in the bar; keep it short.
projects-tab-folders = 資料夾
# A Project tab's name in the bar; keep it short.
projects-tab-automations = 自動化
# A Project tab's name in the bar; keep it short.
projects-tab-instructions = 指示
# A Project tab's name in the bar; keep it short.
projects-tab-memory = 記憶
# A Project tab's name in the bar; keep it short.
projects-tab-connectors = 連接器
# A Project tab's name in the bar; keep it short.
# Same as English.
projects-tab-ensemblr = Ensemblr
# The line under a Project's name. $folders is how many Folders, $tasks how many Tasks (archived ones don't count), $automations how many Automations. A count of none starts with a capital only at the line's start in English.
projects-summary = { $folders } 個資料夾、{ $tasks } 個任務、{ $automations } 項自動化

## The Memory section.

# What the Memory section says when nothing is remembered yet.
projects-memory-empty = 目前沒有內容。此專案的任務會把工作中學到的內容儲存在這裡，供所有代理程式讀取。
# What the Memory section says under its title.
projects-memory-line = 此專案中的任務共用這些記憶。Claude Code、Codex 和 Pi 都能讀取和新增內容。
# The question before deleting a Memory file. $name is the file's name.
projects-memory-delete-question = 要從記憶中刪除「{ $name }」嗎？
# What deleting a Memory file takes with it.
projects-memory-delete-note = 無論使用哪個代理程式，此專案的任務都將忘記這筆內容，索引中的對應項目也會一併刪除。此操作無法復原。
# What the Memory section calls the index file.
projects-memory-index = 索引

## The question before detaching a Folder from a Project.

# The question's title. $folder is the Folder's name, $project the Project's.
projects-detach-question = 要從「{ $project }」卸下「{ $folder }」嗎？
# What detaching does when no Task is in the Project.
projects-detach-losing-none = 此專案目前沒有任務可存取此資料夾，新任務也無法存取。
# What detaching does to the Project's only Task.
projects-detach-losing-one = 此專案的任務將失去資料夾的存取權。
# What detaching does when all the Project's Tasks lose the Folder. $count
# is how many Tasks.
projects-detach-losing-many = 此專案的 { $count } 個任務將失去資料夾的存取權。
# What detaching does when the Project has Tasks and none of them loses
# the Folder.
projects-detach-losing-nobody = 此專案沒有任務會失去資料夾的存取權。
# What detaching does when one of several Tasks loses the Folder.
projects-detach-losing-some-one = 此專案有一個任務將失去資料夾的存取權。
# What detaching does when some Tasks lose the Folder. $count is how many.
projects-detach-losing-some-many = 此專案有 { $count } 個任務將失去資料夾的存取權。
# What happens to the only Task that loses the Folder when it is working.
projects-detach-busy-only = 任務正在進行，將立即停止。
# What happens when one of the Tasks that lose the Folder is working.
projects-detach-busy-one = 其中一個任務正在進行，將立即停止。
# What happens when several of those Tasks are working. $busy is how many.
projects-detach-busy-many = 其中 { $busy } 個任務正在進行，將立即停止。
# What happens to the files.
projects-detach-nothing-deleted = 資料夾和檔案都會保留在原處。

# The line under the Ensemblr setting's heading.
projects-ensemblr-line = 這些是此專案各任務的預設值，任務可自行變更。任務也需要在下方連結 Ensemblr 專案。
