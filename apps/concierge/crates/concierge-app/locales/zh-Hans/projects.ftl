## Projects and Folders: the Project view, Folder rows and menus, Folder modes and where a Folder is on this Machine.

# The Folder menu's Read and write choice, under its name.
projects-mode-read-write-detail = 智能体可以读取和更改其中的文件。
# The Folder menu's Read only choice, under its name.
projects-mode-read-only-detail = 智能体只能读取其中的文件。
# Why a Task can't make one of its Project's Folders read and write.
projects-mode-project-keeps-read-only = 项目将此文件夹设为只读。
# The error shown when the daemon refused to make a Folder read and write.
projects-mode-switch-failed-read-write = 无法将文件夹设为读写
# The error shown when the daemon refused to make a Folder read only.
projects-mode-switch-failed-read-only = 无法将文件夹设为只读

# Under an unmapped Folder's name.
projects-folder-not-here = 不在此计算机上
# Under an unmapped Folder's name when it was attached on another Machine. $machine is that Machine's name.
projects-folder-not-here-attached-on = 不在此计算机上 · 已在 { $machine } 上附加
# The composer's warning about one Folder with no path here. $name is the Folder's name.
projects-folder-warning-one = { $name } 不在此计算机上。
# The composer's warning about several Folders with no path here. $names is a comma-separated list, $last the final name.
projects-folder-warning-many = { $names } 和 { $last } 不在此计算机上。

# The confirmation before deleting a Project says what goes with it.
projects-delete-note = 项目的指令和记忆会删除。任务仍会保留，但不再属于任何项目。
# The confirmation's question before deleting a Project. $name is the Project's name.
projects-delete-question = 要删除项目「{ $name }」吗？

## The Folder chips and buttons in a Task's context line.

# The context line's button that attaches a Folder, shown with its label when the line has no Folder to read beside it.
projects-folder-add = 添加文件夹
# The tooltip of the button that attaches a Folder.
projects-folder-attach = 附加文件夹
# The tooltip and label of the button that opens the Task's Scratch. The Scratch isn't a Folder, so the words don't call it one.
projects-open-scratch = 打开暂存区
# The tooltip of the arrow beside it, which opens the Task's other places.
projects-open-place = 打开此任务的文件夹
# A Folder chip's note when the Folder comes from the Task's Project. $project is the Project's name.
projects-folder-from-project = 来自项目 { $project }
# A line of a Folder chip's tooltip. $path is where the Folder was attached.
projects-folder-attached-as = 附加为 { $path }
# A line of a Folder chip's tooltip. $machine is the Machine it was attached on.
projects-folder-attached-on = 在 { $machine } 上附加
# The button on a Folder chip that forgets where the Folder is on this Machine; keep it short.
projects-folder-forget = 清除映射
# The tooltip of that button.
projects-folder-forget-tip = 清除此计算机上的路径映射
# The tooltip of the button that detaches a Folder from a Task.
projects-folder-detach-tip = 分离此文件夹

# The tooltip of the button that opens an attached Folder's menu.
projects-mode-tooltip = 读写或只读

## The Project view: its tabs' sections.

# The placeholder of the box a Project is renamed in.
projects-name-placeholder = 为此项目命名
# The button beside a list that couldn't be read; keep it short.
projects-try-again = 重试
# What the Instructions section says when it couldn't be read.
projects-read-failed-instructions = 无法读取指令。
# What the Memory section says when it couldn't be read.
projects-read-failed-memory = 无法读取记忆。
# What the Outputs section says when it couldn't be read.
projects-read-failed-outputs = 无法读取产出文件。
# The Project header's button that starts a Task; keep it short.
projects-new-task = 新建任务
# The tooltip of that button.
projects-new-task-tip = 在此项目中新建任务，并使用项目的文件夹和指令
# The tooltip of the Project header's menu button.
projects-actions = 项目操作

## The Instructions and Memory sections.

# What the Instructions section says while they are empty.
projects-instructions-empty = 暂无指令。写下智能体在此项目中的工作要求，例如服务对象、注意事项和应避免的行为。
# The Instructions section's heading.
projects-instructions-heading = 指令
# The line under the Instructions heading. Keep CLAUDE.md as it is.
projects-instructions-line = Claude Code、Codex 和 Pi 都会在此项目的每个任务中遵循这些指令。指令保存在项目的 CLAUDE.md 中。
# The button that opens the Instructions in the user's editor.
projects-edit-in-editor = 在编辑器中编辑
# The Memory section's heading.
projects-memory-heading = 记忆
# The Connectors section's heading.
projects-connectors-heading = 连接器
# The note under a cut Instructions preview.
projects-instructions-truncated = 此处仅显示开头。在编辑器中可查看全文。

## The Outputs section.

# What the Outputs section says while it is empty.
projects-outputs-empty = 暂无产出文件。此项目的任务创建或更改的文件会显示在这里。
# The Outputs section's heading.
projects-outputs-heading = 产出文件
# The line under the Outputs heading.
projects-outputs-line = 此项目的任务创建或更改的文件，按最近更改时间排序。右键点击文件可查看更多操作。

## The Tasks section.

# What the Tasks section says while it is empty.
projects-tasks-empty = 此项目暂无任务。选择「新建任务」即可开始。
# How many Tasks the Project's list shows. $count is the number.
projects-tasks-summary = { $count } 个任务，最近活动的排在前面
# The switch that lists the archived Tasks too. $count is how many are archived.
projects-show-archived = 显示已归档项（{ $count }）
# The tag on an archived Task; keep it short.
projects-archived = 已归档

## The Automations section.

# What the Automations section says while it is empty.
projects-automations-empty = 此项目暂无自动化。
# The Automations section's heading.
projects-automations-heading = 自动化
# The line under the Automations heading.
projects-automations-line = 在此项目中运行的自动化。每次运行都对应项目中的一个任务。
# What an Automation row says when it never ran.
projects-automation-no-runs = 暂无运行记录
# What an Automation row says about its last Run. $when is a relative time such as "2 hours ago".
projects-automation-last-run = 上次运行：{ $when }
# The tooltip of an Automation's switch while it is on.
projects-automation-pause-tip = 暂停触发器，仍可立即运行。
# The tooltip of an Automation's switch while it is off.
projects-automation-resume-tip = 允许触发器再次启动运行
# The tooltip of the button that starts a new Automation in this Project.
projects-new-automation-tip = 创建在此项目中运行的自动化

## The Folders section.

# What the Folders section says while it is empty.
projects-folders-empty = 暂无文件夹。附加文件夹后，此项目中的所有任务都可访问其中的文件。
# The Folders section's heading.
projects-folders-heading = 文件夹
# The line under the Folders heading.
projects-folders-line = 除了任务自己的文件夹，此项目中的所有任务还可访问这些文件夹。
# The button that maps a Folder to a path on this Machine; keep it short.
projects-folder-map = 映射…
# The tooltip of that button.
projects-folder-map-tip = 选择此文件夹在此计算机上的位置
# The button that takes a Folder away from the Project; keep it short.
projects-folder-detach = 分离
# The tooltip of that button.
projects-folder-detach-project-tip = 取消项目任务对此文件夹的访问
# The tooltip of the button that attaches a Folder to every Task in the Project.
projects-folder-attach-project-tip = 让此项目中的所有任务都可访问一个文件夹

## The Ensemblr section.

# The heading over the Ensemblr setting for this Project's Tasks.
projects-ensemblr-heading = 用于此项目的任务

## The Project view's tab bar and summary line.

# A Project tab's name in the bar; keep it short.
projects-tab-tasks = 任务
# A Project tab's name in the bar; keep it short.
projects-tab-outputs = 产出文件
# A Project tab's name in the bar; keep it short.
projects-tab-folders = 文件夹
# A Project tab's name in the bar; keep it short.
projects-tab-automations = 自动化
# A Project tab's name in the bar; keep it short.
projects-tab-instructions = 指令
# A Project tab's name in the bar; keep it short.
projects-tab-memory = 记忆
# A Project tab's name in the bar; keep it short.
projects-tab-connectors = 连接器
# A Project tab's name in the bar; keep it short.
# Same as English.
projects-tab-ensemblr = Ensemblr
# The line under a Project's name. $folders is how many Folders, $tasks how many Tasks (archived ones don't count), $automations how many Automations. A count of none starts with a capital only at the line's start in English.
projects-summary = { $folders ->
        [0] 无文件夹
       *[other] { $folders } 个文件夹
    }，{ $tasks ->
        [0] 无任务
       *[other] { $tasks } 个任务
    }，{ $automations ->
        [0] 无自动化
       *[other] { $automations } 项自动化
    }

## The Memory section.

# What the Memory section says when nothing is remembered yet.
projects-memory-empty = 暂无记忆。此项目中的任务会在这里保存工作中了解到的信息，供所有智能体读取。
# What the Memory section says under its title.
projects-memory-line = 此项目中各任务的记忆，可跨智能体使用。Claude Code、Codex 和 Pi 均可读取和补充。
# The question before deleting a Memory file. $name is the file's name.
projects-memory-delete-question = 要从记忆中删除「{ $name }」吗？
# What deleting a Memory file takes with it.
projects-memory-delete-note = 此项目中的任何智能体都将无法在任务中使用这条记忆，索引中相应条目也会被删除。此操作无法撤销。
# What the Memory section calls the index file.
projects-memory-index = 索引

## The question before detaching a Folder from a Project.

# The question's title. $folder is the Folder's name, $project the Project's.
projects-detach-question = 要从「{ $project }」分离「{ $folder }」吗？
# What detaching does when no Task is in the Project.
projects-detach-losing-none = 此项目中目前没有任务使用该文件夹，新任务将无法访问它。
# What detaching does to the Project's only Task.
projects-detach-losing-one = 此项目中的任务将无法访问它。
# What detaching does when all the Project's Tasks lose the Folder. $count
# is how many Tasks.
projects-detach-losing-many = 此项目中的 { $count } 个任务将无法访问它。
# What detaching does when the Project has Tasks and none of them loses
# the Folder.
projects-detach-losing-nobody = 此项目中没有任务会失去对它的访问权限。
# What detaching does when one of several Tasks loses the Folder.
projects-detach-losing-some-one = 此项目中有一个任务将无法访问它。
# What detaching does when some Tasks lose the Folder. $count is how many.
projects-detach-losing-some-many = 此项目中有 { $count } 个任务将无法访问它。
# What happens to the only Task that loses the Folder when it is working.
projects-detach-busy-only = 该任务正在运行，将立即停止。
# What happens when one of the Tasks that lose the Folder is working.
projects-detach-busy-one = 其中一个任务正在运行，将立即停止。
# What happens when several of those Tasks are working. $busy is how many.
projects-detach-busy-many = 其中 { $busy } 个任务正在运行，将立即停止。
# What happens to the files.
projects-detach-nothing-deleted = 不会删除任何内容：文件夹及其中的文件均保留在原处。

# The line under the Ensemblr setting's heading.
projects-ensemblr-line = 适用于此项目中的每个任务，任务另有设置时除外。任务还需要关联下方的 Ensemblr 项目。
