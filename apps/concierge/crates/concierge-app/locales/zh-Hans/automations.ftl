## The Automation editor: its header, tabs, Trigger, Settings, Connectors and Run history, and the lines the sidebar shows for an Automation.

## Header and tabs

# The tag beside the Trigger line while the Trigger is armed. Keep it short.
automations-standing-listening = 正在监听
# The tag while the Trigger is turned on but can't fire. Keep it short.
automations-standing-not-listening = 未监听
# The tag, and the sidebar's second line, for an Automation that is turned off.
automations-disabled = 已停用
# The editor's name field, empty.
automations-name-placeholder = 为此自动化命名
# The Prompt tab's editor, empty.
automations-prompt-placeholder = 每次运行时，智能体应做什么？
# The label of the switch that turns a saved Automation on and off.
automations-header-enabled = 已启用
# The switch's tooltip while the Automation is on.
automations-header-enabled-tip-on = 暂停触发器，仍可立即运行。
# The switch's tooltip while the Automation is off.
automations-header-enabled-tip-off = 允许触发器再次启动运行
# The header's button that starts a Run at once. Keep it short.
automations-header-run-now = 立即运行
# The header's Save button. Keep it short.
automations-header-save = 保存
# The tooltip of the header's Delete button.
automations-header-delete-tip = 删除此自动化
# Shown in the header's line while the saved Automation has edits not yet saved.
automations-header-unsaved = 有未保存的变更
# The header's line after the Trigger, naming when the last Run was. $when is a span such as "2 h ago".
automations-header-last-run = 上次运行：{ $when }
# A part of the header's line that follows the Trigger, set off by a dot. $text is the part, such as the last Run or where Runs happen.
# Same as English.
automations-header-dotted = · { $text }

automations-header-runs-every = 在每台计算机上运行
automations-header-runs-on = 在 { $machines } 上运行
automations-run-now-asked = 已请求 { $machines } 运行。
# A tab's name. Keep it short.
automations-tab-prompt = 提示词
# A tab's name. Keep it short.
automations-tab-settings = 设置
# A tab's name. Keep it short.
automations-tab-connectors = 连接器
# A tab's name. Keep it short.
automations-tab-runs = 运行

## Run now tooltips

# The Run now tooltip when this Machine isn't one of the ones that run the Automation. $machines is a list of Machine names.
automations-run-now-elsewhere = 在 { $machines } 上开始运行
# The Run now tooltip when the form has edits not yet saved.
automations-run-now-saved = 运行已保存的版本
# The Run now tooltip.
automations-run-now-plain = 立即开始运行，无需等待触发器

## The header's line about the Trigger

# The header's line for a schedule: the schedule in words, then when it next runs. $words is such as "Every weekday at 09:00", $next such as "Next Run tomorrow at 09:00, in 14 h.".
automations-header-schedule = { $words }。{ $next }
# The header's line for a schedule that is still empty.
automations-header-no-schedule = 尚未设置时间计划。
# The header's line for a schedule the daemon can't read.
automations-header-bad-schedule = Concierge 无法读取此时间计划。
# The header's line for a Watched Folder Trigger with no Folder chosen.
automations-header-no-folder = 尚未选择要监视的文件夹。
# The header's line for a Watched Folder Trigger. $name is the Folder's name.
automations-header-next-folder = 下次运行：{ $name } 中的内容发生变更时
# The header's line for a Local webhook Trigger.
automations-header-next-webhook = 下次运行：Webhook 被调用时
# The header's line for a Login or wake Trigger.
automations-header-next-login = 下次运行：登录或唤醒计算机时
# The header's line for a Terminal command Trigger. $command is the command to type.
automations-header-next-terminal = 下次运行：在终端运行「{ $command }」时
# The header's line for a turned-off Automation. $kind is the Trigger's kind, $off the sentence saying nothing starts.
automations-header-off = { $kind }。{ $off }

## Schedules in words

# What a turned-off Automation's schedule says instead of its next Run.
automations-turned-off = 已关闭，重新开启后才会开始运行。
# What a schedule that never matches again says.
automations-never-again = 此后没有符合条件的时间。
# The next Run of a schedule. $when is such as "tomorrow at 09:00", $span such as "in 14 h".
automations-next-run-in = 下次运行：{ $when }，{ $span }。
# A time today. $time is such as "09:00".
automations-when-today = 今天 { $time }
# A time tomorrow. $time is such as "09:00".
automations-when-tomorrow = 明天 { $time }
# A time on a later day. $day is a weekday or a date, such as "Monday" or "1 January 2027". $time is such as "09:00".
automations-when-day = { $day } { $time }
# How far a time is from now, ahead. $count is a number of minutes.
automations-in-minutes = { $count } 分钟后
# How far a time is from now, behind. $count is a number of minutes.
automations-minutes-ago = { $count } 分钟前
# How far a time is from now, ahead. $count is a number of hours.
automations-in-hours = { $count } 小时后
# How far a time is from now, behind. $count is a number of hours.
automations-hours-ago = { $count } 小时前
# How far a time is from now, ahead. $count is a number of days.
automations-in-days = { $count } 天后
# How far a time is from now, behind. $count is a number of days.
automations-days-ago = { $count } 天前
# A time less than a minute ahead.
automations-in-under-a-minute = 不到一分钟后
# A time less than a minute behind.
automations-just-now = 刚刚

## Kinds of Trigger

# A kind of Trigger, on its button and in the Run history. Keep it short.
automations-trigger-schedule = 时间计划
# A kind of Trigger. Keep it short.
automations-trigger-watched-folder = 监视文件夹
# A kind of Trigger. Keep it short.
automations-trigger-local-webhook = 本地 Webhook
# A kind of Trigger. Keep it short.
automations-trigger-login-or-wake = 登录或唤醒
# A kind of Trigger. Keep it short.
automations-trigger-terminal-command = 终端命令
# What the Run history calls a Run the user started with Run now.
automations-cause-run-now = 立即运行

## Why a form can't be saved

# The error under an empty name.
automations-error-blank-name = 请为自动化命名。
# The error under an empty prompt.
automations-error-blank-prompt = 请填写每次运行时智能体要做的事。
# The error under an empty schedule.
automations-error-blank-schedule = 请输入时间计划，例如 0 9 * * MON 表示每周一 { $time }。
# The error under a schedule the app can't read. $why says what is wrong.
automations-error-bad-schedule = Concierge 无法读取此时间计划：{ $why }。

automations-schedule-fault-blank = 内容为空
automations-schedule-fault-fields = 它有 { $count } 个部分，而不是分、时、日、月、星期这五个
# The error under a Watched Folder Trigger with no Folder.
automations-error-no-watched-folder = 请选择要监视的文件夹。
# The error under a watched Folder that isn't a full path.
automations-error-relative-watched-folder = 监视文件夹需要以 / 开头的完整路径。
# The error under the Machines row when every Machine is switched off.
automations-error-no-machines = 请至少选择一台计算机来运行。
# A field's name inside a sentence, with its article.
automations-field-name = 名称
# A field's name inside a sentence, with its article.
automations-field-prompt = 提示词
# A field's name inside a sentence, with its article.
automations-field-schedule = 时间计划
# A field's name inside a sentence, with its article.
automations-field-watched-folder = 监视文件夹
# A field's name inside a sentence, with its article.
automations-field-machines = 计算机
# Joins a list of field names with the last one. $rest is the earlier names joined by commas, $last the last name.
automations-join-and = { $rest }和{ $last }
# The separator between the earlier names in a list.
automations-join-comma = {"、"}
# What the form says over its fields when Save is refused. $fields is such as "the Prompt and the Schedule".
automations-refusal = 暂时无法保存。请检查{ $fields }。

## The sidebar's lines and the Run history's rows

# The sidebar's line for an Automation whose Trigger can't fire. Keep it short.
automations-wont-start = 不会自动运行
# The sidebar's line for an Automation in a Project. $project is the Project's name, $state the line that would show without it.
# Same as English.
automations-summary-with-project = { $project } · { $state }
# The sidebar's line for a schedule. $when is such as "in 2 h".
automations-next-run = 下次运行：{ $when }
# The sidebar's line for a Watched Folder Trigger. $name is the Folder's name.
automations-watching = 正在监视 { $name }
# What the Run history says for a Run with no title yet.
automations-untitled-run = 无标题
# What the Run history says for a Run whose Task was deleted.
automations-task-deleted = 任务已删除
# What the question before deleting an Automation says goes with it.
automations-deletion-note = 触发器会一并删除。各次运行会作为任务保留。
# The question before deleting an Automation. $name is its name.
automations-deletion-question = 要删除自动化「{ $name }」吗？
# What deleting a Task adds to its question when the Task is a Run. $automation is the Automation's name.
automations-run-deletion-note = 此任务来自 { $automation } 的一次运行。运行记录会保留，但对话会删除。
# The Run history's detail under a Run's title. $cause is what started it, $started when.
# Same as English.
automations-history-cause-started = { $cause } · { $started }

## Prompt tab

# The count of lines under the prompt.
automations-line-count = { $count } 行
# What the foot of the Prompt tab says while the prompt is open in the user's own editor.
automations-prompt-open-elsewhere = 在你的编辑器中打开。在那里保存后会自动更新到这里。
# The button that opens the prompt in the user's Markdown app. Keep it short.
automations-prompt-open-in-editor = 在编辑器中打开
# The tooltip of that button.
automations-prompt-open-in-editor-tip = 在你的 Markdown 应用中编辑
# The button that turns the formatted prompt into its editor. Keep it short.
automations-prompt-edit = 编辑
# The tooltip of that button.
automations-prompt-edit-tip = 编辑 Markdown
# The button that turns the editor back into the formatted prompt. Keep it short.
automations-prompt-read = 阅读
# The tooltip of that button.
automations-prompt-read-tip = 查看排版后的内容

## Settings tab: Trigger

# The Trigger section's title.
automations-trigger-title = 触发器
# The Trigger section's line.
automations-trigger-line = 设置自动化何时自行运行。你随时可以立即运行。
# The note under a Login or wake Trigger.
automations-trigger-login-note = 登录或计算机从睡眠中唤醒时开始运行。
# The hint above the cron field. The text in backticks is a cron line and stays as it is.
automations-trigger-cron-hint = 依次为分钟、小时、日期、月份和星期几。`0 9 * * 1-5` 表示每个工作日 { $time }。
# The label of the schedule field.
automations-field-schedule-label = 时间计划
# The button that shows or hides the cron field.
automations-schedule-advanced = 高级：cron
# A day of the week on the schedule's picker. Keep it to three letters or fewer.
automations-day-mon = 周一
# A day of the week on the schedule's picker. Keep it short.
automations-day-tue = 周二
# A day of the week on the schedule's picker. Keep it short.
automations-day-wed = 周三
# A day of the week on the schedule's picker. Keep it short.
automations-day-thu = 周四
# A day of the week on the schedule's picker. Keep it short.
automations-day-fri = 周五
# A day of the week on the schedule's picker. Keep it short.
automations-day-sat = 周六
# A day of the week on the schedule's picker. Keep it short.
automations-day-sun = 周日
# The word between the days and the time on the schedule's picker, as in "Mon Tue at 09:00". Keep it short.
automations-schedule-at = 时间
# The tooltip of the hour menu.
automations-schedule-hour = 小时
# The tooltip of the minute menu.
automations-schedule-minute = 分钟
# Shown instead of the picker when the schedule needs more than days and a time.
automations-schedule-cron-only = 请在下方用 cron 编辑此时间计划。它包含日期和时间之外的条件。
# The button that goes back to the days and time picker.
automations-schedule-simple = 改为选择日期和时间
# The label of the watched Folder field.
automations-watched-label = 监视文件夹
# The hint under that label.
automations-watched-hint = 此文件夹中的内容发生变更时开始运行。
# What the field says before a Folder is chosen.
automations-watched-none = 未选择文件夹
# The button that changes the watched Folder.
automations-watched-change = 更改文件夹
# The button that chooses the watched Folder.
automations-watched-choose = 选择文件夹
# The note where the webhook's URL and secret will be, while the Automation is unsaved.
automations-webhook-unsaved = 保存自动化后即可获取 Webhook 的 URL 和机密。
# The label of the webhook's URL field.
# Same as English.
automations-webhook-url = URL
# The hint under that label.
automations-webhook-url-hint = 在此计算机上用 POST 请求调用。
# The label of the webhook's secret field.
automations-webhook-secret = 机密
# The hint under that label. The text in backticks is a header and stays as it is.
automations-webhook-secret-hint = 请通过 `Authorization: Bearer <secret>` 发送机密。缺少机密的请求会被拒绝。
# The button that replaces the webhook's secret.
automations-webhook-rotate = 生成新机密
# The tooltip of that button.
automations-webhook-rotate-tip = 旧机密将失效
# The label of the terminal command field.
automations-command-label = 命令
# The hint under that label.
automations-command-hint = 保存自动化后，在终端中运行此命令。
# The tooltip of the button that copies the webhook's URL.
automations-copy-url = 复制 URL
# The tooltip of the button that copies the webhook's secret.
automations-copy-secret = 复制机密
# The tooltip of the button that copies the terminal command.
automations-copy-command = 复制命令

## Settings tab: Project, Folders, Access

# A Project's row label, and the menu's choice for no Project.
automations-where-project = 项目
# The line under that label.
automations-where-project-line = 每次运行都会使用项目的指令、记忆和文件夹。
# The Project's picker when no Project is chosen.
automations-no-project = 无项目
# The Folders row's label.
automations-where-folders = 文件夹
# The line under that label.
automations-where-folders-line = 每次运行都会使用这些文件夹以及所属项目的文件夹。
# The button that adds a Folder.
automations-add-folder = 添加文件夹
# The section's title.
automations-where-title = 项目和文件夹
# The section's line.
automations-where-line = 每次运行使用的项目和文件夹。
# A Folder chip's tooltip line for a Folder that comes from the Project. $name is the Project's name.
automations-folder-from-project = 来自项目 { $name }
# The tooltip of the button that takes a Folder off the Automation.
automations-remove-folder-tip = 移除此文件夹
# The Access level row's label.
automations-access-level = 访问级别
# The Approval mode row's label.
automations-approval-mode = 审批模式
# The section's title.
automations-access-title = 访问
# The section's line.
automations-access-line = 设置每次运行的访问范围和是否需要先询问。
# The section's title.
automations-grants-title = 授权
# The section's line.
automations-grants-line = 设置每次运行可在访问级别外获得的权限。

## Settings tab: Account and Machines

# The Account row's label and its section's title.
automations-account-title = 账户
# The line under the Account row.
automations-account-line = 自动化及其运行同步到此处。保存后，可在菜单中选择「移至账户」。
# The Machines section's title.
automations-machines-title = 计算机
# The section's line.
automations-machines-line = 触发器和运行所在的计算机。
# The row of the switch that runs the Automation on every Machine.
automations-machines-every = 所有计算机
# The line under the every-Machine switch while it is on. $machines is a list of Machine names.
automations-every-note-on = 在 { $machines } 和之后登录的计算机上运行。每台计算机独立触发。
# The line under the every-Machine switch while it is off.
automations-every-note-off = 也可仅在下方开启的计算机上运行。每台计算机独立触发。
# The line under this Machine's name.
automations-machine-this = 此计算机。
# The line under a Machine that was picked but isn't signed in to the Account any more.
automations-machine-signed-out = 已退出此账户。

## Connectors tab

# The Connectors section's title.
automations-connectors-title = 连接器
# The note under a new Automation's Connectors.
automations-connectors-unsaved-note = 保存时，连接器会随自动化一起保存。

## Runs tab

# The Run history's title.
automations-history-title = 运行记录
# The line under that title.
automations-history-line = 选择一次运行以打开其任务。删除任务后，运行记录仍保留。
# What the history says before there is a Run.
automations-history-no-runs = 暂无运行记录。选择「立即运行」以试用此自动化。
# What the history says when the daemon didn't give its Runs.
automations-history-runs-failed = 无法读取运行记录。
# The button that reads the Runs again.
automations-history-try-again = 重试
# What the history says while the Automation isn't saved.
automations-history-not-saved = 保存自动化后，此处会显示运行记录。
# A Run's state, in the tag beside its title in the Run history.
automations-run-state-running = 正在运行
automations-run-state-awaiting-approval = 等待审批
automations-run-state-awaiting-answer = 等待回答
automations-run-state-completed = 已完成
automations-run-state-failed = 失败
automations-run-state-interrupted = 已中断

# A schedule that runs every few minutes, all day. $step is the number of minutes.
automations-words-minutes = { $step ->
    [1] 每分钟
   *[other] 每 { $step } 分钟
}
# A schedule that runs every few hours. $step is the number of hours, $minute the minute past the hour, $past that minute with two digits, such as "05".
automations-words-hours = { $step ->
    [1] 每小时
   *[other] 每 { $step } 小时
} { $minute ->
    [0] 整点
   *[other] 第 { $past } 分
}
# A schedule that runs every day. $times is the time or times as the system writes them, such as "09:00 and 17:00".
automations-words-daily = 每天 { $times }
# A schedule that runs Monday to Friday. $times is such as "09:00".
automations-words-working-days = 每个工作日 { $times }
# A schedule that runs on some weekdays. $days is such as "Monday and Friday", $times such as "09:00".
automations-words-weekly = 每周 { $days } { $times }
# A schedule that runs on one day of every month. $day is the day of the month, $times such as "09:00".
automations-words-monthly = 每月 { $day } 日 { $times }
# A schedule that runs on one day of every year. $day is the day of the month, $month the month from 1 to 12, $times such as "09:00".
automations-words-yearly = 每年 { $month } 月 { $day } 日 { $times }
# A schedule with no sentence of its own. $cron is its cron expression.
automations-words-custom = 自定义时间计划：{ $cron }
# A weekday inside a sentence: "Every Monday", "Next Run Monday at 09:00". $day is the weekday, 0 for Sunday.
automations-weekday = { $day ->
    [1] 星期一
    [2] 星期二
    [3] 星期三
    [4] 星期四
    [5] 星期五
    [6] 星期六
   *[0] 星期日
}
