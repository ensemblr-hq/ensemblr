## The Automation editor: its header, tabs, Trigger, Settings, Connectors and Run history, and the lines the sidebar shows for an Automation.

## Header and tabs

# The tag beside the Trigger line while the Trigger is armed. Keep it short.
automations-standing-listening = 監看中
# The tag while the Trigger is turned on but can't fire. Keep it short.
automations-standing-not-listening = 未監看
# The tag, and the sidebar's second line, for an Automation that is turned off.
automations-disabled = 已停用
# The editor's name field, empty.
automations-name-placeholder = 為這項自動化命名
# The Prompt tab's editor, empty.
automations-prompt-placeholder = 每次執行時，代理程式應該做什麼？
# The label of the switch that turns a saved Automation on and off.
automations-header-enabled = 已啟用
# The switch's tooltip while the Automation is on.
automations-header-enabled-tip-on = 暫停觸發條件。仍可立即執行。
# The switch's tooltip while the Automation is off.
automations-header-enabled-tip-off = 恢復依觸發條件執行
# The header's button that starts a Run at once. Keep it short.
automations-header-run-now = 立即執行
# The header's Save button. Keep it short.
automations-header-save = 儲存
# The tooltip of the header's Delete button.
automations-header-delete-tip = 刪除此自動化
# Shown in the header's line while the saved Automation has edits not yet saved.
automations-header-unsaved = 未儲存的變更
# The header's line after the Trigger, naming when the last Run was. $when is a span such as "2 h ago".
automations-header-last-run = 上次執行：{ $when }
# A part of the header's line that follows the Trigger, set off by a dot. $text is the part, such as the last Run or where Runs happen.
# Same as English.
automations-header-dotted = · { $text }

automations-header-runs-every = 在每台裝置上執行
automations-header-runs-on = 在 { $machines } 上執行
automations-run-now-asked = 已要求 { $machines } 執行。
# A tab's name. Keep it short.
automations-tab-prompt = 提示詞
# A tab's name. Keep it short.
automations-tab-settings = 設定
# A tab's name. Keep it short.
automations-tab-connectors = 連接器
# A tab's name. Keep it short.
automations-tab-runs = 執行

## Run now tooltips

# The Run now tooltip when this Machine isn't one of the ones that run the Automation. $machines is a list of Machine names.
automations-run-now-elsewhere = 在 { $machines } 上開始執行
# The Run now tooltip when the form has edits not yet saved.
automations-run-now-saved = 開始執行已儲存的版本
# The Run now tooltip.
automations-run-now-plain = 立即開始執行，無須等待觸發條件

## The header's line about the Trigger

# The header's line for a schedule: the schedule in words, then when it next runs. $words is such as "Every weekday at 09:00", $next such as "Next Run tomorrow at 09:00, in 14 h.".
automations-header-schedule = { $words }。{ $next }
# The header's line for a schedule that is still empty.
automations-header-no-schedule = 尚未設定排程。
# The header's line for a schedule the daemon can't read.
automations-header-bad-schedule = Concierge 無法讀取此排程。
# The header's line for a Watched Folder Trigger with no Folder chosen.
automations-header-no-folder = 尚未選擇要監看的資料夾。
# The header's line for a Watched Folder Trigger. $name is the Folder's name.
automations-header-next-folder = 下次執行：{ $name } 有變更時
# The header's line for a Local webhook Trigger.
automations-header-next-webhook = 下次執行：收到 Webhook 呼叫時
# The header's line for a Login or wake Trigger.
automations-header-next-login = 下次執行：登入或喚醒電腦時
# The header's line for a Terminal command Trigger. $command is the command to type.
automations-header-next-terminal = 下次執行：在終端機執行「{ $command }」時
# The header's line for a turned-off Automation. $kind is the Trigger's kind, $off the sentence saying nothing starts.
automations-header-off = { $kind }。{ $off }

## Schedules in words

# What a turned-off Automation's schedule says instead of its next Run.
automations-turned-off = 已關閉。重新開啟後才會執行。
# What a schedule that never matches again says.
automations-never-again = 此排程往後沒有符合的時間。
# The next Run of a schedule. $when is such as "tomorrow at 09:00", $span such as "in 14 h".
automations-next-run-in = 下次執行：{ $when }（{ $span }）。
# A time today. $time is such as "09:00".
automations-when-today = 今天 { $time }
# A time tomorrow. $time is such as "09:00".
automations-when-tomorrow = 明天 { $time }
# A time on a later day. $day is a weekday or a date, such as "Monday" or "1 January 2027". $time is such as "09:00".
automations-when-day = { $day } { $time }
# How far a time is from now, ahead. $count is a number of minutes.
automations-in-minutes = { $count } 分鐘後
# How far a time is from now, behind. $count is a number of minutes.
automations-minutes-ago = { $count } 分鐘前
# How far a time is from now, ahead. $count is a number of hours.
automations-in-hours = { $count } 小時後
# How far a time is from now, behind. $count is a number of hours.
automations-hours-ago = { $count } 小時前
# How far a time is from now, ahead. $count is a number of days.
automations-in-days = { $count } 天後
# How far a time is from now, behind. $count is a number of days.
automations-days-ago = { $count } 天前
# A time less than a minute ahead.
automations-in-under-a-minute = 不到一分鐘後
# A time less than a minute behind.
automations-just-now = 剛剛

## Kinds of Trigger

# A kind of Trigger, on its button and in the Run history. Keep it short.
automations-trigger-schedule = 排程
# A kind of Trigger. Keep it short.
automations-trigger-watched-folder = 監看的資料夾
# A kind of Trigger. Keep it short.
automations-trigger-local-webhook = 本機 Webhook
# A kind of Trigger. Keep it short.
automations-trigger-login-or-wake = 登入或喚醒
# A kind of Trigger. Keep it short.
automations-trigger-terminal-command = 終端機指令
# What the Run history calls a Run the user started with Run now.
automations-cause-run-now = 立即執行

## Why a form can't be saved

# The error under an empty name.
automations-error-blank-name = 輸入自動化名稱。
# The error under an empty prompt.
automations-error-blank-prompt = 輸入代理程式每次執行時要做的事。
# The error under an empty schedule.
automations-error-blank-schedule = 輸入排程。例如 0 9 * * MON 表示每週一 { $time }。
# The error under a schedule the app can't read. $why says what is wrong.
automations-error-bad-schedule = Concierge 無法讀取此排程：{ $why }。

automations-schedule-fault-blank = 內容是空白的
automations-schedule-fault-fields = 它有 { $count } 個部分，而不是分、時、日、月、星期這五個
# The error under a Watched Folder Trigger with no Folder.
automations-error-no-watched-folder = 選擇要監看的資料夾。
# The error under a watched Folder that isn't a full path.
automations-error-relative-watched-folder = 監看的資料夾需要以 / 開頭的完整路徑。
# The error under the Machines row when every Machine is switched off.
automations-error-no-machines = 請選擇至少一部執行裝置。
# A field's name inside a sentence, with its article.
automations-field-name = 名稱
# A field's name inside a sentence, with its article.
automations-field-prompt = 提示詞
# A field's name inside a sentence, with its article.
automations-field-schedule = 排程
# A field's name inside a sentence, with its article.
automations-field-watched-folder = 監看的資料夾
# A field's name inside a sentence, with its article.
automations-field-machines = 裝置
# Joins a list of field names with the last one. $rest is the earlier names joined by commas, $last the last name.
automations-join-and = { $rest } 和 { $last }
# The separator between the earlier names in a list.
automations-join-comma = {"、"}
# What the form says over its fields when Save is refused. $fields is such as "the Prompt and the Schedule".
automations-refusal = 目前無法儲存。請檢查{ $fields }。

## The sidebar's lines and the Run history's rows

# The sidebar's line for an Automation whose Trigger can't fire. Keep it short.
automations-wont-start = 不會自動執行
# The sidebar's line for an Automation in a Project. $project is the Project's name, $state the line that would show without it.
# Same as English.
automations-summary-with-project = { $project } · { $state }
# The sidebar's line for a schedule. $when is such as "in 2 h".
automations-next-run = 下次執行：{ $when }
# The sidebar's line for a Watched Folder Trigger. $name is the Folder's name.
automations-watching = 正在監看 { $name }
# What the Run history says for a Run with no title yet.
automations-untitled-run = 未命名
# What the Run history says for a Run whose Task was deleted.
automations-task-deleted = 任務已刪除
# What the question before deleting an Automation says goes with it.
automations-deletion-note = 觸發條件會一併刪除。過往執行仍會保留為任務。
# The question before deleting an Automation. $name is its name.
automations-deletion-question = 要刪除自動化「{ $name }」嗎？
# What deleting a Task adds to its question when the Task is a Run. $automation is the Automation's name.
automations-run-deletion-note = 此任務是 { $automation } 的一次執行。執行記錄會保留這次執行，但不含對話。
# The Run history's detail under a Run's title. $cause is what started it, $started when.
# Same as English.
automations-history-cause-started = { $cause } · { $started }

## Prompt tab

# The count of lines under the prompt.
automations-line-count = { $count } 行
# What the foot of the Prompt tab says while the prompt is open in the user's own editor.
automations-prompt-open-elsewhere = 在編輯器中開啟。在那裡儲存後，內容會帶回這裡。
# The button that opens the prompt in the user's Markdown app. Keep it short.
automations-prompt-open-in-editor = 在編輯器中開啟
# The tooltip of that button.
automations-prompt-open-in-editor-tip = 在 Markdown 應用程式中編輯
# The button that turns the formatted prompt into its editor. Keep it short.
automations-prompt-edit = 編輯
# The tooltip of that button.
automations-prompt-edit-tip = 編輯 Markdown
# The button that turns the editor back into the formatted prompt. Keep it short.
automations-prompt-read = 閱讀
# The tooltip of that button.
automations-prompt-read-tip = 閱讀排版後的內容

## Settings tab: Trigger

# The Trigger section's title.
automations-trigger-title = 觸發條件
# The Trigger section's line.
automations-trigger-line = 設定自動化何時自行執行。你隨時都可以立即執行。
# The note under a Login or wake Trigger.
automations-trigger-login-note = 登入或此電腦從睡眠中喚醒時，就會開始執行。
# The hint above the cron field. The text in backticks is a cron line and stays as it is.
automations-trigger-cron-hint = 依序填寫分鐘、小時、日期、月份和星期幾。`0 9 * * 1-5` 表示每個工作日 { $time }。
# The label of the schedule field.
automations-field-schedule-label = 排程
# The button that shows or hides the cron field.
automations-schedule-advanced = 進階：cron
# A day of the week on the schedule's picker. Keep it to three letters or fewer.
automations-day-mon = 週一
# A day of the week on the schedule's picker. Keep it short.
automations-day-tue = 週二
# A day of the week on the schedule's picker. Keep it short.
automations-day-wed = 週三
# A day of the week on the schedule's picker. Keep it short.
automations-day-thu = 週四
# A day of the week on the schedule's picker. Keep it short.
automations-day-fri = 週五
# A day of the week on the schedule's picker. Keep it short.
automations-day-sat = 週六
# A day of the week on the schedule's picker. Keep it short.
automations-day-sun = 週日
# The word between the days and the time on the schedule's picker, as in "Mon Tue at 09:00". Keep it short.
automations-schedule-at = 時間
# The tooltip of the hour menu.
automations-schedule-hour = 小時
# The tooltip of the minute menu.
automations-schedule-minute = 分鐘
# Shown instead of the picker when the schedule needs more than days and a time.
automations-schedule-cron-only = 這項排程需要星期和時間以外的條件。請在下方編輯 cron。
# The button that goes back to the days and time picker.
automations-schedule-simple = 改為選擇星期和時間
# The label of the watched Folder field.
automations-watched-label = 監看的資料夾
# The hint under that label.
automations-watched-hint = 此資料夾有變更時就會開始執行。
# What the field says before a Folder is chosen.
automations-watched-none = 尚未選擇資料夾
# The button that changes the watched Folder.
automations-watched-change = 變更資料夾
# The button that chooses the watched Folder.
automations-watched-choose = 選擇資料夾
# The note where the webhook's URL and secret will be, while the Automation is unsaved.
automations-webhook-unsaved = 儲存自動化以取得 Webhook 網址和密鑰。
# The label of the webhook's URL field.
# Same as English.
automations-webhook-url = URL
# The hint under that label.
automations-webhook-url-hint = 從此電腦使用 POST 呼叫。
# The label of the webhook's secret field.
automations-webhook-secret = 密鑰
# The hint under that label. The text in backticks is a header and stays as it is.
automations-webhook-secret-hint = 以 `Authorization: Bearer <secret>` 傳送密鑰。未附密鑰的呼叫會被拒絕。
# The button that replaces the webhook's secret.
automations-webhook-rotate = 建立新密鑰
# The tooltip of that button.
automations-webhook-rotate-tip = 舊密鑰會失效
# The label of the terminal command field.
automations-command-label = 指令
# The hint under that label.
automations-command-hint = 儲存自動化後，在終端機執行這個指令。
# The tooltip of the button that copies the webhook's URL.
automations-copy-url = 複製網址
# The tooltip of the button that copies the webhook's secret.
automations-copy-secret = 複製密鑰
# The tooltip of the button that copies the terminal command.
automations-copy-command = 複製指令

## Settings tab: Project, Folders, Access

# A Project's row label, and the menu's choice for no Project.
automations-where-project = 專案
# The line under that label.
automations-where-project-line = 每次執行都會使用專案的指示、記憶和資料夾。
# The Project's picker when no Project is chosen.
automations-no-project = 無專案
# The Folders row's label.
automations-where-folders = 資料夾
# The line under that label.
automations-where-folders-line = 每次執行都能存取這些資料夾和專案的資料夾。
# The button that adds a Folder.
automations-add-folder = 新增資料夾
# The section's title.
automations-where-title = 專案和資料夾
# The section's line.
automations-where-line = 每次執行所用的專案與資料夾。
# A Folder chip's tooltip line for a Folder that comes from the Project. $name is the Project's name.
automations-folder-from-project = 來自專案 { $name }
# The tooltip of the button that takes a Folder off the Automation.
automations-remove-folder-tip = 移除此資料夾
# The Access level row's label.
automations-access-level = 存取層級
# The Approval mode row's label.
automations-approval-mode = 核准模式
# The section's title.
automations-access-title = 存取
# The section's line.
automations-access-line = 設定每次執行的存取範圍，以及是否先詢問。
# The section's title.
automations-grants-title = 授權
# The section's line.
automations-grants-line = 設定每次執行可超出存取層級使用的資源。

## Settings tab: Account and Machines

# The Account row's label and its section's title.
automations-account-title = 帳號
# The line under the Account row.
automations-account-line = 自動化及其執行記錄的同步位置。儲存後可用選單中的「移至帳號」變更。
# The Machines section's title.
automations-machines-title = 裝置
# The section's line.
automations-machines-line = 選擇觸發並執行自動化的裝置。
# The row of the switch that runs the Automation on every Machine.
automations-machines-every = 所有裝置
# The line under the every-Machine switch while it is on. $machines is a list of Machine names.
automations-every-note-on = 在 { $machines } 及之後登入的裝置上執行。每部裝置各自依觸發條件執行。
# The line under the every-Machine switch while it is off.
automations-every-note-off = 也可只在下方開啟的裝置上執行。每部裝置各自依觸發條件執行。
# The line under this Machine's name.
automations-machine-this = 此裝置。
# The line under a Machine that was picked but isn't signed in to the Account any more.
automations-machine-signed-out = 已登出此帳號。

## Connectors tab

# The Connectors section's title.
automations-connectors-title = 連接器
# The note under a new Automation's Connectors.
automations-connectors-unsaved-note = 儲存時會將這些連接器套用至自動化。

## Runs tab

# The Run history's title.
automations-history-title = 執行記錄
# The line under that title.
automations-history-line = 選擇一筆記錄可開啟對應任務。即使刪除任務，記錄仍會保留在此。
# What the history says before there is a Run.
automations-history-no-runs = 尚無執行記錄。選擇「立即執行」即可試用此自動化。
# What the history says when the daemon didn't give its Runs.
automations-history-runs-failed = 無法讀取執行記錄。
# The button that reads the Runs again.
automations-history-try-again = 重試
# What the history says while the Automation isn't saved.
automations-history-not-saved = 儲存自動化後，執行記錄會顯示在這裡。
# A Run's state, in the tag beside its title in the Run history.
automations-run-state-running = 執行中
automations-run-state-awaiting-approval = 等待核准
automations-run-state-awaiting-answer = 等待回答
automations-run-state-completed = 已完成
automations-run-state-failed = 失敗
automations-run-state-interrupted = 已中斷

# A schedule that runs every few minutes, all day. $step is the number of minutes.
automations-words-minutes = { $step ->
    [1] 每分鐘
   *[other] 每 { $step } 分鐘
}
# A schedule that runs every few hours. $step is the number of hours, $minute the minute past the hour, $past that minute with two digits, such as "05".
automations-words-hours = { $step ->
    [1] 每小時
   *[other] 每 { $step } 小時
} { $minute ->
    [0] 整點
   *[other] 第 { $past } 分
}
# A schedule that runs every day. $times is the time or times as the system writes them, such as "09:00 and 17:00".
automations-words-daily = 每天 { $times }
# A schedule that runs Monday to Friday. $times is such as "09:00".
automations-words-working-days = 每個工作日 { $times }
# A schedule that runs on some weekdays. $days is such as "Monday and Friday", $times such as "09:00".
automations-words-weekly = 每週 { $days } { $times }
# A schedule that runs on one day of every month. $day is the day of the month, $times such as "09:00".
automations-words-monthly = 每月 { $day } 日 { $times }
# A schedule that runs on one day of every year. $day is the day of the month, $month the month from 1 to 12, $times such as "09:00".
automations-words-yearly = 每年 { $month } 月 { $day } 日 { $times }
# A schedule with no sentence of its own. $cron is its cron expression.
automations-words-custom = 自訂排程：{ $cron }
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
