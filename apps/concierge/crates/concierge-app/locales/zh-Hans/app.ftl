## The app shell: the tray icon, and the notices the app raises when a request fails.

# The tray menu's first item: brings the Main window forward.
app-tray-open = 打开 Concierge
# The tray menu's item that opens the Quick panel.
app-tray-quick-panel = 快捷面板
# The tray menu's item that starts a new Chat.
app-tray-new-chat = 新建聊天
# The tray menu's item that opens Settings.
app-tray-settings = 设置…
# The tray menu's last item: the only way to end the app (it keeps running with its windows closed).
app-tray-quit = 退出
# The tray icon's tooltip while Tasks wait for the user to allow something or answer.
app-tray-waiting = 有 { $count } 个任务需要你处理

# The error notice or empty-state line when a request has no daemon to go to.
app-cant-reach-concierge-in-the-background = 无法连接到后台运行的 Concierge。

# The notice when a Task is started while another is still being started.
app-concierge-is-already-starting-a-task = Concierge 正在启动任务。

# The start of a failure notice: starting a new Chat failed. A reason follows it.
app-couldnt-start-a-chat = 无法开始聊天

# The start of a failure notice: starting a Cowork task failed. A reason follows it.
app-couldnt-start-a-cowork-task = 无法启动协作任务

# The start of a failure notice: starting a Task in a Project failed. A reason follows it.
app-couldnt-start-a-task = 无法启动任务

# A failure notice: what failed (a sentence without its full stop, one of the "Couldn't ..." messages), then the reason from the daemon.
app-failed-try-again = { $failure }。请重试。（{ $error }）

# The start of a failure notice: saving an Automation failed. A reason follows it.
app-couldnt-save-the-automation = 无法保存自动化

# The start of a failure notice: turning an Automation on failed. A reason follows it.
app-couldnt-enable-the-automation = 无法启用自动化

# The start of a failure notice: turning an Automation off failed. A reason follows it.
app-couldnt-disable-the-automation = 无法停用自动化

# The start of a failure notice: renaming an Automation failed. A reason follows it.
app-couldnt-rename-the-automation = 无法重命名自动化

# The start of a failure notice: moving an Automation failed. A reason follows it.
app-couldnt-move-the-automation = 无法移动自动化

# The start of a failure notice: deleting an Automation failed. A reason follows it.
app-couldnt-delete-the-automation = 无法删除自动化

# The start of a failure notice: starting a Run of an Automation failed. A reason follows it.
app-couldnt-start-a-run = 无法开始运行

# The start of a failure notice: making a new secret for an Automation's trigger failed. A reason follows it.
app-couldnt-make-a-new-secret = 无法生成新机密

# The notice when the Task's Project is gone from the daemon, so its folder can't be opened.
app-this-task-isnt-in-a-project-any = 此任务已不属于任何项目。

# The start of a failure notice: opening a folder in the file manager failed. A reason follows it.
app-couldnt-open-the-file-manager = 无法打开文件管理器

# The start of a failure notice: opening a file failed. A reason follows it.
app-couldnt-open-the-file = 无法打开文件

# The start of a failure notice: showing a file in its folder failed. A reason follows it.
app-couldnt-show-the-file-in-its-folder = 无法在文件夹中显示该文件

# The notice when a file the user asked to open is gone. `name` is its file name.
app-file-gone = 磁盘上已找不到 { $name }。它可能已被移动或删除。

# What the picker says about a Share for a Task the daemon doesn't have. `task` is its id.
app-no-such-task = Concierge 中没有任务 { $task }，请选择其他任务。

# The reason shown when Settings can't open the global shortcuts' settings because the shortcut service isn't running. Lowercase: it follows a lead-in.
app-global-shortcuts-not-running = 全局快捷键未运行

# The start of a failure notice: restarting the daemon's service failed. A reason follows it.
app-couldnt-restart-the-service = 无法重启服务

# The notice when a file chosen as a Skill couldn't be added. `name` is its file name, `reason` why.
app-couldnt-add-skill = 无法将 { $name } 添加到技能。（{ $reason }）

# Why a chosen file isn't added as a Skill. Lowercase: it follows a lead-in.
app-skill-too-big = 文件太大，无法用作技能

# The start of a failure notice: renaming a Task failed. A reason follows it.
app-couldnt-rename-the-task = 无法重命名任务

# The start of a failure notice: pinning a Task failed. A reason follows it.
app-couldnt-pin-the-task = 无法置顶任务

# The start of a failure notice: unpinning a Task failed. A reason follows it.
app-couldnt-unpin-the-task = 无法取消置顶任务

# The start of a failure notice: moving a Task failed. A reason follows it.
app-couldnt-move-the-task = 无法移动任务

# The start of a failure notice: deleting a Task failed. A reason follows it.
app-couldnt-delete-the-task = 无法删除任务

# The start of a failure notice: creating a Project failed. A reason follows it.
app-couldnt-create-the-project = 无法创建项目

# The start of a failure notice: renaming a Project failed. A reason follows it.
app-couldnt-rename-the-project = 无法重命名项目

# The start of a failure notice: deleting a Project failed. A reason follows it.
app-couldnt-delete-the-project = 无法删除项目

# The start of a failure notice: moving a Project failed. A reason follows it.
app-couldnt-move-the-project = 无法移动项目

# The start of a failure notice: attaching a Folder to a Project failed. A reason follows it.
app-couldnt-attach-the-folder = 无法附加文件夹

# The start of a failure notice: detaching a Folder from a Project failed. A reason follows it.
app-couldnt-detach-the-folder = 无法分离文件夹

# The start of a failure notice: mapping a Folder to a place on this computer failed. A reason follows it.
app-couldnt-map-the-folder = 无法映射文件夹

# The start of a failure notice: forgetting where a Folder is on this computer failed. A reason follows it.
app-couldnt-forget-where-the-folder-is = 无法清除文件夹位置

# The start of a failure notice: opening a Project's Instructions failed. A reason follows it.
app-couldnt-open-the-instructions = 无法打开指令

# The notice when something is asked of Concierge before its setup is finished.
app-concierge-isnt-set-up-yet-finish-on = Concierge 尚未设置。请先在设置界面完成设置。

# The start of a failure notice: starting the install of Claude Code failed. A reason follows it.
app-couldnt-start-installing = 无法开始安装

# The start of a failure notice: stopping the install of Claude Code failed. A reason follows it.
app-couldnt-stop-installing = 无法停止安装

# The start of a failure notice: starting Claude's sign-in failed. A reason follows it.
app-couldnt-start-signing-in = 无法开始登录

# The start of a failure notice: cancelling Claude's sign-in failed. A reason follows it.
app-couldnt-cancel-signing-in = 无法取消登录

# The name of the global shortcut that opens or closes the Quick panel, in the desktop's own shortcut settings.
app-open-or-close-the-concierge-quick-panel = 打开或关闭 Concierge 快捷面板

# The name of the global shortcut that sends the copied text to Concierge (macOS), in the desktop's shortcut settings.
app-send-copied-text-to-concierge = 将复制的文本发送到 Concierge

# The name of the global shortcut that sends the selected text to Concierge (Linux), in the desktop's shortcut settings.
app-send-selection-to-concierge = 将选中的内容发送到 Concierge

# Why the daemon can't start: the app's code signature was refused. Shown in Settings after a lead-in.
app-bad-signature = macOS 不接受此副本的签名，请重新安装 Concierge

# A refusal from macOS's background-service manager. `said` is the system's description, `code` its error code to look up.
app-service-error = { $said }（SMAppService 错误 { $code }）

# Why the daemon can't start from an app without its launch agent. Shown in Settings after a lead-in.
app-missing-part = 此 Concierge 副本缺少组件，请重新安装

# Why the daemon doesn't start while the user has its launch agent turned off. `where` names the macOS settings page.
app-agent-turned-off = Concierge 无权在后台运行，请在 { $where } 中启用

# Shown when a pasted picture can't be kept (Linux). The two names are environment variables and stay as written.
app-nowhere-for-pictures-linux = XDG_CACHE_HOME 和 HOME 均未设置，无法保存粘贴的图片。

# Shown when a pasted picture can't be kept (macOS). HOME is an environment variable and stays as written.
app-nowhere-for-pictures-macos = HOME 未设置，无法保存粘贴的图片。

# Shown when a picture can't be copied because the desktop has no clipboard Concierge can reach.
app-no-clipboard = 桌面环境未提供 Wayland 数据控制或 X11，无法将图片复制到剪贴板。

# What the Automation form says once a save went through.
app-saved = 已保存。

# What the Automation form says once Run now started a Run on this computer.
app-started-a-run-it-shows-under-runs = 已开始运行，可在「运行」中查看。

# What the Automation form says once its trigger's secret was replaced.
app-made-a-new-secret-the-old-one = 已生成新机密，旧机密已失效。

# What the Automation editor says when there is nowhere to write the prompt file.
app-concierge-cant-find-your-cache-directory-so = Concierge 找不到缓存目录，无法在编辑器中打开提示词。

# The start of a failure notice: opening an Automation's prompt in the user's editor failed. A reason follows it.
app-couldnt-open-the-prompt-in-your-editor = 无法在编辑器中打开提示词

# What the Automation editor says once it took in a save from the user's editor.
app-took-in-the-prompt-you-saved-in = 已读取你在编辑器中保存的提示词。选择「保存」即可保留。

app-couldnt-read-the-prompt-you-saved = 无法读取你在编辑器中保存的提示词

# The notice when the composer's @ file search failed. `error` says why.
app-couldnt-look-for-files = 无法查找文件。（{ $error }）

# The start of a failure notice: sending the user's answer to a Computer use request failed. A reason follows it.
app-couldnt-send-your-answer = 无法发送你的回答

# The start of a failure notice: stopping a Computer use session failed. A reason follows it.
app-couldnt-stop-computer-use = 无法停止计算机操作

# The start of a failure notice: starting a Computer use session failed. A reason follows it.
app-couldnt-start-computer-use = 无法开始计算机操作

# What "Couldn't change ..." names when several Connectors were changed at once. Lowercase: it sits inside a sentence.
app-the-connectors = 连接器

# The notice when saving a Connector's setting failed. `subject` is the Connector's name, or "the Connectors"; `error` says why.
app-couldnt-change-connectors = 无法更改{ $subject }。请重试。（{ $error }）

# The notice when reading Ensemblr's Projects failed. `what` is the sentence saying it, `error` why.
app-links-read-failed = { $what }。（{ $error }）

# The folder chooser's confirm button (it attaches the chosen Folder).
app-attach = 附加

# What the UI says when the folder chooser can't open on Linux. The portal package names stay as written.
app-no-file-chooser-linux = Concierge 无法打开文件选择器。请安装带文件选择器的 XDG 桌面门户，例如 xdg-desktop-portal-gtk 或 xdg-desktop-portal-kde。

# What the UI says when the folder chooser can't open on macOS.
app-no-file-chooser-macos = Concierge 无法打开文件选择器。

# What a picture's placeholder says when the daemon couldn't be asked about it.
app-couldnt-ask-for-it-it-shows-once = 无法发出请求。Concierge 恢复连接后会显示。

# Why a picture isn't shown: it is outside the Task's Folders.
app-picture-its-outside-this-tasks-folders = 图片不在此任务的文件夹内。

# Why a picture isn't shown: loading pictures from the web is off.
app-picture-pictures-from-the-web-are-off-in = 设置中已关闭网络图片。

# Why a picture isn't shown: its web address isn't https.
app-picture-its-address-isnt-secure-so-it-wasnt = 图片地址不安全，未加载。

# Why a picture isn't shown: the Task's Access level can't reach the web.
app-picture-this-tasks-access-level-doesnt-reach-the = 此任务的访问级别不允许访问网络。

# Why a picture isn't shown: the file doesn't exist.
app-picture-theres-no-such-file = 文件不存在。

# Why a picture isn't shown: the file is over the size limit.
app-picture-its-larger-than-10-mb = 图片超过 10 MB。

# Why a picture isn't shown: the file isn't an image.
app-picture-it-isnt-a-picture = 文件不是图片。

# Why a picture isn't shown: the address didn't answer.
app-picture-couldnt-reach-it = 无法访问该图片。

# Why a picture isn't shown: its address is on the local network, which answers can't reach.
app-picture-local-address = 图片位于本机所在的局域网中，回答中的图片无法从那里加载。

# What the dialog says when the Accounts pane was busy at its last step.
app-another-request-about-the-accounts-is-running = 正在处理另一项账户请求，请稍后重试。

# The notice when deleting a Memory file failed. `name` is the file's name, `error` why.
app-couldnt-delete-memory-file = 无法删除 { $name }。请重试。（{ $error }）

# The start of a failure notice: changing the Task's model failed. A reason follows it.
app-couldnt-change-the-model = 无法更改模型

# The start of a failure notice: changing the Task's thinking level failed. A reason follows it.
app-couldnt-change-the-thinking-level = 无法更改思考级别

# The start of a failure notice: changing the Task's agent (Harness) failed. A reason follows it.
app-couldnt-change-the-agent-for-this-task = 无法更改此任务的智能体

# The start of a failure notice: changing which Account a Task syncs to failed. A reason follows it.
app-couldnt-change-where-this-task-syncs = 无法更改此任务的同步位置

# The start of a failure notice: changing the Task's Access level; `access` is the level's name failed. A reason follows it.
app-couldnt-change-access = 无法将访问级别改为{ $access }

# The start of a failure notice: turning a Grant on for a Task failed. A reason follows it.
app-couldnt-switch-grant-on = 无法开启{ $grant }

# The start of a failure notice: turning a Grant off for a Task failed. A reason follows it.
app-couldnt-switch-grant-off = 无法关闭{ $grant }

# The open panel's button when Open with… asks which app to use.
app-open = 打开

# What the Share picker says when there is nothing to send.
app-theres-nothing-to-share = 没有可分享的内容。

# What the Share picker says when the shortcut found no selected text and the clipboard is empty.
app-no-text-is-selected-and-the-clipboard = 未选中文本，剪贴板也没有文本。

# Notice when the AppImage couldn't install itself as the app started. { $reason } is the system's own error, in English.
app-couldnt-set-up-start-at-login = 无法将 Concierge 设置为登录时打开。请在终端中使用 --install 运行 AppImage 以重试。（{ $reason }）
