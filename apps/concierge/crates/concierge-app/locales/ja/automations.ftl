## The Automation editor: its header, tabs, Trigger, Settings, Connectors and Run history, and the lines the sidebar shows for an Automation.

## Header and tabs

# The tag beside the Trigger line while the Trigger is armed. Keep it short.
automations-standing-listening = 待機中
# The tag while the Trigger is turned on but can't fire. Keep it short.
automations-standing-not-listening = 待機不可
# The tag, and the sidebar's second line, for an Automation that is turned off.
automations-disabled = 無効
# The editor's name field, empty.
automations-name-placeholder = オートメーション名を入力
# The Prompt tab's editor, empty.
automations-prompt-placeholder = 実行のたびに、エージェントに何をさせますか？
# The label of the switch that turns a saved Automation on and off.
automations-header-enabled = 有効
# The switch's tooltip while the Automation is on.
automations-header-enabled-tip-on = トリガーを一時停止します。「今すぐ実行」は引き続き使えます。
# The switch's tooltip while the Automation is off.
automations-header-enabled-tip-off = トリガーによる実行を再開します
# The header's button that starts a Run at once. Keep it short.
automations-header-run-now = 今すぐ実行
# The header's Save button. Keep it short.
automations-header-save = 保存
# The tooltip of the header's Delete button.
automations-header-delete-tip = このオートメーションを削除
# Shown in the header's line while the saved Automation has edits not yet saved.
automations-header-unsaved = 未保存の変更があります
# The header's line after the Trigger, naming when the last Run was. $when is a span such as "2 h ago".
automations-header-last-run = 最終実行：{ $when }
# A part of the header's line that follows the Trigger, set off by a dot. $text is the part, such as the last Run or where Runs happen.
automations-header-dotted = · { $text }

automations-header-runs-every = すべてのマシンで実行
automations-header-runs-on = { $machines }で実行
automations-run-now-asked = { $machines }に実行を依頼しました。
# A tab's name. Keep it short.
automations-tab-prompt = プロンプト
# A tab's name. Keep it short.
automations-tab-settings = 設定
# A tab's name. Keep it short.
automations-tab-connectors = コネクタ
# A tab's name. Keep it short.
automations-tab-runs = 実行履歴

## Run now tooltips

# The Run now tooltip when this Machine isn't one of the ones that run the Automation. $machines is a list of Machine names.
automations-run-now-elsewhere = { $machines } で実行を開始
# The Run now tooltip when the form has edits not yet saved.
automations-run-now-saved = 保存済みのバージョンで実行を開始
# The Run now tooltip.
automations-run-now-plain = トリガーを待たずに実行を開始

## The header's line about the Trigger

# The header's line for a schedule: the schedule in words, then when it next runs. $words is such as "Every weekday at 09:00", $next such as "Next Run tomorrow at 09:00, in 14 h.".
automations-header-schedule = { $words }。{ $next }
# The header's line for a schedule that is still empty.
automations-header-no-schedule = スケジュールはまだありません。
# The header's line for a schedule the daemon can't read.
automations-header-bad-schedule = Concierge はこのスケジュールを解釈できません。
# The header's line for a Watched Folder Trigger with no Folder chosen.
automations-header-no-folder = 監視するフォルダはまだありません。
# The header's line for a Watched Folder Trigger. $name is the Folder's name.
automations-header-next-folder = 次回の実行：{ $name } 内で何かが変更されたとき
# The header's line for a Local webhook Trigger.
automations-header-next-webhook = 次回の実行：Webhook が呼び出されたとき
# The header's line for a Login or wake Trigger.
automations-header-next-login = 次回の実行：ログインしたとき、またはコンピューターのスリープを解除したとき
# The header's line for a Terminal command Trigger. $command is the command to type.
automations-header-next-terminal = 次回の実行：ターミナルで「{ $command }」を実行したとき
# The header's line for a turned-off Automation. $kind is the Trigger's kind, $off the sentence saying nothing starts.
automations-header-off = { $kind }。{ $off }

## Schedules in words

# What a turned-off Automation's schedule says instead of its next Run.
automations-turned-off = オフのため、オンにするまで実行は開始されません。
# What a schedule that never matches again says.
automations-never-again = 今後、一致する日時はありません。
# The next Run of a schedule. $when is such as "tomorrow at 09:00", $span such as "in 14 h".
automations-next-run-in = 次回の実行：{ $when }（{ $span }）。
# A time today. $time is such as "09:00".
automations-when-today = 今日 { $time }
# A time tomorrow. $time is such as "09:00".
automations-when-tomorrow = 明日 { $time }
# A time on a later day. $day is a weekday or a date, such as "Monday" or "1 January 2027". $time is such as "09:00".
automations-when-day = { $day } { $time }
# How far a time is from now, ahead. $count is a number of minutes.
automations-in-minutes = { $count }分後
# How far a time is from now, behind. $count is a number of minutes.
automations-minutes-ago = { $count }分前
# How far a time is from now, ahead. $count is a number of hours.
automations-in-hours = { $count }時間後
# How far a time is from now, behind. $count is a number of hours.
automations-hours-ago = { $count }時間前
# How far a time is from now, ahead. $count is a number of days.
automations-in-days = { $count }日後
# How far a time is from now, behind. $count is a number of days.
automations-days-ago = { $count }日前
# A time less than a minute ahead.
automations-in-under-a-minute = 1分以内
# A time less than a minute behind.
automations-just-now = たった今

## Kinds of Trigger

# A kind of Trigger, on its button and in the Run history. Keep it short.
automations-trigger-schedule = スケジュール
# A kind of Trigger. Keep it short.
automations-trigger-watched-folder = 監視フォルダ
# A kind of Trigger. Keep it short.
automations-trigger-local-webhook = ローカル Webhook
# A kind of Trigger. Keep it short.
automations-trigger-login-or-wake = ログインまたはスリープ解除
# A kind of Trigger. Keep it short.
automations-trigger-terminal-command = ターミナルコマンド
# What the Run history calls a Run the user started with Run now.
automations-cause-run-now = 今すぐ実行

## Why a form can't be saved

# The error under an empty name.
automations-error-blank-name = オートメーションに名前を付けてください。
# The error under an empty prompt.
automations-error-blank-prompt = 実行のたびにエージェントに何をさせるかを書いてください。
# The error under an empty schedule.
automations-error-blank-schedule = スケジュールを入力してください。例：毎週月曜 { $time } は 0 9 * * MON です。
# The error under a schedule the app can't read. $why says what is wrong.
automations-error-bad-schedule = Concierge はこのスケジュールを解釈できません：{ $why }。

automations-schedule-fault-blank = 空欄です
automations-schedule-fault-fields = 項目が{ $count }個あり、分・時・日・月・曜日の5個になっていません
# The error under a Watched Folder Trigger with no Folder.
automations-error-no-watched-folder = 監視するフォルダを選択してください。
# The error under a watched Folder that isn't a full path.
automations-error-relative-watched-folder = 監視フォルダには、/ で始まるフルパスが必要です。
# The error under the Machines row when every Machine is switched off.
automations-error-no-machines = 実行するマシンを 1 台以上選択してください。
# A field's name inside a sentence, with its article.
automations-field-name = 名前
# A field's name inside a sentence, with its article.
automations-field-prompt = プロンプト
# A field's name inside a sentence, with its article.
automations-field-schedule = スケジュール
# A field's name inside a sentence, with its article.
automations-field-watched-folder = 監視フォルダ
# A field's name inside a sentence, with its article.
automations-field-machines = マシン
# Joins a list of field names with the last one. $rest is the earlier names joined by commas, $last the last name.
automations-join-and = { $rest }と{ $last }
# The separator between the earlier names in a list.
automations-join-comma = {"、"}
# What the form says over its fields when Save is refused. $fields is such as "the Prompt and the Schedule".
automations-refusal = まだ保存できません。{ $fields }を確認してください。

## The sidebar's lines and the Run history's rows

# The sidebar's line for an Automation whose Trigger can't fire. Keep it short.
automations-wont-start = 自動では開始しません
# The sidebar's line for an Automation in a Project. $project is the Project's name, $state the line that would show without it.
automations-summary-with-project = { $project } · { $state }
# The sidebar's line for a schedule. $when is such as "in 2 h".
automations-next-run = 次回の実行：{ $when }
# The sidebar's line for a Watched Folder Trigger. $name is the Folder's name.
automations-watching = { $name } を監視中
# What the Run history says for a Run with no title yet.
automations-untitled-run = 無題
# What the Run history says for a Run whose Task was deleted.
automations-task-deleted = タスク削除済み
# What the question before deleting an Automation says goes with it.
automations-deletion-note = トリガーも一緒に削除されます。実行履歴は、タスクとして残ります。
# The question before deleting an Automation. $name is its name.
automations-deletion-question = オートメーション「{ $name }」を削除しますか？
# What deleting a Task adds to its question when the Task is a Run. $automation is the Automation's name.
automations-run-deletion-note = このタスクは { $automation } の実行です。実行履歴には、会話を除いて実行の記録が残ります。
# The Run history's detail under a Run's title. $cause is what started it, $started when.
automations-history-cause-started = { $cause } · { $started }

## Prompt tab

# The count of lines under the prompt.
automations-line-count = { $count ->
   *[other] { $count }行
}
# What the foot of the Prompt tab says while the prompt is open in the user's own editor.
automations-prompt-open-elsewhere = エディタで開いています。そこで保存すると、ここに反映されます。
# The button that opens the prompt in the user's Markdown app. Keep it short.
automations-prompt-open-in-editor = エディタで開く
# The tooltip of that button.
automations-prompt-open-in-editor-tip = Markdown アプリで編集
# The button that turns the formatted prompt into its editor. Keep it short.
automations-prompt-edit = 編集
# The tooltip of that button.
automations-prompt-edit-tip = Markdown を編集
# The button that turns the editor back into the formatted prompt. Keep it short.
automations-prompt-read = プレビュー
# The tooltip of that button.
automations-prompt-read-tip = 整形して表示

## Settings tab: Trigger

# The Trigger section's title.
automations-trigger-title = トリガー
# The Trigger section's line.
automations-trigger-line = このオートメーションが自動で実行されるタイミングです。「今すぐ実行」はいつでも使えます。
# The note under a Login or wake Trigger.
automations-trigger-login-note = ログインしたとき、およびこのコンピューターがスリープから復帰したときに、実行が開始されます。
# The hint above the cron field. The text in backticks is a cron line and stays as it is.
automations-trigger-cron-hint = 分、時、日、月、曜日の順に指定します。`0 9 * * 1-5` は、平日の { $time } です。
# The label of the schedule field.
automations-field-schedule-label = スケジュール
# The button that shows or hides the cron field.
automations-schedule-advanced = 詳細設定：cron
# A day of the week on the schedule's picker. Keep it to three letters or fewer.
automations-day-mon = 月
# A day of the week on the schedule's picker. Keep it short.
automations-day-tue = 火
# A day of the week on the schedule's picker. Keep it short.
automations-day-wed = 水
# A day of the week on the schedule's picker. Keep it short.
automations-day-thu = 木
# A day of the week on the schedule's picker. Keep it short.
automations-day-fri = 金
# A day of the week on the schedule's picker. Keep it short.
automations-day-sat = 土
# A day of the week on the schedule's picker. Keep it short.
automations-day-sun = 日
# The word between the days and the time on the schedule's picker, as in "Mon Tue at 09:00". Keep it short.
automations-schedule-at = ·
# The tooltip of the hour menu.
automations-schedule-hour = 時
# The tooltip of the minute menu.
automations-schedule-minute = 分
# Shown instead of the picker when the schedule needs more than days and a time.
automations-schedule-cron-only = 曜日と時刻だけでは表せないため、下の cron で編集してください。
# The button that goes back to the days and time picker.
automations-schedule-simple = 代わりに曜日と時刻を選ぶ
# The label of the watched Folder field.
automations-watched-label = 監視フォルダ
# The hint under that label.
automations-watched-hint = このフォルダ内で何かが変更されると、実行が開始されます。
# What the field says before a Folder is chosen.
automations-watched-none = フォルダが選択されていません
# The button that changes the watched Folder.
automations-watched-change = フォルダを変更
# The button that chooses the watched Folder.
automations-watched-choose = フォルダを選択
# The note where the webhook's URL and secret will be, while the Automation is unsaved.
automations-webhook-unsaved = オートメーションを保存すると、Webhook の URL とシークレットが表示されます。
# The label of the webhook's URL field.
# Same as English.
automations-webhook-url = URL
# The hint under that label.
automations-webhook-url-hint = このコンピューターから POST で呼び出します。
# The label of the webhook's secret field.
automations-webhook-secret = シークレット
# The hint under that label. The text in backticks is a header and stays as it is.
automations-webhook-secret-hint = `Authorization: Bearer <secret>` として送信してください。これがない呼び出しは拒否されます。
# The button that replaces the webhook's secret.
automations-webhook-rotate = 新しいシークレットを作成
# The tooltip of that button.
automations-webhook-rotate-tip = 古いシークレットは使えなくなります
# The label of the terminal command field.
automations-command-label = コマンド
# The hint under that label.
automations-command-hint = オートメーションを保存してから、ターミナルで実行してください。
# The tooltip of the button that copies the webhook's URL.
automations-copy-url = URL をコピー
# The tooltip of the button that copies the webhook's secret.
automations-copy-secret = シークレットをコピー
# The tooltip of the button that copies the terminal command.
automations-copy-command = コマンドをコピー

## Settings tab: Project, Folders, Access

# A Project's row label, and the menu's choice for no Project.
automations-where-project = プロジェクト
# The line under that label.
automations-where-project-line = 指示、メモリ、フォルダは、毎回の実行で使われます。
# The Project's picker when no Project is chosen.
automations-no-project = プロジェクトなし
# The Folders row's label.
automations-where-folders = フォルダ
# The line under that label.
automations-where-folders-line = 各実行には、プロジェクトのフォルダに加えて、これらが渡されます。
# The button that adds a Folder.
automations-add-folder = フォルダを追加
# The section's title.
automations-where-title = プロジェクトとフォルダ
# The section's line.
automations-where-line = 各実行が作業する対象です。
# A Folder chip's tooltip line for a Folder that comes from the Project. $name is the Project's name.
automations-folder-from-project = プロジェクト { $name } から
# The tooltip of the button that takes a Folder off the Automation.
automations-remove-folder-tip = このフォルダを外す
# The Access level row's label.
automations-access-level = アクセスレベル
# The Approval mode row's label.
automations-approval-mode = 承認モード
# The section's title.
automations-access-title = アクセス
# The section's line.
automations-access-line = 各実行がアクセスできる範囲と、先に確認するかどうかです。
# The section's title.
automations-grants-title = 許可
# The section's line.
automations-grants-line = 各実行が、アクセスレベルを超えて使える範囲です。

## Settings tab: Account and Machines

# The Account row's label and its section's title.
automations-account-title = アカウント
# The line under the Account row.
automations-account-line = 実行履歴とともに同期される先です。保存後は、メニューの「アカウントへ移動」で変更できます。
# The Machines section's title.
automations-machines-title = マシン
# The section's line.
automations-machines-line = トリガーが作動し、各実行が行われる場所です。
# The row of the switch that runs the Automation on every Machine.
automations-machines-every = すべてのマシン
# The line under the every-Machine switch while it is on. $machines is a list of Machine names.
automations-every-note-on = { $machines }、および今後サインインするすべてのマシンで実行されます。トリガーは各マシンが個別に作動させます。
# The line under the every-Machine switch while it is off.
automations-every-note-off = または、下でオンにしたマシンだけで実行されます。トリガーは各マシンが個別に作動させます。
# The line under this Machine's name.
automations-machine-this = このマシンです。
# The line under a Machine that was picked but isn't signed in to the Account any more.
automations-machine-signed-out = このアカウントには、もうサインインしていません。

## Connectors tab

# The Connectors section's title.
automations-connectors-title = コネクタ
# The note under a new Automation's Connectors.
automations-connectors-unsaved-note = 保存すると、これらの設定がオートメーションに含まれます。

## Runs tab

# The Run history's title.
automations-history-title = 実行履歴
# The line under that title.
automations-history-line = 実行を選ぶと、そのタスクが開きます。タスクを削除しても、実行はここに残ります。
# What the history says before there is a Run.
automations-history-no-runs = 実行はまだありません。「今すぐ実行」でオートメーションを試せます。
# What the history says when the daemon didn't give its Runs.
automations-history-runs-failed = 実行履歴を読み込めませんでした。
# The button that reads the Runs again.
automations-history-try-again = 再試行
# What the history says while the Automation isn't saved.
automations-history-not-saved = オートメーションを保存すると、実行がここに表示されます。
# A Run's state, in the tag beside its title in the Run history.
automations-run-state-running = 実行中
automations-run-state-awaiting-approval = 承認待ち
automations-run-state-awaiting-answer = 回答待ち
automations-run-state-completed = 完了
automations-run-state-failed = 失敗
automations-run-state-interrupted = 中断

# A schedule that runs every few minutes, all day. $step is the number of minutes.
automations-words-minutes = { $step ->
    [1] 毎分
   *[other] { $step }分ごと
}
# A schedule that runs every few hours. $step is the number of hours, $minute the minute past the hour, $past that minute with two digits, such as "05".
automations-words-hours = { $step ->
    [1] 毎時
   *[other] { $step }時間ごと
} { $minute ->
    [0] 0分
   *[other] { $past }分
}
# A schedule that runs every day. $times is the time or times as the system writes them, such as "09:00 and 17:00".
automations-words-daily = 毎日 { $times }
# A schedule that runs Monday to Friday. $times is such as "09:00".
automations-words-working-days = 平日 { $times }
# A schedule that runs on some weekdays. $days is such as "Monday and Friday", $times such as "09:00".
automations-words-weekly = 毎週 { $days } { $times }
# A schedule that runs on one day of every month. $day is the day of the month, $times such as "09:00".
automations-words-monthly = 毎月{ $day }日 { $times }
# A schedule that runs on one day of every year. $day is the day of the month, $month the month from 1 to 12, $times such as "09:00".
automations-words-yearly = 毎年{ $month }月{ $day }日 { $times }
# A schedule with no sentence of its own. $cron is its cron expression.
automations-words-custom = カスタムスケジュール：{ $cron }
# A weekday inside a sentence: "Every Monday", "Next Run Monday at 09:00". $day is the weekday, 0 for Sunday.
automations-weekday = { $day ->
    [1] 月曜日
    [2] 火曜日
    [3] 水曜日
    [4] 木曜日
    [5] 金曜日
    [6] 土曜日
   *[0] 日曜日
}
