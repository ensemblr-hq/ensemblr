## The main window: its sidebar, title bar, welcome screen, confirmations, notices, and the words the composer's meter and Harness-specific lines use.

# The composer's context meter, to a screen reader and in its tooltip. $percent is a whole number.
main-window-context-window-full = 上下文窗口已用 { $percent }%
# The context panel once the window is mostly full. $harness is the Harness's name.
main-window-context-window-compacts = 上下文窗口满时，{ $harness } 会压缩对话。

# Above the composer when this Machine lacks the Task's Harness: the history reads, nothing can be sent. $harness is the Harness's name.
main-window-harness-missing = 此任务使用 { $harness }，但此计算机尚未安装它。请安装 { $harness } 后继续。
# Under a Harness in a picker. $program is the command's name.
main-window-harness-pick-detail = 在此计算机上运行 { $program } 命令。
# How the history names a Harness's own pick of a model or thinking level. $harness is the Harness's name.
main-window-harness-default = { $harness } 的默认设置
# The composer's placeholder. $agent is the agent's name.
main-window-harness-ask-anything = 向 { $agent } 提问…
# The question card's note field. $agent is the agent's name.
main-window-harness-note-placeholder = 添加给 { $agent } 的备注
# The welcome line. $agent is the agent's name.
main-window-harness-welcome-question = 你想让 { $agent } 做什么？
# The Connectors button's tooltip. $count is already worded, such as "2 Connectors"; $agent is the agent's name.
main-window-harness-connectors-tooltip = 此任务中的 { $agent } 可使用 { $count } 个连接器
# The Outputs panel's Work files heading tooltip. $agent is the agent's name.
main-window-harness-work-files-tooltip = { $agent } 自用的文件，例如快照和日志
# The tooltip of "Send without it" in the composer's strip. $agent is the agent's name.
main-window-harness-wont-reach-folder = { $agent } 无法访问此消息中的文件夹
# The tooltip of "Send without it" under a message the daemon refused. $agent is the agent's name.
main-window-harness-wont-reach-unmapped = { $agent } 无法访问此计算机上尚未映射的文件夹

## Notices about the daemon, Claude Code, the tray icon and the keyboard shortcut.

# The reason shown when nothing answers on the daemon's socket. $socket is its path.
main-window-status-nothing-answers = { $socket } 无响应
# A notice's headline when the Mac has no menu-bar icon.
main-window-status-menu-bar-missing = Concierge 无法添加菜单栏图标。
# A notice's headline when the desktop has no tray icon.
main-window-status-tray-missing = Concierge 无法添加托盘图标。
# What a missing menu-bar icon means for closing the window, when the Dock icon brings the app back.
main-window-status-tray-mac-returns = 关闭此窗口后，Concierge 会继续运行。点击程序坞图标可打开窗口，也可通过该图标的菜单退出。
# What a missing menu-bar icon means for closing the window, when nothing brings the app back.
main-window-status-tray-mac-quits = 关闭此窗口会退出 Concierge。
# What a missing tray icon means for closing the window on Linux, when the app can be started again.
main-window-status-tray-linux-returns = 关闭此窗口后，Concierge 会继续运行。再次启动 Concierge 可打开窗口，按 Ctrl+Q 可退出。在 GNOME 上，请安装并启用 AppIndicator 扩展以显示托盘图标。
# What a missing tray icon means for closing the window on Linux, when nothing brings the app back.
main-window-status-tray-linux-quits = 关闭此窗口会退出 Concierge。在 GNOME 上，请安装并启用 AppIndicator 扩展，然后重新启动 Concierge。
# What to do when the global shortcut couldn't be bound, on the Mac.
main-window-status-hotkey-mac = 仍可通过菜单栏图标打开快捷面板。
# What to do when the global shortcut couldn't be bound, on Linux. Keep the quoted command as it is.
main-window-status-hotkey-linux = 在桌面的键盘设置中为「concierge-app --quick-panel」绑定快捷键。
# A notice's headline when the global keyboard shortcut couldn't be set up.
main-window-status-hotkey-failed = Concierge 无法设置键盘快捷键。
# A notice's headline while the UI reaches the daemon for the first time.
main-window-status-connecting = 正在连接…
# A notice's headline while the connection to the daemon is coming back.
main-window-status-reconnecting = 正在重新连接…
# A notice's headline when the daemon isn't running.
main-window-status-not-running = Concierge 未在后台运行。
# The notice's detail when the daemon isn't running. $reason says why.
main-window-status-not-running-detail = 选择「重试」，或等待 Concierge 自动重试。（{ $reason }）
# A notice's headline when the daemon doesn't answer.
main-window-status-not-responding = Concierge 无响应。
# The notice's detail when the daemon doesn't answer. $reason says why.
main-window-status-not-responding-detail = 请重启服务。正在运行的任务会停止，发送下一条消息后即可继续。（{ $reason }）
# A notice's headline when the daemon can't be reached for another reason.
main-window-status-cant-reach = 无法连接到后台运行的 Concierge。
# A notice's headline when the check couldn't tell whether Claude Code is signed in.
main-window-status-claude-unknown = Concierge 无法确定 Claude Code 是否已登录。
# A notice's headline when the installed Claude Code is too old and its version is unknown. $oldest is a version number.
main-window-status-claude-old = 此 Claude Code 版本低于 Concierge 支持的最低版本 { $oldest }。
# A notice's headline when the installed Claude Code is too old. $version and $oldest are version numbers.
main-window-status-claude-old-version = Claude Code { $version } 低于 Concierge 支持的最低版本 { $oldest }。
# The notice's detail for an old Claude Code. Keep the quoted command as it is.
main-window-status-claude-update = 请运行「claude update」或按原安装方式更新，然后重新检查。
# A notice's headline when a Harness's check couldn't tell whether it is ready. $harness is its name.
main-window-status-harness-unknown = Concierge 无法确定 { $harness } 是否就绪。
# A notice's headline when the daemon couldn't be asked about Claude Code.
main-window-status-claude-check-failed = 无法检查 Claude Code。

## The line under the Task header while changes wait for the turn at work to end.

# A waiting change, the first or a later one of the line below. $first is "yes" for the line's start, which takes a capital in English. $project is the Project's name.
main-window-waiting-moves = { $first ->
        [yes] 移至 { $project }
       *[no] 移至 { $project }
    }
# A waiting change when the Project's name isn't known yet. $first is "yes" for the line's start.
main-window-waiting-moves-unnamed = { $first ->
        [yes] 移至新项目
       *[no] 移至新项目
    }
# A waiting change. $first is "yes" for the line's start. $level is an Access level's name.
main-window-waiting-access-level = { $first ->
        [yes] 切换至{ $level }
       *[no] 切换至{ $level }
    }
# A waiting change. $first is "yes" for the line's start. $grant is a Grant's name.
main-window-waiting-grant = { $first ->
        [yes] 开启{ $grant }
       *[no] 开启{ $grant }
    }
# A waiting change. $first is "yes" for the line's start.
main-window-waiting-connectors = { $first ->
        [yes] 应用新的连接器设置
       *[no] 应用新的连接器设置
    }
# A waiting change. $first is "yes" for the line's start.
main-window-waiting-writable = { $first ->
        [yes] 将文件夹设为读写
       *[no] 将文件夹设为读写
    }
# Adds one more waiting change to the earlier ones of the line. $rest is what came before, $next the change.
main-window-waiting-comma = { $rest }，{ $next }
# Joins the waiting changes. $rest is the earlier ones, already joined, $last the final one.
main-window-waiting-and = { $rest }，并{ $last }
# The line under the Task header. $changes lists what waits, as "Moves into Taxes and switches to Full access".
main-window-waiting-line = 本轮结束后将{ $changes }。

# What the sidebar calls a Task that has no title yet.
main-window-untitled-task = 新任务

## The Task rows: what a turn did and what the Task is doing now.

# What a turn did to its files, when it only changed some. $count is how many.
main-window-tally-changed = 已更改 { $count } 个文件
# What a turn did to its files, when it only created some. $count is how many.
main-window-tally-created = 已创建 { $count } 个文件
# What a turn did to its files, when it created some and changed others.
main-window-tally-created-changed = 已创建 { $created } 个文件，更改 { $changed } 个文件
# What the Task is doing, in a word: its message is on its way.
main-window-activity-sending = 正在发送
# What the Task is doing, in a phrase: it asked a question.
main-window-activity-waiting = 等待你回答
# What the Task is doing, in a word: the agent is writing its answer.
main-window-activity-writing = 正在撰写
# What the Task is doing when several tools run at once. $count is how many.
main-window-activity-running-tools = 正在运行 { $count } 个工具
# What the Task is doing, in a word: the agent is thinking.
main-window-activity-thinking = 正在思考
# The name a failure gives a tool call whose tool has no name.
main-window-failed-last-tool = 上次工具调用
# What a failed turn says. $name is the tool's name.
main-window-tool-failed = { $name } 失败
# What a failed turn says, with the reason. $name is the tool's name, $why the first line of its output.
main-window-tool-failed-why = { $name } 失败：{ $why }

## The settings list's groups and sections.

# A heading over a group of settings sections.
main-window-group-app = 应用
# A heading over a group of settings sections.
main-window-group-tasks = 任务
# A heading over a group of settings sections.
main-window-group-you = 个人
# A heading over a group of settings sections.
main-window-group-help = 帮助
# A settings section's name in the list; keep it short.
main-window-section-general = 通用
# A settings section's name in the list; keep it short.
main-window-section-hotkeys = 快捷键
# A settings section's name in the list; keep it short.
main-window-section-defaults = 新任务的默认设置
# A settings section's name in the list; keep it short.
main-window-section-account = 账户
# A settings section's name in the list; keep it short.
main-window-section-connectors = 连接器
# A settings section's name in the list; keep it short.
main-window-section-ensemblr = Ensemblr 桥接
# A settings section's name in the list; keep it short.
main-window-section-skills = 技能
# A settings section's name in the list; keep it short.
main-window-section-network = 网络
# A settings section's name in the list; keep it short.
main-window-section-storage = 任务和存储
# A settings section's name in the list; keep it short.
main-window-section-diagnostics = 诊断
# A settings section's name in the list; keep it short.
main-window-section-about = 关于

## The sidebar's foot and the notice banner.

# A Task mark's tooltip while it works.
main-window-mark-working = 正在运行
# A Task mark's tooltip while it waits for the user.
main-window-mark-needs-you = 待你处理
# A Task mark's tooltip when its last turn failed.
main-window-mark-failed = 失败
# At the foot of the sidebar while the connection to the daemon comes back; keep it short.
main-window-problem-reconnecting = 正在重新连接…
# At the foot of the sidebar when the daemon isn't running; keep it short.
main-window-problem-not-running = Concierge 未运行
# At the foot of the sidebar when the daemon doesn't answer; keep it short.
main-window-problem-not-responding = Concierge 无响应
# At the foot of the sidebar when the daemon can't be reached; keep it short.
main-window-problem-cant-reach = 无法连接 Concierge
# The Settings button's tooltip. $keys is its keyboard shortcut.
main-window-settings-tip = 设置（{ $keys }）
# The tooltip of a notice's close button.
main-window-dismiss = 忽略
# A notice's button; keep it short.
main-window-remedy-try-again = 重试
# A notice's button; keep it short.
main-window-remedy-check-again = 重新检查
# A notice's button; keep it short.
main-window-remedy-got-it = 知道了
# A notice's button; keep it short.
main-window-remedy-restart-when-idle = 空闲时重启
# A notice's button; keep it short.
main-window-remedy-restart-now = 立即重启
# A notice's button; keep it short.
main-window-remedy-cancel = 取消
# A notice's button; keep it short.
main-window-remedy-restart-service = 重启服务

# A Task mark's label while it waits for the user's answer to a question.
main-window-mark-needs-your-answer = 待你回答
# What a Task says while another Machine is at work on a message from another Account. $by is that Account, $machine the Machine.
main-window-elsewhere-working-on = 正在 { $machine } 上处理 { $by } 的消息
# What a Task says while another Machine is at work on it. $machine is the Machine's name.
main-window-elsewhere-at-work = 正在 { $machine } 上运行
# The note under a long tool text that was cut. $count is how many characters are not shown.
main-window-more-characters = …另有 { $count } 个字符

## The sidebar's Automations and the row menus shared by Automations, Projects and Tasks.

# The question when the user leaves the Automation editor with unsaved edits.
main-window-automation-discard-question = 要保存此自动化的变更吗？
# A button in that question; keep it short.
main-window-automation-keep-editing = 继续编辑
# A button in that question; keep it short.
main-window-automation-discard = 放弃
# A button in that question; keep it short.
main-window-automation-save = 保存
# The sidebar's placeholder when there are no Automations.
main-window-automations-none = 暂无自动化
# The sidebar section's heading over the Automations.
main-window-automations-heading = 自动化
# The sidebar row that starts a new Automation.
main-window-new-automation = 新建自动化
# A row menu's item that renames the row.
main-window-rename = 重命名
# A row menu's item that turns an Automation's Trigger off.
main-window-automation-disable = 停用
# A row menu's item that turns an Automation's Trigger on.
main-window-automation-enable = 启用
# A row menu's item that opens the dialog moving a thing to another Account.
main-window-move-to-account = 移至账户…
# A row menu's item that deletes the row; the question follows.
main-window-delete = 删除…
# A row menu's submenu that moves a thing into a Project.
main-window-move-to-project = 移至项目
# The submenu's item that takes a thing out of any Project.
main-window-no-project = 无项目

## The title bar's buttons.

# The tooltip of the title bar's button while the sidebar is shown.
main-window-title-hide-sidebar = 隐藏侧栏
# The tooltip of the title bar's button while the sidebar is hidden.
main-window-title-show-sidebar = 显示侧栏
# The tooltip of the window's minimize button.
main-window-title-minimize = 最小化
# The tooltip of the window's restore button.
main-window-title-restore = 恢复
# The tooltip of the window's maximize button.
main-window-title-maximize = 最大化
# The tooltip of the window's close button.
main-window-title-close = 关闭

## The sidebar's Projects.

# The label of the dialog button that confirms a deletion; keep it short.
main-window-confirm-delete = 删除
# The placeholder of the box a new Project is named in.
main-window-project-name-placeholder = 为项目命名
# The sidebar's placeholder when there are no Projects.
main-window-projects-none = 暂无项目
# The sidebar section's heading over the Projects.
main-window-projects-heading = 项目
# The tooltip of the button that starts a new Project.
main-window-project-new-tip = 新建项目
# The tooltip of the line under the naming box, which moves the new Project to the next Account. $account is that Account's name.
main-window-project-account-tip = 点击切换到 { $account }
# The tooltip of a Project row's button that starts a Task in it.
main-window-project-new-task-tip = 在此项目中新建任务
# The tooltip of a Project row's menu button.
main-window-project-actions = 项目操作
# The tooltip of a folded Project's chevron.
main-window-project-show-tasks = 显示项目任务
# The tooltip of an open Project's chevron.
main-window-project-fold-tasks = 收起项目任务
# A Project menu's item that opens the Project.
main-window-project-open = 打开项目
# A Project menu's item that opens the Project's Connectors.
main-window-project-connectors = 连接器…
# A Project menu's item that opens the Project's Instructions.
main-window-project-instructions = 指令
# A Project menu's item that attaches a Folder.
main-window-project-attach-folder = 附加文件夹
# A Project menu's item that attaches a Folder the agent can only read.
main-window-project-attach-folder-read-only = 以只读方式附加文件夹
# A Project menu's item that asks where the Project goes.
main-window-project-move-to = 移至…
# A Project row's tooltip when it has no Folders. $name is the Project's name; the name goes on the first line.
main-window-project-tooltip-no-folders = { $name }
    暂无文件夹
# The tooltip of the arrow beside New Chat.
main-window-new-menu-tip = 更多新建选项
# An item of the menu beside New Chat.
main-window-new-cowork-task = 新建协作任务
# An item of the menu beside New Chat.
main-window-new-project = 新建项目

## The sidebar's Tasks.

# The sidebar section's heading over the pinned Tasks.
main-window-tasks-pinned = 已置顶
# The sidebar's placeholder when there are no Tasks.
main-window-tasks-none = 你的任务会显示在这里
# The sidebar section's heading over the Tasks.
main-window-tasks-heading = 任务
# A Task menu's item that unpins the Task.
main-window-task-unpin = 取消置顶
# A Task menu's item that pins the Task.
main-window-task-pin = 置顶
# A Task menu's item that opens its Project's directory in the file manager.
main-window-task-open-project-directory = 打开项目目录
# The Move to Project submenu's disabled item when there are no Projects.
main-window-task-no-projects = 暂无项目
# The Move to Project submenu's item that takes the Task out of its Project.
main-window-task-remove-from-project = 从项目中移除
# The question before deleting a Task. $title is the Task's title.
main-window-task-delete-question = 要删除「{ $title }」吗？

## The Setup screen and the welcome screen.

# The Setup screen's title.
main-window-setup-title = 设置 Concierge
# The Setup screen's first paragraph.
main-window-setup-intro = Concierge 需要本机已安装并登录 Claude Code、Codex 或 Pi。可在下方设置 Claude Code 或 Codex。
# What the Setup screen says while the daemon restarts to use a Harness it found. $harness is the Harness's name.
main-window-setup-restarting = 已找到 { $harness }。Concierge 正在重启后台服务以使用它…
# The line beside the Pi documentation button.
main-window-setup-pi-works = 也支持 Pi。请参照其文档设置。
# The button that opens Pi's documentation.
main-window-setup-pi-docs = Pi 文档
# The Setup screen's button that checks the Harnesses again; keep it short.
main-window-setup-check-again = 重新检查
# The welcome screen's hint under the question.
main-window-welcome-hint = 开始聊天、在文件夹中工作，或从侧栏选取任务继续。
# The welcome screen's button that starts a Chat; keep it short.
main-window-welcome-new-chat = 新建聊天
# The welcome screen's button that starts a Cowork task; keep it short.
main-window-welcome-new-cowork = 新建协作任务
# The title of the pane shown while nothing answers for the daemon.
main-window-offline-title = Concierge 无法连接到其后台服务
# The line under that title.
main-window-offline-detail = 服务恢复响应后，聊天、任务和自动化会重新显示。Concierge 会持续重试。
# The pane's button that reaches for the daemon again; keep it short.
main-window-offline-try-again = 重试

## The sidebar's search.

# The placeholder of the sidebar's search box.
main-window-search-placeholder = 搜索所有任务
# The sidebar section's heading over the search hits.
main-window-search-results = 搜索结果
# The sidebar's placeholder when a search matches nothing.
main-window-search-no-match = 无匹配结果
# The sidebar's placeholder in an Account group with nothing in it.
main-window-nothing-here = 这里暂无内容
# The tooltip over an Account's heading when the Account syncs. $name is the Account's name, $host the server it syncs through.
main-window-account-syncs-through = { $name }
    通过 { $host } 同步

# The line under the new Project's naming box. $account is the Account it will go in.
main-window-project-in-account = 位于 { $account }

# The notice's title when the background service is newer than the app.
main-window-skew-newer-title = 退出并重新打开 Concierge 即可更新。

# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-newer-detail = 此应用的版本为 { $app }，其后台服务的版本为 { $daemon }。

# The notice's title when the app was updated under a running background service.
main-window-skew-older-title = Concierge 已更新。请重启后台服务以完成更新。

# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-older-detail = 此应用的版本为 { $app }，后台服务仍在运行 { $daemon }。「空闲时重启」会等待正在运行的任务完成；「立即重启」会停止这些任务，发送下一条消息后即可继续。

# The notice's title while the app asks the service to restart.
main-window-skew-asking = 正在请求后台服务重启…

# Under the waiting title: when the restart happens.
main-window-skew-waiting-detail = 这些任务完成后会立即重启。

# The notice's title while the service restarts.
main-window-skew-restarting = 正在重启后台服务…

# The notice's title when the service couldn't be asked to restart.
main-window-skew-failed = Concierge 无法请求后台服务重启。

# The notice's title while the restart waits for working Tasks. $busy is how many.
main-window-skew-waiting-title = 等待 { $busy } 个任务完成后重启…

# The notice's title when the app is older than a service that speaks another protocol.
main-window-skew-incompatible-newer-title = 请更新 Concierge 以继续使用。

# Under that title. $app and $daemon are the two protocol versions.
main-window-skew-incompatible-newer-detail = 更新后重新打开。此应用的版本早于其后台服务（{ $app } 和 { $daemon }）。

# The notice's title when the service speaks an older protocol than the app.
main-window-skew-incompatible-older-title = 请重启服务以完成更新。

# Under that title.
main-window-skew-incompatible-older-detail = 正在运行的任务会停止，发送下一条消息后即可继续。

# The notice's title when the protocol versions are equal but the service refuses.
main-window-skew-incompatible-equal-title = 请重启 Concierge 以统一版本。

# The header's menu entry for the Task's own scratch folder.
main-window-place-scratch = 暂存区

# The header's menu entry for the Project's own folder.
main-window-place-project-directory = 项目目录
