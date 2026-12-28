## Projects and Folders: the Project view, Folder rows and menus, Folder modes and where a Folder is on this Machine.

# The Folder menu's Read and write choice, under its name.
projects-mode-read-write-detail = エージェントはフォルダ内のファイルを読み取り、変更できます。
# The Folder menu's Read only choice, under its name.
projects-mode-read-only-detail = エージェントはフォルダ内のファイルを読み取れますが、変更はできません。
# Why a Task can't make one of its Project's Folders read and write.
projects-mode-project-keeps-read-only = プロジェクトで、このフォルダは読み取り専用に設定されています。
# The error shown when the daemon refused to make a Folder read and write.
projects-mode-switch-failed-read-write = フォルダを読み書き可能にできませんでした
# The error shown when the daemon refused to make a Folder read only.
projects-mode-switch-failed-read-only = フォルダを読み取り専用にできませんでした

# Under an unmapped Folder's name.
projects-folder-not-here = このマシンにはありません
# Under an unmapped Folder's name when it was attached on another Machine. $machine is that Machine's name.
projects-folder-not-here-attached-on = このマシンにはありません · { $machine } で添付済み
# The composer's warning about one Folder with no path here. $name is the Folder's name.
projects-folder-warning-one = { $name } はこのマシンにありません。
# The composer's warning about several Folders with no path here. $names is a comma-separated list, $last the final name.
projects-folder-warning-many = { $names }、{ $last } はこのマシンにありません。

# The confirmation before deleting a Project says what goes with it.
projects-delete-note = プロジェクトの指示とメモリは削除されます。タスクはプロジェクト外に残ります。
# The confirmation's question before deleting a Project. $name is the Project's name.
projects-delete-question = プロジェクト「{ $name }」を削除しますか？

## The Folder chips and buttons in a Task's context line.

# The context line's button that attaches a Folder, shown with its label when the line has no Folder to read beside it.
projects-folder-add = フォルダを追加
# The tooltip of the button that attaches a Folder.
projects-folder-attach = フォルダを添付
# The tooltip and label of the button that opens the Task's Scratch. The Scratch isn't a Folder, so the words don't call it one.
projects-open-scratch = 作業用領域を開く
# The tooltip of the arrow beside it, which opens the Task's other places.
projects-open-place = このタスクのフォルダを開く
# A Folder chip's note when the Folder comes from the Task's Project. $project is the Project's name.
projects-folder-from-project = プロジェクト { $project } から
# A line of a Folder chip's tooltip. $path is where the Folder was attached.
projects-folder-attached-as = { $path } として添付
# A line of a Folder chip's tooltip. $machine is the Machine it was attached on.
projects-folder-attached-on = { $machine } で添付済み
# The button on a Folder chip that forgets where the Folder is on this Machine; keep it short.
projects-folder-forget = 割り当てを解除
# The tooltip of that button.
projects-folder-forget-tip = このマシンでのパスを解除
# The tooltip of the button that detaches a Folder from a Task.
projects-folder-detach-tip = このフォルダを外す

# The tooltip of the button that opens an attached Folder's menu.
projects-mode-tooltip = 読み書きまたは読み取り専用

## The Project view: its tabs' sections.

# The placeholder of the box a Project is renamed in.
projects-name-placeholder = プロジェクト名を入力
# The button beside a list that couldn't be read; keep it short.
projects-try-again = 再試行
# What the Instructions section says when it couldn't be read.
projects-read-failed-instructions = 指示を読み取れませんでした。
# What the Memory section says when it couldn't be read.
projects-read-failed-memory = メモリを読み取れませんでした。
# What the Outputs section says when it couldn't be read.
projects-read-failed-outputs = 出力を読み取れませんでした。
# The Project header's button that starts a Task; keep it short.
projects-new-task = 新規タスク
# The tooltip of that button.
projects-new-task-tip = このプロジェクトのフォルダと指示を使って、タスクを開始します
# The tooltip of the Project header's menu button.
projects-actions = プロジェクトの操作

## The Instructions and Memory sections.

# What the Instructions section says while they are empty.
projects-instructions-empty = 指示はまだありません。このプロジェクトでエージェントがどう作業するか、誰のためか、何に留意し何を避けるかを書いてください。
# The Instructions section's heading.
projects-instructions-heading = 指示
# The line under the Instructions heading. Keep CLAUDE.md as it is.
projects-instructions-line = このプロジェクトのすべてのタスクで、Claude Code、Codex、Pi のどのエージェントもこれに従います。プロジェクトの CLAUDE.md です。
# The button that opens the Instructions in the user's editor.
projects-edit-in-editor = エディタで編集
# The Memory section's heading.
projects-memory-heading = メモリ
# The Connectors section's heading.
projects-connectors-heading = コネクタ
# The note under a cut Instructions preview.
projects-instructions-truncated = 冒頭のみ表示しています。「エディタで編集」で全体を表示できます。

## The Outputs section.

# What the Outputs section says while it is empty.
projects-outputs-empty = 出力はまだありません。このプロジェクトのタスクが作成または変更したファイルが、ここに表示されます。
# The Outputs section's heading.
projects-outputs-heading = 出力
# The line under the Outputs heading.
projects-outputs-line = このプロジェクトのタスクが作成または変更したファイルです。最近変更した順に表示します。右クリックで操作を選べます。

## The Tasks section.

# What the Tasks section says while it is empty.
projects-tasks-empty = このプロジェクトにタスクはまだありません。「新規タスク」で開始できます。
# How many Tasks the Project's list shows. $count is the number.
projects-tasks-summary = { $count ->
   *[other] タスク{ $count }件（最近アクティブな順）
}

# The switch that lists the archived Tasks too. $count is how many are archived.
projects-show-archived = アーカイブ済みを表示（{ $count }）
# The tag on an archived Task; keep it short.
projects-archived = アーカイブ済み

## The Automations section.

# What the Automations section says while it is empty.
projects-automations-empty = このプロジェクトで実行するオートメーションはまだありません。
# The Automations section's heading.
projects-automations-heading = オートメーション
# The line under the Automations heading.
projects-automations-line = このプロジェクトで実行するオートメーションです。各実行は、このプロジェクト内のタスクになります。
# What an Automation row says when it never ran.
projects-automation-no-runs = まだ実行されていません
# What an Automation row says about its last Run. $when is a relative time such as "2 hours ago".
projects-automation-last-run = 最終実行：{ $when }
# The tooltip of an Automation's switch while it is on.
projects-automation-pause-tip = トリガーを一時停止します。「今すぐ実行」は引き続き使えます。
# The tooltip of an Automation's switch while it is off.
projects-automation-resume-tip = トリガーによる実行を再開します
# The tooltip of the button that starts a new Automation in this Project.
projects-new-automation-tip = このプロジェクトで実行するオートメーションを作成します

## The Folders section.

# What the Folders section says while it is empty.
projects-folders-empty = フォルダはまだありません。添付すると、このプロジェクトのすべてのタスクがその中のファイルを使えます。
# The Folders section's heading.
projects-folders-heading = フォルダ
# The line under the Folders heading.
projects-folders-line = このプロジェクトのすべてのタスクは、タスク自身のフォルダに加えて、これらのフォルダを使えます。
# The button that maps a Folder to a path on this Machine; keep it short.
projects-folder-map = 割り当て…
# The tooltip of that button.
projects-folder-map-tip = このマシンでのフォルダの場所を選択
# The button that takes a Folder away from the Project; keep it short.
projects-folder-detach = 外す
# The tooltip of that button.
projects-folder-detach-project-tip = プロジェクトのタスクからこのフォルダを外します
# The tooltip of the button that attaches a Folder to every Task in the Project.
projects-folder-attach-project-tip = このプロジェクトのすべてのタスクにフォルダを渡します

## The Ensemblr section.

# The heading over the Ensemblr setting for this Project's Tasks.
projects-ensemblr-heading = このプロジェクトのタスク向け

## The Project view's tab bar and summary line.

# A Project tab's name in the bar; keep it short.
projects-tab-tasks = タスク
# A Project tab's name in the bar; keep it short.
projects-tab-outputs = 出力
# A Project tab's name in the bar; keep it short.
projects-tab-folders = フォルダ
# A Project tab's name in the bar; keep it short.
projects-tab-automations = オートメーション
# A Project tab's name in the bar; keep it short.
projects-tab-instructions = 指示
# A Project tab's name in the bar; keep it short.
projects-tab-memory = メモリ
# A Project tab's name in the bar; keep it short.
projects-tab-connectors = コネクタ
# A Project tab's name in the bar; keep it short.
# Same as English.
projects-tab-ensemblr = Ensemblr
# The line under a Project's name. $folders is how many Folders, $tasks how many Tasks (archived ones don't count), $automations how many Automations. A count of none starts with a capital only at the line's start in English.
projects-summary = { $folders ->
        [0] フォルダなし
       *[other] フォルダ{ $folders }件
    }、{ $tasks ->
        [0] タスクなし
       *[other] タスク{ $tasks }件
    }、{ $automations ->
        [0] オートメーションなし
       *[other] オートメーション{ $automations }件
    }

## The Memory section.

# What the Memory section says when nothing is remembered yet.
projects-memory-empty = まだ何もありません。このプロジェクトのタスクは、作業中に学んだことをここに保存し、すべてのエージェントがそれを読みます。
# What the Memory section says under its title.
projects-memory-line = このプロジェクトのタスクが、どのエージェントで実行されても記憶している内容です。Claude Code、Codex、Pi のすべてが読み取り、追記します。
# The question before deleting a Memory file. $name is the file's name.
projects-memory-delete-question = メモリから「{ $name }」を削除しますか？
# What deleting a Memory file takes with it.
projects-memory-delete-note = このプロジェクトのタスクは、どのエージェントで実行されてもこれを記憶しなくなり、索引の該当行も削除されます。この操作は取り消せません。
# What the Memory section calls the index file.
projects-memory-index = 索引

## The question before detaching a Folder from a Project.

# The question's title. $folder is the Folder's name, $project the Project's.
projects-detach-question = 「{ $project }」から「{ $folder }」を外しますか？
# What detaching does when no Task is in the Project.
projects-detach-losing-none = プロジェクト内のタスクにはまだ渡されておらず、新しいタスクにも渡されなくなります。
# What detaching does to the Project's only Task.
projects-detach-losing-one = プロジェクトのタスクは、これにアクセスできなくなります。
# What detaching does when all the Project's Tasks lose the Folder. $count
# is how many Tasks.
projects-detach-losing-many = プロジェクトの{ $count }件のタスクは、これにアクセスできなくなります。
# What detaching does when the Project has Tasks and none of them loses
# the Folder.
projects-detach-losing-nobody = プロジェクトのどのタスクも、アクセスは失われません。
# What detaching does when one of several Tasks loses the Folder.
projects-detach-losing-some-one = プロジェクトのタスクのうち1件は、これにアクセスできなくなります。
# What detaching does when some Tasks lose the Folder. $count is how many.
projects-detach-losing-some-many = プロジェクトのタスクのうち{ $count }件は、これにアクセスできなくなります。
# What happens to the only Task that loses the Folder when it is working.
projects-detach-busy-only = 作業中のため、すぐに停止します。
# What happens when one of the Tasks that lose the Folder is working.
projects-detach-busy-one = 1 件が作業中で、すぐに停止します。
# What happens when several of those Tasks are working. $busy is how many.
projects-detach-busy-many = { $busy }件が作業中で、すぐに停止します。
# What happens to the files.
projects-detach-nothing-deleted = 何も削除されません。フォルダとファイルはそのまま残ります。

# The line under the Ensemblr setting's heading.
projects-ensemblr-line = タスク自身が変更しない限り、このプロジェクトのすべてのタスクに適用されます。タスクには、下でリンクした Ensemblr プロジェクトも必要です。

