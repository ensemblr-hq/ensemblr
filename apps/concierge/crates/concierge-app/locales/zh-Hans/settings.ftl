
## Settings: the model and state layers (defaults, storage, network, about, shortcuts, skills, open at login, keys)

# Defaults for new Tasks, line at the top of the pane. `concierge chat` is a command; keep it in backticks.
settings-m-defaults-applies-to = 适用于从主窗口、快捷面板和 `concierge chat` 新建的任务。自动化使用各自的设置。

# Defaults for new Tasks, note under the "Follow my last choice" switch.
settings-m-defaults-follow-note = 更改任务的访问级别或审批模式后，新任务也会使用该设置。

# Note after a change switched Grants off. { $name } is a Grant such as Browser control, { $level } the Access level.
settings-m-defaults-off-one = { $name } 已关闭：{ $level }不允许使用此授权。

# Same for several Grants. { $names } is a list of Grants.
settings-m-defaults-off-many = { $names } 已关闭：{ $level }不允许使用这些授权。

# Confirm dialog title before every new Task starts at Full access.
settings-m-defaults-full-title = 要让所有新任务都使用完全访问吗？

# Confirm dialog text for Full access.
settings-m-defaults-full-detail = 新任务会以你的身份操作，访问范围不受限制。

# Confirm button for Full access.
settings-m-defaults-full-confirm = 使用完全访问

# Confirm dialog title before every new Task starts in Never ask mode.
settings-m-defaults-never-ask-title = 要让所有新任务都使用「从不询问」吗？

# Confirm dialog title before every new Task starts in Auto mode.
settings-m-defaults-auto-title = 要让所有新任务都使用「自动」吗？

# Confirm dialog text for Auto mode.
settings-m-defaults-auto-detail = 新任务会直接执行访问级别范围内的任何操作，不再询问。

# Confirm button for Auto mode.
settings-m-defaults-auto-confirm = 使用「自动」

# Confirm dialog title before a Grant is on for every new Task. { $grant } is the Grant's name.
settings-m-defaults-grant-title = 要为所有新任务开启{ $grant }吗？

# Confirm dialog text for the browser control Grant.
settings-m-defaults-grant-detail-browser = 新任务可以使用你真实且已登录的浏览器。

# Confirm dialog text for the computer use Grant.
settings-m-defaults-grant-detail-computer = 每轮获得你的允许后，新任务可以查看屏幕并操作鼠标和键盘。

# Confirm button for a Grant. { $grant } is the Grant's name.
settings-m-defaults-grant-confirm = 开启{ $grant }

# Access level row note. { $note } is what the level allows, { $names } the Grants it switches off.
settings-m-defaults-level-switches-off = { $note }将关闭{ $names }。

# Approval mode row note for Ask.
settings-m-defaults-mode-ask = 每次写入、执行 Shell 命令或对外操作前都会询问。

# Approval mode row note for Auto.
settings-m-defaults-mode-auto = 自动执行操作，但永久删除任务暂存区之外的内容前会询问。

# Approval mode row note for Never ask. Ask first is a Connector setting.
settings-m-defaults-mode-never-ask = 仅在使用设为「先询问」的连接器时询问。

# Model and thinking level lists, first row: Claude Code's own default.
settings-m-defaults-claude-code-default = Claude Code 默认设置

# Model list, shown while Claude Code has not said which models it offers.
settings-m-defaults-models-unknown = Claude 启动后将显示可用模型。

# Model list, line under the first row when Claude Code gives no description.
settings-m-defaults-whichever-model = 使用 Claude Code 选择的模型。

# Model list, line under the first row when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-in-use-until = 在 Claude Code 重新提供 { $name } 前使用此模型。

# Model list, warning when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-no-longer-offered = Claude Code 已不再提供 { $name }。新任务会使用 Claude Code 的默认模型。

# Model name with the 1M token context suffix. { $name } is the model alias, such as Sonnet.
settings-m-defaults-wide-context = { $name }（1M 上下文）

# Thinking level row, line under Claude Code default.
settings-m-defaults-think-default-detail = 由 Claude Code 决定思考时长。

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
settings-m-defaults-think-high-detail = 更深入

# Thinking level row name.
settings-m-defaults-think-xhigh = 超高

# Thinking level row, line under Extra high.
settings-m-defaults-think-xhigh-detail = 进一步深入

# Thinking level row name.
settings-m-defaults-think-max = 最高

# Thinking level row, line under Max.
settings-m-defaults-think-max-detail = 最深入

# Storage settings, line at the top of the pane.
settings-m-storage-intro = 查看本机任务以及 Concierge 和任务保留的内容，包括已删除任务的内容。在此处移除的文件会移至废纸篓。

# Storage settings, line under the "Clean up deleted Tasks" button: what it takes and what it leaves.
settings-m-storage-cleanup-line = 包括任务暂存区及其智能体的会话文件。任务在文件夹或主目录中创建的文件会保留，可在「任务」中逐个移除。

# Storage settings, line above the list of Tasks.
settings-m-storage-tasks-line = 列出所有未删除的任务，以及磁盘上仍有文件的已删除任务，并显示各自保留的内容。可勾选多项一起删除。

# Storage settings, line above the orphans: files that belong to no Task.
settings-m-storage-orphans-line = 不属于任何已知任务的暂存区文件夹和 Claude Code 文件。

# Storage settings, note under the speech model row: what removing it costs.
settings-m-storage-speech-model-note = 下次使用听写时会重新下载所需的模型。

# Storage settings, tooltip on a disabled Move to trash button for a live Task's Scratch or Claude Code files.
settings-m-storage-in-use = 任务仍在使用此项。要移除它，请删除任务。

# Storage settings, tooltip on a disabled Move to trash button for an Output outside the cleanable folders.
settings-m-storage-outside = 此项位于 Concierge 可清理的文件夹之外。

# Storage settings, title for a Task that has no title yet.
settings-m-storage-untitled = 无标题

# Storage settings, filter choice: all Tasks, live and deleted.
settings-m-storage-shown-all = 全部

# Storage settings, filter choice: only Tasks that were not deleted.
settings-m-storage-shown-live = 未删除

# Storage settings, filter choice: only deleted Tasks.
settings-m-storage-shown-deleted = 已删除

# Storage settings, sort choice: largest first.
settings-m-storage-sort-size = 大小

# Storage settings, sort choice: latest first.
settings-m-storage-sort-date = 日期

# Storage settings, Project filter choice for a Project without a name.
settings-m-storage-unnamed-project = 未命名项目

# Storage settings, Project filter choice for Tasks in no Project.
settings-m-storage-no-project = 无项目

# Storage settings, Project filter button when no Project is picked.
settings-m-storage-all-projects = 所有项目

# Dialog title before a deleted Task is removed from the Sync server. { $title } is the Task's title.
settings-m-storage-remove-title = 要从服务器移除「{ $title }」吗？

# Dialog text under that title. { $server } is the Sync server's host.
settings-m-storage-remove-note = 历史记录、文件和发布副本会从 { $server } 永久删除。你和分享对象的计算机将在下次同步时删除本地副本。在同步前，副本仍保留在这些计算机上。此操作无法撤销。

# Task title used inside the remove-from-server question when the Task has no title.
settings-m-storage-untitled-task = 无标题任务

# Line under a Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-active = 活动时间：{ $when }

# Line under a deleted Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-deleted = 删除时间：{ $when }

# Storage totals bar legend: Task Scratch folders.
settings-m-storage-share-scratch = 暂存区

# Storage totals bar legend: files attached to messages.
settings-m-storage-share-attachments = 附件

# Storage totals bar legend: Outputs kept outside a Scratch folder.
settings-m-storage-share-outputs-elsewhere = 暂存区外的产出文件

# Storage totals bar legend: Claude Code session files.
settings-m-storage-share-claude-sessions = Claude Code 会话

# Storage totals bar legend: Codex session files.
settings-m-storage-share-codex-sessions = Codex 会话

# Storage totals bar legend: Pi session files.
settings-m-storage-share-pi-sessions = Pi 会话

# Storage totals bar legend: Muse Code session files.
settings-m-storage-share-muse-sessions = Muse Code 会话

# Storage totals bar legend: downloaded speech models.
settings-m-storage-share-speech-models = 语音模型

# Storage totals bar legend: Concierge's database.
settings-m-storage-share-database = 数据库

# Storage item kind label: a Scratch folder.
settings-m-storage-kind-scratch = 暂存区

# Storage item kind label: an Output the Task created.
settings-m-storage-kind-created = 已创建

# Storage item kind label: an Output the Task changed.
settings-m-storage-kind-changed = 已更改

# Storage item kind label: a folder the Task works in.
settings-m-storage-kind-work-folder = 工作文件夹

# Storage item kind label: the downloaded speech model.
settings-m-storage-kind-speech-model = 语音模型

# Storage item line when the file is gone.
settings-m-storage-missing = 缺失

# Storage item line. { $size } is a size such as 2.1 MB.
settings-m-storage-in-attachments = 附件占用 { $size }

# Storage item line for an Output or work folder inside the Task's Scratch.
settings-m-storage-in-scratch = 位于任务暂存区

# Summary of files a bulk action moves to the trash, such as "3 items, 2.1 MB".
settings-m-storage-batch-summary = { $count } 项，{ $size }

# Count of files, such as "3 items".
settings-m-storage-items = { $count } 项

# Message after files were moved to the trash. { $size } is the space freed.
settings-m-storage-trashed = 已将 { $count } 项（{ $size }）移至废纸篓。

# Storage settings, tooltip on a deleted Task that can't be picked for bulk cleanup.
settings-m-storage-nothing-to-clean = 剩余文件都在你的文件夹或主目录中，请逐个移除。

settings-m-storage-hidden-tasks = 已隐藏 { $count } 个磁盘上没有任何内容的已删除任务。

# Storage settings, bulk summary under the list. "Tasks" are Concierge Tasks.
settings-m-storage-bulk-summary = { $count } 个任务，{ $size }

# Dialog title before deleting one picked Task. { $title } is the Task's title.
settings-m-storage-bulk-delete-one = 要删除「{ $title }」吗？

# Dialog title before deleting several picked Tasks.
settings-m-storage-bulk-delete-many = 要删除 { $count } 个任务吗？

# Dialog text when the one picked Task was deleted already. { $size } is the space its files take.
settings-m-storage-bulk-description-already-one = 此任务已删除。它的暂存区和会话文件（{ $size }）会移至废纸篓。它在文件夹或主目录中创建的文件会保留。

# Dialog text when every picked Task was deleted already.
settings-m-storage-bulk-description-already-many = 这些任务已删除。它们的暂存区和会话文件（{ $size }）会移至废纸篓。它们在文件夹或主目录中创建的文件会保留。

# Dialog text when the one picked Task is live.
settings-m-storage-bulk-description-live-one = 此任务的对话会删除，暂存区和会话文件（{ $size }）会移至废纸篓。它在文件夹或主目录中创建的文件会保留。

# Dialog text when several live Tasks are picked.
settings-m-storage-bulk-description-live-many = 这些任务的对话会删除，暂存区和会话文件（{ $size }）会移至废纸篓。它们在文件夹或主目录中创建的文件会保留。

# Dialog text when live Tasks are picked together with exactly one that was deleted already.
settings-m-storage-bulk-description-mixed-one = 这些任务的对话会删除，暂存区和会话文件（{ $size }）会移至废纸篓。其中 1 个任务已删除，仅剩文件。任务在文件夹或主目录中创建的文件会保留。

# Dialog text when live Tasks are picked together with { $already } that were deleted already (two or more).
settings-m-storage-bulk-description-mixed-many = 这些任务的对话会删除，暂存区和会话文件（{ $size }）会移至废纸篓。其中 { $already } 个任务已删除，仅剩文件。任务在文件夹或主目录中创建的文件会保留。

# Storage settings, row over the list while nothing is picked.
settings-m-storage-select-all = 全选

# Storage settings, row over the list. { $picked } of { $selectable } Tasks are picked and take { $size }.
settings-m-storage-selection-line = 已选 { $picked } 项，共 { $selectable } 项 · { $size }

# Message after Tasks were deleted from the Storage list.
settings-m-storage-bulk-deleted = 已删除 { $count } 个任务。

# Error when the one live Task could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-one = 无法删除任务。（{ $error }）

# Error when some of several live Tasks could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-many = 有 { $failed } 个任务无法删除，共选中 { $asked } 个。（{ $error }）

# Delete Task dialog text when the Task's storage was not read yet.
settings-m-storage-deletion-general = 任务的对话会删除，暂存区和会话文件会移至废纸篓。它在文件夹中更改的文件会保留。

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-scratch = 任务暂存区（{ $size }）

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-claude = 任务的 Claude Code 会话（{ $size }）

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-codex = 任务的 Codex 会话（{ $size }）

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-pi = 任务的 Pi 会话（{ $size }）

# Part of the delete question: the Muse Code session. { $size } is its size, such as 48 KB.
settings-m-storage-deletion-muse = 任务的 Muse Code 会话（{ $size }）

# Delete Task dialog text when no files go to the trash.
settings-m-storage-deletion-nothing = 任务的对话会删除。

# Delete Task dialog text when one thing goes to the trash. { $what } is such as "its Scratch (2.1 MB)".
settings-m-storage-deletion-one = 任务的对话会删除，{ $what }会移至废纸篓。

# Delete Task dialog text when two things go to the trash.
settings-m-storage-deletion-two = 任务的对话会删除，{ $first }和{ $second }会移至废纸篓。

# Delete Task dialog, added after the text above when the Task created Outputs outside its Scratch.
settings-m-storage-deletion-with-outputs = { $moved }下方是此任务创建的文件，勾选后才会移除。

# Network settings, line at the top of the pane: what the lists are for and when a change takes hold.
settings-m-network-applies-to = 适用于低于主目录访问级别的任务和运行，下次启动智能体时生效。正在运行的任务和运行会继续使用启动时的主机列表。

# Network settings note on what no list can do. `:28981` is a port.
settings-m-network-ports-note = 低于主目录访问级别时，任务只能访问端口 80 和 443。要访问其他端口，例如 Paperless 的 `:28981`，请使用主目录访问。

# Network settings note on why a host on this computer can stay blocked after it was added.
settings-m-network-localhost-note = 仅指向此计算机的名称仍会被阻止，除非列表中也包含 `localhost` 或其地址。

# Network settings line above the user's own hosts. Folder access and Sandboxed are access levels.
settings-m-network-your-hosts-line = 文件夹访问可访问这些主机。沙箱模式仅允许访问智能体程序所需的主机。

# Network settings line above a Connector's hosts. Home access, Sandboxed are access levels.
settings-m-network-servers-line = 每个连接器在低于主目录访问的任何级别都可访问自己的主机，包括沙箱模式。

# Network settings line above the built-in hosts.
settings-m-network-built-in-line = 所有任务均可访问这些主机。

# Network settings line above the hosts a Task's proxy refused.
settings-m-network-refused-line = 添加主机后，文件夹访问级别的任务即可访问。任务曾尝试访问下列主机，但被拒绝。

# Alert note when the network settings file is invalid; what is wrong with the file shows under it.
settings-m-network-problem-note = 修复网络设置文件前，访问级别低于完全访问的任务无法启动。请打开文件，修复下方的问题后重试。

# Placeholder of the host field while it is empty.
# Same as English.
settings-m-network-placeholder = example.com

# Refusal under the host field when the host is already listed. { $host } is the typed host.
settings-m-network-already-in-list = `{ $host }` 已在此列表中。

# Refusal under the host field when a listed pattern covers the typed host.
settings-m-network-list-covers = 此列表中的 `{ $listed }` 已涵盖 `{ $host }`。

settings-m-network-invalid = `{ $host }` 不是主机名、`*.` 通配符或 IP 地址。
settings-m-network-apex = 这涵盖 { $apex } 的子域名，但不包括 { $apex } 本身。如果也需要，请单独添加 { $apex }。
settings-m-network-shared-service = { $service } 为任何人托管网站，因此 *.{ $service } 会让任务访问其中所有网站，包括陌生人的。请改为填写确切的主机。
settings-m-network-top-level = *.{ $domain } 涵盖 .{ $domain } 下的所有网站。请改为填写你需要的主机。

# Refusal under the host field when a built-in host is reached at every access level.
settings-m-network-reached-every-level = 所有访问级别均已能访问 `{ $host }`。

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-every-level-through = 所有访问级别均已能通过 `{ $through }` 访问 `{ $host }`。

# Refusal under the host field when a built-in host is reached by Folder access.
settings-m-network-reached-folder-access = 文件夹访问已能访问 `{ $host }`。

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-folder-access-through = 文件夹访问已能通过 `{ $through }` 访问 `{ $host }`。

# About, and the copied version info: the build of a development build.
settings-m-about-development-build = 开发版

# About, "Installed" row: the app was built from source, not installed as an AppImage or from Nix.
settings-m-about-install-mac-app = Mac 应用
settings-m-about-install-source = 从源代码构建

# Copied version info line. { $build } is a commit and date, or the development build text.
settings-m-about-build-line = 构建：{ $build }

# Copied version info line. { $install } is AppImage, Nix or the built-from-source text.
settings-m-about-installed-line = 安装方式：{ $install }

# Copied version info line. { $id } is the app id, such as dev.ensemblr.concierge.
settings-m-about-app-id-line = 应用 ID：{ $id }

# Copied version info line. { $version } is the daemon's version.
settings-m-about-service-line = 后台服务：{ $version }

# Row label in the report's App section.
settings-m-about-row-version = 版本

# Row label in the report's App section.
settings-m-about-row-build = 构建

# Row label in the report's App section.
settings-m-about-row-installed = 安装方式

# Row label in the report's App section.
settings-m-about-row-app-id = 应用 ID

# Shortcuts settings, command name: start a new chat.
settings-m-shortcuts-label-new-chat = 新建聊天

# Shortcuts settings, command name: open Settings.
settings-m-shortcuts-label-open-settings = 打开设置

# Shortcuts settings, command name: search across all Tasks.
settings-m-shortcuts-label-search-tasks = 搜索所有任务

# Shortcuts settings, command name: go to the previous Task in the sidebar.
settings-m-shortcuts-label-previous-task = 上一个任务

# Shortcuts settings, command name: go to the next Task in the sidebar.
settings-m-shortcuts-label-next-task = 下一个任务

# Shortcuts settings, command name: scroll to the message the user wrote before.
settings-m-shortcuts-label-previous-prompt = 上一条提示词

# Shortcuts settings, command name: scroll to the message the user wrote after.
settings-m-shortcuts-label-next-prompt = 下一条提示词

# Shortcuts settings, command name: toggle the sidebar.
settings-m-shortcuts-label-toggle-sidebar = 显示或隐藏侧栏

# Shortcuts settings, command name: toggle the Outputs panel.
settings-m-shortcuts-label-toggle-outputs = 显示或隐藏产出文件

# Shortcuts settings, command name on macOS: the app stays in the menu bar, so this closes windows only.
settings-m-shortcuts-label-close-all-windows = 关闭所有窗口

# Shortcuts settings, command name on Linux: quit the app.
settings-m-shortcuts-label-quit = 退出

# Shortcuts settings, line under the search command.
settings-m-shortcuts-description-search-tasks = 将光标移至侧栏搜索框。

# Shortcuts settings, line under the previous and next prompt commands.
settings-m-shortcuts-description-prompt-jump = 在当前任务中跳至你发送的上一条或下一条消息。

# Shortcuts settings, line under the close-all-windows command on macOS.
settings-m-shortcuts-description-quit-mac = Concierge 会在菜单栏中继续运行。可通过菜单栏图标退出。

# Shortcuts settings, line under the quit command on Linux.
settings-m-shortcuts-description-quit = 可在任意 Concierge 窗口使用。

# Shortcuts settings, warning under a command whose keystroke another command has. { $command } is that command's name.
settings-m-shortcuts-clash-command = 此快捷键也用于{ $command }

# Shortcuts settings, warning under a command whose keystroke text fields act on.
settings-m-shortcuts-clash-text-fields = 文本输入框使用此按键

# Send key setting, detail under the Enter option on Linux.
settings-m-shortcuts-detail-enter-linux = 按 Shift+Enter 换行。

# Send key setting, detail under the Enter option on macOS. ⇧ is the Shift key glyph.
settings-m-shortcuts-detail-enter-mac = 按 ⇧Enter 换行。

# Send key setting, detail under the Ctrl+Enter (⌘Enter on macOS) option.
settings-m-shortcuts-detail-ctrl-enter = 按 Enter 换行。

# Composer hint. { $keys } is the key that sends, such as Enter or Ctrl+Enter.
settings-m-shortcuts-hint-send = 按 { $keys } 发送

# Quick panel hint under an answer. { $keys } is the key that sends.
settings-m-shortcuts-hint-quick-panel = { $keys } 提问 · Esc 关闭

# Skills section, text under the section title. Scratch is a Task's own folder.
settings-m-skills-intro = 技能是所有智能体在任务需要时加载的指令，会同步到你的其他计算机。低于完全访问时，任务会将新技能留在暂存区，供你添加。

# Skills section, line under the Concierge Skills title.
settings-m-skills-concierge-line = 新任务会使用已开启的技能以及各智能体自带的技能。

# Skills section, shown when the list of Concierge Skills is empty.
settings-m-skills-none-yet = 暂无 Concierge 技能。添加后，所有智能体均可使用。

# Skills section, line under the agents' own skills title.
settings-m-skills-harnesses-line = 这些技能由各智能体管理，Concierge 只列出它们。请在智能体中添加或移除。

# Skills section, shown when an agent's list holds none.
settings-m-skills-no-own = 暂无自带技能。

# Delete dialog title. { $name } is the Skill's name.
settings-m-skills-delete-title = 要删除「{ $name }」吗？

# Delete dialog text under the title.
settings-m-skills-delete-note = 你的账户下所有计算机的新任务都将不再使用此技能。此操作无法撤销。

# Count of an agent's own skills, next to its name.
settings-m-skills-counted = { $count ->
    [0] 无技能
   *[other] { $count } 项技能
}

# Where an agent keeps its skills, one folder. { $directory } is a path in backticks, drawn as code.
settings-m-skills-looks-in-one = 在 { $directory } 中查找。

# Where an agent keeps its skills, several folders. { $first } is a comma-separated list of paths in backticks, { $last } the final one.
settings-m-skills-looks-in-many = 在 { $first } 和 { $last } 中查找。

# Skill editor title for a new Skill.
settings-m-skills-new-title = 新建技能

# Skill editor title for an existing Skill. { $name } is the Skill's name.
settings-m-skills-edit-title = 编辑 { $name }

# Where on macOS the user turns Concierge back on after turning it off. Match the wording of the system's own Settings app.
settings-m-open-at-login-login-items = 系统设置 › 通用 › 登录项与扩展

# Open at login row where a Nix configuration decides.
settings-m-open-at-login-managed-by-nix = 由你的 Nix 配置管理。

# Open at login row when the user turned the Mac app off in System Settings. { $where } is the System Settings path.
settings-m-open-at-login-system-settings = Concierge 已在{ $where }中关闭。可前往该处重新启用。

# Open at login row on Linux where home-manager decides. { $option } is a home-manager option name.
settings-m-open-at-login-nix-linux = 通过 `{ $option }` 更改。

# Open at login row on macOS where a Nix configuration decides.
settings-m-open-at-login-nix-mac = 请在 Nix 配置中负责启动 Concierge 的位置更改。

# Open at login row when the AppImage leaves the autostart entry to another installation.
settings-m-open-at-login-other-installation = 本机还通过其他方式安装了 Concierge，例如 home-manager。AppImage 不会修改该安装。请在相应的安装设置中更改。

# Open at login row on Linux for a build that is neither the AppImage nor started by Nix.
settings-m-open-at-login-nothing-linux = 只有 AppImage 或通过 Nix 安装的 Concierge 才能在登录时打开。当前构建不支持此功能。

# Open at login row on macOS for a binary run outside its app bundle.
settings-m-open-at-login-nothing-mac = 只有「应用程序」中的 Concierge.app 才能在登录时打开。当前构建在应用程序包外运行。

# Recovery key field, while it is empty. Shows the shape of the key; keep the groups of four.
# Same as English.
settings-m-keys-placeholder = XXXX-XXXX-XXXX-…

# Recovery key row while signing in to an Account that exists already.
settings-m-keys-sign-in-key-line = 账户中的所有数据均使用此密钥加密。没有密钥时，此计算机可以登录，但无法同步。

# Row that unlocks an Account. The key is 32 letters and digits.
settings-m-keys-unlock-line = 输入你记下的 32 个字母和数字。

# Fingerprint row in Settings. Collaborators are the people a Task is shared with.
settings-m-keys-fingerprint-line = 协作者看到的是这个指纹。如果对方看到的指纹不同，请等到核对一致后再分享。

# Recovery key row of an Account that can make a new key.
settings-m-keys-recovery-row-line = 用于在新计算机上解锁此账户。

# Dialog title before a new Recovery key replaces the old one.
settings-m-keys-new-key-title = 要生成新的恢复密钥吗？

# Dialog note under the new-key question.
settings-m-keys-new-key-note = 当前恢复密钥会失效。新计算机只能使用新密钥读取账户。已登录的计算机会继续同步。

# Title of the screen that shows a Recovery key made with the Account.
settings-m-keys-save-title = 保存恢复密钥

# Title of the screen that shows a Recovery key that replaced another.
settings-m-keys-save-new-title = 保存新的恢复密钥

# Line on the Recovery key screen saying what the key is for.
settings-m-keys-save-line = 新计算机需要此密钥才能读取账户内容。请将密钥保存在密码管理器中，或写下来。密钥仅在此处显示一次。

# Line on the Recovery key screen saying the old key no longer works.
settings-m-keys-old-key-gone = 旧恢复密钥已失效。

# Warning on the Recovery key screen about losing the key.
settings-m-keys-loss-warning = 如果丢失此密钥和所有已登录此账户的计算机，数据将永久丢失。包括服务器管理员在内，任何人都无法恢复。

# Checkbox label that has to be ticked before the Recovery key screen closes.
settings-m-keys-kept-label = 我已将密钥妥善保存

# Line above the fingerprints in a shared Task's Collaborator list.
settings-m-keys-compare-line = 请通过 Concierge 之外的渠道与对方核对指纹。指纹不一致可能表示密钥已被替换，请核对一致后再分享。

# Warning under a Collaborator whose key changed after they were invited.
settings-m-keys-changed-since-invited = 对方的密钥在受邀后发生了变更。继续分享前，请与对方核对此指纹。

# Warning under the Task's starter whose key changed after the Collaborator joined.
settings-m-keys-changed-since-joined = 对方的密钥在你加入后发生了变更。继续分享前，请与对方核对此指纹。

# Line under the Recovery key screen's title. { $email } is the Account's email, { $host } the server.
settings-m-keys-for-line = 用于 `{ $host }` 上的 `{ $email }`。

# Defaults for new Tasks, error line when a change failed. { $error } is the daemon's reason.
settings-m-defaults-change-failed = 无法更改默认设置。请重试。（{ $error }）

# Network settings, error line when a change to the hosts failed. { $error } is the daemon's reason.
settings-m-network-change-failed = 无法更改主机列表。请重试。（{ $error }）

# Skills section, error line when turning a Skill on or off failed. { $error } is the daemon's reason.
settings-m-skills-toggle-failed = 无法开启或关闭技能。请重试。（{ $error }）

# Skills section, error line when deleting a Skill failed. { $error } is the daemon's reason.
settings-m-skills-delete-failed = 无法删除技能。请重试。（{ $error }）

# Skills section, error line when reading a Skill failed. { $error } is the daemon's reason.
settings-m-skills-read-failed = 无法读取技能。（{ $error }）

# Storage settings, error line when removing a Task from the Sync server failed. { $error } is the reason.
settings-m-storage-remove-failed = 无法从服务器移除。请重试。（{ $error }）

# Storage settings, error line when moving files to the trash failed. { $error } is the reason.
settings-m-storage-trash-failed = 无法移至废纸篓。请重试。（{ $error }）

# Storage settings, error line when moving deleted Tasks' files to the trash failed. { $error } is the reason.
settings-m-storage-bulk-trash-failed = 无法将任务文件移至废纸篓。（{ $error }）

# Open at login row, error line when changing the setting failed. { $error } is the reason.
settings-m-open-at-login-change-failed = 无法更改 Concierge 的登录启动设置。请重试。（{ $error }）

# Open at login row, error line when reading what starts at login failed. { $error } is the reason.
settings-m-open-at-login-read-failed = 无法读取登录启动设置。（{ $error }）

## Settings panes: General, Hotkeys, Network, Storage, Skills, About, Defaults, Ensemblr Bridge, Connectors, and the parts they share.

# General pane, the Open at login row's description.
settings-general-open-at-login-description = 登录时启动 Concierge。

# General pane, under the Startup heading (macOS).
settings-general-startup-line-macos = 登录时，Concierge 会在菜单栏中启动，不打开窗口。无论此设置如何，登录时触发的自动化都会照常运行。

# General pane, under the Startup heading (Linux).
settings-general-startup-line-other = 登录时，Concierge 会在托盘中启动，不打开窗口。无论此设置如何，登录时触发的自动化都会照常运行。

# General pane, shown while the system hasn't answered yet.
settings-general-checking = 正在检查登录启动设置…

# General pane, the locked value when a Nix configuration turns Open at login on; keep it short.
settings-general-on = 开启

# General pane, the locked value when a Nix configuration turns Open at login off; keep it short.
settings-general-off = 关闭

# General pane, the label of the Open at login row.
settings-general-open-at-login = 登录时打开

# General pane, button that reads the login list again after a failure.
settings-general-try-again = 重试

# General pane, the section heading.
settings-general-startup = 启动

# Settings panes, button that loads a pane again after a failure.
settings-parts-try-again = 重试

# Settings panes, the failure line: what failed, then why. $what is the pane's own sentence, $reason the daemon's words.
settings-parts-failed-with-reason = { $what }：{ $reason }

# About pane, under the name. { $version } is the version number.
settings-about-version = 版本 { $version }

# About pane, row label for the build.
settings-about-build = 构建

# About pane, row label for how Concierge was installed.
settings-about-installed = 安装方式

# About pane, row label for who made Concierge.
settings-about-creator = 创建者

# About pane, row label for the application id.
settings-about-app-id = 应用 ID

# About pane, row label for the background service.
settings-about-background-service = 后台服务

# About pane, row label for the license.
settings-about-license = 许可证

# About pane, row label for the Rust crates' licenses.
settings-about-rust-crates = Rust 软件包

# About pane, heading of the open source software section.
settings-about-open-source = 开源软件

# About pane, button that copies the version info; keep it short.
settings-about-copy-version = 复制版本信息

# About pane, shown beside the Copy button for a moment after copying.
settings-about-copied = 已复制

# About pane, tooltip of the Quit button. { $keys } is the shortcut.
settings-about-quit-tooltip = 退出 Concierge（{ $keys }）

# About pane, button that quits the app; keep it short.
settings-about-quit = 退出 Concierge

# Connectors pane, heading of the section with the default for every Task.
settings-connectors-default-title = 所有任务的默认设置

# Connectors pane, shown when reading the Connectors failed, before the reason.
settings-connectors-waiting-failed = 无法读取连接器

# Connectors pane, shown while the Connectors load.
settings-connectors-waiting-loading = 正在读取连接器…

# Connectors pane, button that shows or hides how a Connector starts and its tools' own names.
settings-connectors-technical = 技术详情

# Connectors pane, shown under an open Connector that listed no tools.
settings-connectors-no-tools = 上次连接时未提供工具。

# Connectors pane, in an opened Connector that isn't connected and has no known tools.
settings-connectors-tools-once-connected = 连接后会显示它的工具。

# Connectors pane, button that shows or hides a Connector's tools. { $count } is how many.
settings-connectors-tools-count = 工具 · { $count }

# Ensemblr Bridge pane, the line under the default section's heading.
settings-ensemblr-default-line = 适用于所有任务，项目或任务另有设置时除外。任务还需要一个关联的 Ensemblr 项目，可在项目的 Ensemblr 标签页中关联，也可使用消息输入框中的桥接按钮。

# Ensemblr Bridge pane, the line under the Messages heading.
settings-ensemblr-messages-line = Ensemblr 智能体可在这里向任务发送消息。

# Ensemblr Bridge pane, heading of the section that says how Ensemblr is.
settings-ensemblr-status = 状态

# Ensemblr Bridge pane, heading of the section with the default for every Task.
settings-ensemblr-default-title = 所有任务的默认设置

# Ensemblr Bridge pane, heading of the section that picks the Task that takes Ensemblr's agents' messages.
settings-ensemblr-messages = 消息

# Defaults pane, shown when reading the defaults failed, before the reason.
settings-defaults-waiting-failed = 无法读取默认设置

# Defaults pane, shown while the defaults load.
settings-defaults-waiting-loading = 正在读取默认设置…

# Defaults pane, the Harness row's description.
settings-defaults-harness-line = 新任务启动时使用的智能体程序。发送第一条消息前可以更改。

# Defaults pane, under the model section's heading.
settings-defaults-model-line = 设置新的 Claude Code 任务所用的模型和回答前的思考级别。其他智能体的任务使用各自的默认设置。模型不支持所选级别时，将使用最接近的级别。

# Defaults pane, heading of the Access level section.
settings-defaults-access-title = 访问级别

# Defaults pane, under the Access level heading.
settings-defaults-access-line = 新任务可以访问的范围。

# Defaults pane, heading of the Approval mode section.
settings-defaults-approval-title = 审批模式

# Defaults pane, under the Approval mode heading. Ask, Auto and Never ask are the mode names.
settings-defaults-approval-line = 设置新任务是否在操作前询问。「询问」和「自动」模式下，超出访问级别的操作会先询问。「从不询问」模式下会直接拒绝。

# Defaults pane, heading of the Grants section.
settings-defaults-grants-title = 授权

# Defaults pane, under the Grants heading.
settings-defaults-grants-line = 新任务可在访问级别外获得的权限。

# Defaults pane, the Model row's description when the chosen model has none.
settings-defaults-model-fallback = 新任务启动时使用的模型。

# Defaults pane, label of the Model row.
settings-defaults-model = 模型

# Defaults pane, title of the section on the Subagents a Task's agent starts.
settings-defaults-agents-title = 子智能体

# Defaults pane, under that title.
settings-defaults-agents-line = 任务的智能体为分担工作而启动的智能体。更改会从下一轮起应用到此计算机上的所有任务。

# Defaults pane, label of the switch that lets a Task's agent start Subagents on other agents than its own, such as Codex from Claude Code.
settings-defaults-cross-harness = 跨智能体程序编排

# Defaults pane, that switch's description.
settings-defaults-cross-harness-line = 任务的智能体可以用此处安装的任何智能体程序启动子智能体。关闭后，只能用自己的程序启动。

# Defaults pane, label of the switch for the Subagents an agent has itself. `{ $harness }` is its name, such as Codex.
settings-defaults-native-subagents = { $harness } 自带的子智能体

# Defaults pane, that switch's description.
settings-defaults-native-subagents-line = { $harness } 也可以用自己的工具启动子智能体。关闭后，只能通过 Concierge 启动。

# Defaults pane, label of the row for Muse Code's Contributor mode, a setting of Muse Code's own.
settings-defaults-contributor = Contributor 模式

# Defaults pane, the Contributor mode row's description.
settings-defaults-contributor-line = 使用 Muse 订阅时，Meta 可能会用你的提示词、代码和回答训练其模型。作为回报，你会获得更多用量。

# Defaults pane, Contributor mode: the choice that follows Muse Code's own setting.
settings-defaults-contributor-as-in-muse = 按 Muse Code 中的设置

# Under that choice in the menu. /settings is a command in Muse Code; keep it.
settings-defaults-contributor-as-in-muse-line = 沿用 Muse 自身 /settings 中的设置。

# Defaults pane, Contributor mode: the choice that turns it off for every Muse Code Task.
settings-defaults-contributor-off = 关闭

# Under that choice in the menu.
settings-defaults-contributor-off-line = Meta 不会用你的任务发送的内容进行训练。下次启动任务时生效。

# Defaults pane, heading of the model and thinking level section.
settings-defaults-model-title = 模型和思考级别

# Defaults pane, label of the Harness row.
settings-defaults-harness = 智能体程序

# Defaults pane, label of the Thinking level row.
settings-defaults-thinking = 思考级别

# Defaults pane, label of the switch that makes a Task's last level or mode the default.
settings-defaults-follow = 沿用上次选择

# Hotkeys pane, the recorder's button text while it waits for the new keys; keep it short, it sits in a button.
settings-hotkeys-recording = 按下新的快捷键 · Esc 取消

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Linux keyboards.
settings-hotkeys-needs-modifier-linux = 请按住 Ctrl、Alt 或 Super 再按其他键，或使用功能键。

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Mac keyboards.
settings-hotkeys-needs-modifier-mac = 请按住 Control、Option 或 Command 再按其他键，或使用功能键。

# Hotkeys pane, what an unbound global shortcut shows; keep it short.
settings-hotkeys-not-set = 未设置

# Hotkeys pane, under a global shortcut whose keys change only in the desktop's settings.
settings-hotkeys-change-in-desktop = 请在桌面的键盘设置中更改。

# Hotkeys pane, macOS: under a global shortcut that couldn't be registered.
settings-hotkeys-keys-taken = 其他应用已在使用此快捷键。仍可通过菜单栏图标打开快捷面板。

# Hotkeys pane, macOS: under a shortcut other than the Quick panel's that couldn't be registered.
settings-hotkeys-keys-taken-other = 其他应用已在使用此快捷键。

# Hotkeys pane, heading of the global shortcuts section.
settings-hotkeys-global-title = 全局快捷键

# Hotkeys pane, under the global shortcuts heading.
settings-hotkeys-global-line = 这些快捷键由桌面环境管理。Concierge 运行时，可在任何应用中使用。

# Hotkeys pane, macOS: under the global shortcuts heading.
settings-hotkeys-global-line-mac = 这些快捷键由 Concierge 设置。Concierge 运行时，可在任何应用中使用。

# Hotkeys pane, heading of the section that picks the key that sends a message.
settings-hotkeys-send-title = 发送消息快捷键

# Hotkeys pane, under the Send messages with heading.
settings-hotkeys-send-line = 适用于主窗口和快捷面板。

# Hotkeys pane, button that resets every in-app shortcut.
settings-hotkeys-reset-all = 全部恢复默认

# Hotkeys pane, heading of the in-app shortcuts section.
settings-hotkeys-in-app-title = 应用内快捷键

# Hotkeys pane, under the in-app shortcuts heading.
settings-hotkeys-in-app-line = 点击快捷键或选中后按 Enter，再按下新的组合键。

# Hotkeys pane, tooltip of a shortcut's keys button. { $command } is the command's name.
settings-hotkeys-change-for = 更改{ $command }的快捷键

# Hotkeys pane, tooltip of the button that resets one shortcut. { $keys } are its default keys.
settings-hotkeys-back-to = 恢复为 { $keys }

# Hotkeys pane, shown while the global shortcuts are being set up.
settings-hotkeys-setting-up = 正在设置…

# Hotkeys pane, button that opens the desktop's shortcut settings; keep it short.
settings-hotkeys-change = 更改…

# Hotkeys pane, warning when the desktop's shortcut settings couldn't be opened. { $failure } is the reason.
settings-hotkeys-settings-failed = 无法打开桌面快捷键设置。（{ $failure }）

# Hotkeys pane, the value of a global shortcut that is turned off; keep it short.
settings-hotkeys-off = 关闭

# Hotkeys pane, under a turned-off global shortcut. { $switch } is an environment variable name.
settings-hotkeys-turned-off = 已由 { $switch } 关闭。

# Hotkeys pane, above the command to bind by hand.
settings-hotkeys-bind-by-hand = 请在桌面设置中为此命令绑定快捷键：

# Network pane, button that adds a refused host to the allowed hosts; keep it short.
settings-network-add = 添加

# Network pane, button that hides the refused hosts; keep it short.
settings-network-dismiss = 忽略

# Network pane, heading of the section that lists hosts a Task's proxy refused.
settings-network-refused-title = 任务访问被拒绝的主机

# Network pane, shown in an empty host list the user can add to.
settings-network-none-yet = 暂无。

# Network pane, shown in an empty host list the user can't change.
settings-network-none = 无。

# Network pane, heading of the section with the hosts the user allows.
settings-network-your-hosts-title = 自定义主机

# Network pane, heading of the section with the hosts each Connector may reach.
settings-network-connectors-title = 连接器

# Network pane, row label for the hosts every level may reach.
settings-network-every-level = 所有访问级别

# Network pane, row label for the hosts Folder access adds.
settings-network-folder-access-adds = 文件夹访问额外允许

# Network pane, heading of the section with the hosts that are always allowed.
settings-network-built-in-title = 内置

# Network pane, row label for the path of the settings file.
settings-network-file = 文件

# Network pane, row label for the path a settings file link points to.
settings-network-links-to = 指向

# Network pane, button that opens the settings file; keep it short.
settings-network-open-settings-file = 打开设置文件

# Network pane, note under the lists. { $path } is where the list is kept; the backticks show it in the code font.
settings-network-kept-in = Concierge 将此列表保存在 `{ $path }` 中。

# Network pane, button that reads the network settings again; keep it short.
settings-network-try-again = 重试

# Network pane, shown when the settings couldn't be read. { $failure } is the reason.
settings-network-load-failed = 无法读取网络设置。请重试。（{ $failure }）

# Network pane, shown while the network settings load.
settings-network-loading = 正在读取网络设置…

# Network pane, tooltip of the button that takes a host out of a list.
settings-network-remove = 移除

# Network pane, label before the paths a Connector may read; keep it short, it has a fixed width.
settings-network-reads = 读取

# Network pane, label before the paths a Connector may write; keep it short, it has a fixed width.
settings-network-writes = 写入

# Network pane, Pictures section, the switch row's description.
settings-network-pictures-load-line = 显示回复中链接的图片。Concierge 通过安全连接获取每张图片一次，不发送 Cookie，并将图片与任务一同保存。关闭后，需要点击「加载图片」才能显示对应图片。

# Network pane, Pictures section, under its heading.
settings-network-pictures-line = 回复中的图片来自你的文件夹、任务文件或网络。

# Network pane, Pictures section, label of the switch row.
settings-network-pictures-load = 加载网络图片

# Network pane, heading of the Pictures section.
settings-network-pictures-title = 图片

# Skills pane, shown when listing the Skills failed, before the reason.
settings-skills-waiting-failed = 无法列出技能

# Skills pane, shown while the Skills load.
settings-skills-waiting-loading = 正在读取技能…

# Skills pane, button that starts a new Skill; keep it short.
settings-skills-new = 新建技能

# Skills pane, heading of the section with the Skills every agent gets.
settings-skills-concierge-title = Concierge 技能

# Skills pane, heading of the section with the skills each installed agent keeps itself.
settings-skills-harnesses-title = 智能体自带的技能

# Skills pane, button that hides a refusal message; keep it short.
settings-skills-dismiss = 忽略

# Skills pane, under a Skill's description when the Machine has several Accounts. { $account } is the Account's name.
settings-skills-in-account = 位于 { $account }

# Skills pane, tooltip of the button that moves a Skill to another Account.
settings-skills-move = 移至账户…

# Skills pane, tooltip of the button that edits a Skill.
settings-skills-edit = 编辑

# Skills pane, tooltip of the button that deletes a Skill. The dots mean a question follows.
settings-skills-delete = 删除…

# Skills pane, the editor's line under its title. name: and description: are the SKILL.md front matter keys, which stay as they are.
settings-skills-editor-line = 编辑整个 SKILL.md。文件开头的 name: 指定技能名称，description: 说明智能体何时应使用此技能。

# Skills pane, the editor's label before the Account picker.
settings-skills-account = 账户

# Skills pane, editor button that saves the Skill; keep it short.
settings-skills-save = 保存

# Skills pane, editor button that closes the editor without saving; keep it short.
settings-skills-cancel = 取消

# Skills pane, the confirm button of the dialog that deletes a Skill; keep it short.
settings-skills-delete-confirm = 删除

# Storage pane, shown when measuring failed, before the reason.
settings-storage-waiting-failed = 无法统计 Concierge 的磁盘占用

# Storage pane, shown while the daemon measures.
settings-storage-waiting-loading = 正在统计 Concierge 的磁盘占用…

# Storage pane, label of the measure-again button while it measures; keep it short.
settings-storage-measuring = 正在统计…

# Storage pane, label of the button that measures again; keep it short.
settings-storage-refresh = 刷新

# Storage pane, button that hides the notices after a move to the trash; keep it short.
settings-storage-dismiss = 忽略

# Storage pane, warning heading over the files the daemon kept. { $what } is a count with its noun, such as "2 files".
settings-storage-stayed = { $what } 保留在原处：

# Storage pane, the cleanup row's description when no deleted Task has files left.
settings-storage-nothing-to-clean = 没有可清理的内容。

# Storage pane, button that opens the question about cleaning up deleted Tasks; keep it short.
settings-storage-clean-up = 清理…

# Storage pane, label of the cleanup row.
settings-storage-deleted-files = 已删除任务的文件

# Storage pane, heading of the cleanup section.
settings-storage-cleanup-title = 清理已删除的任务

# Storage pane, button that opens the question about removing every orphan; keep it short.
settings-storage-remove-all = 全部移除…

# Storage pane, title of the question about removing every orphan.
settings-storage-remove-orphans-title = 要移除所有残留文件吗？

# Storage pane, heading of the orphans section.
settings-storage-orphans-title = 残留文件

# Storage pane, heading of the speech model section.
settings-storage-speech-title = 语音模型

# Storage pane, title of the question about cleaning up deleted Tasks.
settings-storage-cleanup-question = 要清理已删除的任务吗？

# Storage pane, tooltip of the button that opens a file or folder.
settings-storage-open = 打开

# Storage pane, tooltip of the button that shows a file or folder in the file manager.
settings-storage-show = 在文件管理器中显示

# Storage pane, tooltip of the button that moves a file or folder to the trash.
settings-storage-move-to-trash = 移至废纸篓

# Storage pane, title of the question before moving one file or folder to the trash. { $name } is its name.
settings-storage-move-question = 要将「{ $name }」移至废纸篓吗？

# Storage pane, button that opens the question about deleting the picked Tasks; keep it short.
settings-storage-delete = 删除…

# Storage pane, heading of the totals section.
settings-storage-on-disk = 磁盘占用

# Storage pane, small text after the total size, as in "1.2 GB in total".
settings-storage-in-total = 合计

# Storage pane, the confirm button of the question about moving files to the trash; keep it short.
settings-storage-confirm-trash = 移至废纸篓

# Storage pane, the confirm button of the question about deleting the picked Tasks; keep it short.
settings-storage-confirm-delete = 删除

# Storage pane, beside a Task in the delete question when the Task is already deleted.
settings-storage-deleted-already = 已删除

# Storage pane, under the list in the trash questions. { $summary } is a count and a size, such as "3 items, 2.1 MB".
settings-storage-total = 总计：{ $summary }

# Storage pane, shown in the Tasks list when the filters match no Task.
settings-storage-no-match = 没有匹配的任务。

# Storage pane, shown in the Tasks list when the Tasks that remain keep no files.
settings-storage-no-files = 没有任务在磁盘上保留文件。

# Storage pane, shown in the Tasks list when there are no Tasks.
settings-storage-no-tasks = 暂无任务。

# Storage pane, heading of the Tasks section.
settings-storage-tasks-title = 任务

# Storage pane, label before the sort buttons.
settings-storage-sort-by = 排序方式

# Storage pane, button on a deleted Task that removes it from the Sync server.
settings-storage-remove-from-server = 从服务器移除

# Storage pane, the confirm button of the question about removing a Task from the Sync server; keep it short.
settings-storage-remove = 移除

# Storage pane, small mark beside a deleted Task's title; keep it short.
settings-storage-deleted = 已删除

# Storage pane, shown under an open Task that keeps no files.
settings-storage-nothing-on-disk = 磁盘上没有内容。

# Settings, the line under the Ensemblr Bridge page's title.
settings-view-ensemblr-intro = 此处的任务可启动和操控 Ensemblr 中的智能体，这些智能体也可向任务发送消息。

# Settings, tooltip of the Back button in the narrow header. (Esc) is the key that does the same.
settings-view-back-tip = 返回（Esc）

# Settings, the word before the section's name in the narrow header; keep it short.
settings-view-title = 设置

# Settings, the Back button at the top of the section list; keep it short.
settings-view-back = 返回

## Settings, General pane: the Language section (ADR 0212).

# General pane, heading of the Language section.
settings-language-title = 语言

# General pane, the label of the row that picks the language.
settings-language-row = 语言

# General pane, the line under the Language row's label.
settings-language-description = Concierge 的界面显示语言。

# General pane, first choice of the language picker: follow the computer's language. Other choices are language names in their own language and are not translated.
settings-language-system = 跟随系统

# General pane, heading of the dictation section.
settings-dictation-title = 听写

# General pane, label of the row that picks the speech model dictation uses.
settings-dictation-model = 语音模型
