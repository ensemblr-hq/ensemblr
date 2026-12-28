## The Automation editor: its header, tabs, Trigger, Settings, Connectors and Run history, and the lines the sidebar shows for an Automation.

## Header and tabs

# The tag beside the Trigger line while the Trigger is armed. Keep it short.
automations-standing-listening = 트리거 대기 중
# The tag while the Trigger is turned on but can't fire. Keep it short.
automations-standing-not-listening = 트리거 대기 안 함
# The tag, and the sidebar's second line, for an Automation that is turned off.
automations-disabled = 꺼짐
# The editor's name field, empty.
automations-name-placeholder = 자동화 이름
# The Prompt tab's editor, empty.
automations-prompt-placeholder = 실행할 때마다 에이전트가 무엇을 해야 하나요?
# The label of the switch that turns a saved Automation on and off.
automations-header-enabled = 켜짐
# The switch's tooltip while the Automation is on.
automations-header-enabled-tip-on = 트리거를 일시 중지해요. 지금 실행은 계속 사용할 수 있어요.
# The switch's tooltip while the Automation is off.
automations-header-enabled-tip-off = 트리거가 다시 실행을 시작하도록 허용
# The header's button that starts a Run at once. Keep it short.
automations-header-run-now = 지금 실행
# The header's Save button. Keep it short.
automations-header-save = 저장
# The tooltip of the header's Delete button.
automations-header-delete-tip = 이 자동화 삭제
# Shown in the header's line while the saved Automation has edits not yet saved.
automations-header-unsaved = 저장하지 않은 변경 사항
# The header's line after the Trigger, naming when the last Run was. $when is a span such as "2 h ago".
automations-header-last-run = 마지막 실행 { $when }
# A part of the header's line that follows the Trigger, set off by a dot. $text is the part, such as the last Run or where Runs happen.
# Same as English.
automations-header-dotted = · { $text }

automations-header-runs-every = 모든 기기에서 실행
automations-header-runs-on = { $machines }에서 실행
automations-run-now-asked = { $machines }에 실행을 요청했습니다.
# A tab's name. Keep it short.
automations-tab-prompt = 프롬프트
# A tab's name. Keep it short.
automations-tab-settings = 설정
# A tab's name. Keep it short.
automations-tab-connectors = 커넥터
# A tab's name. Keep it short.
automations-tab-runs = 실행

## Run now tooltips

# The Run now tooltip when this Machine isn't one of the ones that run the Automation. $machines is a list of Machine names.
automations-run-now-elsewhere = { $machines }에서 실행 시작
# The Run now tooltip when the form has edits not yet saved.
automations-run-now-saved = 저장된 버전으로 실행 시작
# The Run now tooltip.
automations-run-now-plain = 트리거를 기다리지 않고 실행 시작

## The header's line about the Trigger

# The header's line for a schedule: the schedule in words, then when it next runs. $words is such as "Every weekday at 09:00", $next such as "Next Run tomorrow at 09:00, in 14 h.".
# Same as English.
automations-header-schedule = { $words }. { $next }
# The header's line for a schedule that is still empty.
automations-header-no-schedule = 아직 일정이 없어요.
# The header's line for a schedule the daemon can't read.
automations-header-bad-schedule = Concierge에서 이 일정을 읽을 수 없어요.
# The header's line for a Watched Folder Trigger with no Folder chosen.
automations-header-no-folder = 아직 감시할 폴더가 없어요.
# The header's line for a Watched Folder Trigger. $name is the Folder's name.
automations-header-next-folder = 다음 실행은 { $name } 폴더의 내용이 바뀔 때 시작돼요
# The header's line for a Local webhook Trigger.
automations-header-next-webhook = 다음 실행은 웹훅이 호출될 때 시작돼요
# The header's line for a Login or wake Trigger.
automations-header-next-login = 다음 실행은 로그인하거나 컴퓨터가 절전 모드에서 깨어날 때 시작돼요
# The header's line for a Terminal command Trigger. $command is the command to type.
automations-header-next-terminal = 다음 실행은 터미널에서 '{ $command }' 명령을 실행할 때 시작돼요
# The header's line for a turned-off Automation. $kind is the Trigger's kind, $off the sentence saying nothing starts.
# Same as English.
automations-header-off = { $kind }. { $off }

## Schedules in words

# What a turned-off Automation's schedule says instead of its next Run.
automations-turned-off = 꺼져 있어요. 다시 켤 때까지 실행이 시작되지 않아요.
# What a schedule that never matches again says.
automations-never-again = 이후에 일정과 일치하는 시각이 없어요.
# The next Run of a schedule. $when is such as "tomorrow at 09:00", $span such as "in 14 h".
automations-next-run-in = 다음 실행 { $when } ({ $span }).
# A time today. $time is such as "09:00".
automations-when-today = 오늘 { $time }
# A time tomorrow. $time is such as "09:00".
automations-when-tomorrow = 내일 { $time }
# A time on a later day. $day is a weekday or a date, such as "Monday" or "1 January 2027". $time is such as "09:00".
automations-when-day = { $day } { $time }
# How far a time is from now, ahead. $count is a number of minutes.
automations-in-minutes = { $count }분 후
# How far a time is from now, behind. $count is a number of minutes.
automations-minutes-ago = { $count }분 전
# How far a time is from now, ahead. $count is a number of hours.
automations-in-hours = { $count }시간 후
# How far a time is from now, behind. $count is a number of hours.
automations-hours-ago = { $count }시간 전
# How far a time is from now, ahead. $count is a number of days.
automations-in-days = { $count }일 후
# How far a time is from now, behind. $count is a number of days.
automations-days-ago = { $count }일 전
# A time less than a minute ahead.
automations-in-under-a-minute = 1분 이내
# A time less than a minute behind.
automations-just-now = 방금

## Kinds of Trigger

# A kind of Trigger, on its button and in the Run history. Keep it short.
automations-trigger-schedule = 일정
# A kind of Trigger. Keep it short.
automations-trigger-watched-folder = 감시 폴더
# A kind of Trigger. Keep it short.
automations-trigger-local-webhook = 로컬 웹훅
# A kind of Trigger. Keep it short.
automations-trigger-login-or-wake = 로그인 또는 절전 해제
# A kind of Trigger. Keep it short.
automations-trigger-terminal-command = 터미널 명령
# What the Run history calls a Run the user started with Run now.
automations-cause-run-now = 지금 실행

## Why a form can't be saved

# The error under an empty name.
automations-error-blank-name = 자동화 이름을 입력하세요.
# The error under an empty prompt.
automations-error-blank-prompt = 실행할 때마다 에이전트가 할 일을 적어 주세요.
# The error under an empty schedule.
automations-error-blank-schedule = 일정을 입력하세요. 매주 월요일 { $time }은 0 9 * * MON으로 설정해요.
# The error under a schedule the app can't read. $why says what is wrong.
automations-error-bad-schedule = Concierge에서 이 일정을 읽을 수 없어요 ({ $why }).

automations-schedule-fault-blank = 비어 있습니다
automations-schedule-fault-fields = 항목이 { $count }개이며, 분, 시, 일, 월, 요일의 5개가 아닙니다
# The error under a Watched Folder Trigger with no Folder.
automations-error-no-watched-folder = 감시할 폴더를 선택하세요.
# The error under a watched Folder that isn't a full path.
automations-error-relative-watched-folder = 감시 폴더의 경로는 /로 시작하는 전체 경로여야 해요.
# The error under the Machines row when every Machine is switched off.
automations-error-no-machines = 실행할 기기를 1대 이상 선택하세요.
# A field's name inside a sentence, with its article.
automations-field-name = 이름
# A field's name inside a sentence, with its article.
automations-field-prompt = 프롬프트
# A field's name inside a sentence, with its article.
automations-field-schedule = 일정
# A field's name inside a sentence, with its article.
automations-field-watched-folder = 감시 폴더
# A field's name inside a sentence, with its article.
automations-field-machines = 기기
# Joins a list of field names with the last one. $rest is the earlier names joined by commas, $last the last name.
automations-join-and = { $rest } 및 { $last }
# The separator between the earlier names in a list.
# Same as English.
automations-join-comma = {", "}
# What the form says over its fields when Save is refused. $fields is such as "the Prompt and the Schedule".
automations-refusal = 아직 저장할 수 없어요. { $fields } 항목을 확인하세요.

## The sidebar's lines and the Run history's rows

# The sidebar's line for an Automation whose Trigger can't fire. Keep it short.
automations-wont-start = 자동으로 시작하지 않음
# The sidebar's line for an Automation in a Project. $project is the Project's name, $state the line that would show without it.
# Same as English.
automations-summary-with-project = { $project } · { $state }
# The sidebar's line for a schedule. $when is such as "in 2 h".
automations-next-run = 다음 실행 { $when }
# The sidebar's line for a Watched Folder Trigger. $name is the Folder's name.
automations-watching = { $name } 폴더 감시 중
# What the Run history says for a Run with no title yet.
automations-untitled-run = 제목 없음
# What the Run history says for a Run whose Task was deleted.
automations-task-deleted = 작업 삭제됨
# What the question before deleting an Automation says goes with it.
automations-deletion-note = 트리거도 삭제돼요. 실행 기록은 작업으로 남아요.
# The question before deleting an Automation. $name is its name.
automations-deletion-question = '{ $name }' 자동화를 삭제할까요?
# What deleting a Task adds to its question when the Task is a Run. $automation is the Automation's name.
automations-run-deletion-note = 이 작업은 { $automation } 자동화에서 실행됐어요. 실행 기록은 남고 대화 내용은 삭제돼요.
# The Run history's detail under a Run's title. $cause is what started it, $started when.
# Same as English.
automations-history-cause-started = { $cause } · { $started }

## Prompt tab

# The count of lines under the prompt.
automations-line-count = { $count }줄
# What the foot of the Prompt tab says while the prompt is open in the user's own editor.
automations-prompt-open-elsewhere = 편집기에서 여세요. 편집기에서 저장하면 여기에 반영돼요.
# The button that opens the prompt in the user's Markdown app. Keep it short.
automations-prompt-open-in-editor = 편집기에서 열기
# The tooltip of that button.
automations-prompt-open-in-editor-tip = Markdown 앱에서 편집
# The button that turns the formatted prompt into its editor. Keep it short.
automations-prompt-edit = 편집
# The tooltip of that button.
automations-prompt-edit-tip = Markdown 원문 편집
# The button that turns the editor back into the formatted prompt. Keep it short.
automations-prompt-read = 읽기
# The tooltip of that button.
automations-prompt-read-tip = 서식을 적용한 상태로 읽기

## Settings tab: Trigger

# The Trigger section's title.
automations-trigger-title = 트리거
# The Trigger section's line.
automations-trigger-line = 자동화가 스스로 실행되는 조건이에요. 지금 실행은 언제든 사용할 수 있어요.
# The note under a Login or wake Trigger.
automations-trigger-login-note = 로그인하거나 이 컴퓨터가 절전 모드에서 깨어나면 실행을 시작해요.
# The hint above the cron field. The text in backticks is a cron line and stays as it is.
automations-trigger-cron-hint = 분, 시, 일, 월, 요일 순서예요. `0 9 * * 1-5`는 평일마다 { $time }에 실행해요.
# The label of the schedule field.
automations-field-schedule-label = 일정
# The button that shows or hides the cron field.
automations-schedule-advanced = 고급 설정 (cron)
# A day of the week on the schedule's picker. Keep it to three letters or fewer.
automations-day-mon = 월
# A day of the week on the schedule's picker. Keep it short.
automations-day-tue = 화
# A day of the week on the schedule's picker. Keep it short.
automations-day-wed = 수
# A day of the week on the schedule's picker. Keep it short.
automations-day-thu = 목
# A day of the week on the schedule's picker. Keep it short.
automations-day-fri = 금
# A day of the week on the schedule's picker. Keep it short.
automations-day-sat = 토
# A day of the week on the schedule's picker. Keep it short.
automations-day-sun = 일
# The word between the days and the time on the schedule's picker, as in "Mon Tue at 09:00". Keep it short.
automations-schedule-at = 시각
# The tooltip of the hour menu.
automations-schedule-hour = 시
# The tooltip of the minute menu.
automations-schedule-minute = 분
# Shown instead of the picker when the schedule needs more than days and a time.
automations-schedule-cron-only = 아래에서 cron 형식으로 일정을 편집하세요. 이 일정은 요일과 시각만으로 설정할 수 없어요.
# The button that goes back to the days and time picker.
automations-schedule-simple = 요일과 시각으로 설정
# The label of the watched Folder field.
automations-watched-label = 감시 폴더
# The hint under that label.
automations-watched-hint = 이 폴더의 내용이 바뀌면 실행을 시작해요.
# What the field says before a Folder is chosen.
automations-watched-none = 선택한 폴더 없음
# The button that changes the watched Folder.
automations-watched-change = 폴더 변경
# The button that chooses the watched Folder.
automations-watched-choose = 폴더 선택
# The note where the webhook's URL and secret will be, while the Automation is unsaved.
automations-webhook-unsaved = 자동화를 저장하면 웹훅 URL과 시크릿이 생성돼요.
# The label of the webhook's URL field.
# Same as English.
automations-webhook-url = URL
# The hint under that label.
automations-webhook-url-hint = 이 컴퓨터에서 POST로 호출하세요.
# The label of the webhook's secret field.
automations-webhook-secret = 시크릿
# The hint under that label. The text in backticks is a header and stays as it is.
automations-webhook-secret-hint = `Authorization: Bearer <secret>` 형식으로 보내세요. 시크릿이 없는 호출은 거부돼요.
# The button that replaces the webhook's secret.
automations-webhook-rotate = 새 시크릿 만들기
# The tooltip of that button.
automations-webhook-rotate-tip = 기존 시크릿은 더 이상 사용할 수 없어요
# The label of the terminal command field.
automations-command-label = 명령
# The hint under that label.
automations-command-hint = 자동화를 저장한 후 터미널에서 실행하세요.
# The tooltip of the button that copies the webhook's URL.
automations-copy-url = URL 복사
# The tooltip of the button that copies the webhook's secret.
automations-copy-secret = 시크릿 복사
# The tooltip of the button that copies the terminal command.
automations-copy-command = 명령 복사

## Settings tab: Project, Folders, Access

# A Project's row label, and the menu's choice for no Project.
automations-where-project = 프로젝트
# The line under that label.
automations-where-project-line = 실행할 때마다 프로젝트의 지침, 메모리, 폴더를 사용해요.
# The Project's picker when no Project is chosen.
automations-no-project = 프로젝트 없음
# The Folders row's label.
automations-where-folders = 폴더
# The line under that label.
automations-where-folders-line = 실행할 때마다 프로젝트의 폴더에 더해 이 폴더도 사용해요.
# The button that adds a Folder.
automations-add-folder = 폴더 추가
# The section's title.
automations-where-title = 프로젝트 및 폴더
# The section's line.
automations-where-line = 실행할 때마다 사용할 프로젝트와 폴더예요.
# A Folder chip's tooltip line for a Folder that comes from the Project. $name is the Project's name.
automations-folder-from-project = { $name } 프로젝트에서 가져옴
# The tooltip of the button that takes a Folder off the Automation.
automations-remove-folder-tip = 이 폴더 제외
# The Access level row's label.
automations-access-level = 접근 수준
# The Approval mode row's label.
automations-approval-mode = 승인 모드
# The section's title.
automations-access-title = 접근
# The section's line.
automations-access-line = 실행 중 접근할 수 있는 범위와 먼저 물어볼지를 정해요.
# The section's title.
automations-grants-title = 추가 권한
# The section's line.
automations-grants-line = 각 실행에서 접근 수준을 넘어 사용할 수 있는 권한이에요.

## Settings tab: Account and Machines

# The Account row's label and its section's title.
automations-account-title = 계정
# The line under the Account row.
automations-account-line = 자동화와 실행을 동기화할 계정이에요. 저장한 뒤 메뉴에서 계정으로 이동을 선택해 바꿀 수 있어요.
# The Machines section's title.
automations-machines-title = 기기
# The section's line.
automations-machines-line = 트리거가 작동하고 실행되는 기기예요.
# The row of the switch that runs the Automation on every Machine.
automations-machines-every = 모든 기기
# The line under the every-Machine switch while it is on. $machines is a list of Machine names.
automations-every-note-on = { $machines } 및 나중에 로그인하는 기기에서 실행돼요. 각 기기에서 트리거가 독립적으로 작동해요.
# The line under the every-Machine switch while it is off.
automations-every-note-off = 아래에서 켠 기기에서만 실행돼요. 각 기기에서 트리거가 독립적으로 작동해요.
# The line under this Machine's name.
automations-machine-this = 이 기기예요.
# The line under a Machine that was picked but isn't signed in to the Account any more.
automations-machine-signed-out = 이 계정에서 로그아웃됐어요.

## Connectors tab

# The Connectors section's title.
automations-connectors-title = 커넥터
# The note under a new Automation's Connectors.
automations-connectors-unsaved-note = 자동화를 저장할 때 이 설정도 함께 저장돼요.

## Runs tab

# The Run history's title.
automations-history-title = 실행 기록
# The line under that title.
automations-history-line = 실행을 선택하면 해당 작업이 열려요. 작업을 삭제해도 실행 기록은 남아요.
# What the history says before there is a Run.
automations-history-no-runs = 아직 실행 기록이 없어요. 지금 실행을 선택해 자동화를 실행하세요.
# What the history says when the daemon didn't give its Runs.
automations-history-runs-failed = 실행 기록을 읽지 못했어요.
# The button that reads the Runs again.
automations-history-try-again = 다시 시도
# What the history says while the Automation isn't saved.
automations-history-not-saved = 자동화를 저장하면 실행 기록이 여기에 표시돼요.
# A Run's state, in the tag beside its title in the Run history.
automations-run-state-running = 실행 중
automations-run-state-awaiting-approval = 승인 대기 중
automations-run-state-awaiting-answer = 답변 대기 중
automations-run-state-completed = 완료
automations-run-state-failed = 실패
automations-run-state-interrupted = 중단됨

# A schedule that runs every few minutes, all day. $step is the number of minutes.
automations-words-minutes = { $step ->
    [1] 매분
   *[other] { $step }분마다
}
# A schedule that runs every few hours. $step is the number of hours, $minute the minute past the hour, $past that minute with two digits, such as "05".
automations-words-hours = { $step ->
    [1] 매시간
   *[other] { $step }시간마다
} { $minute ->
    [0] 정각
   *[other] { $past }분
}
# A schedule that runs every day. $times is the time or times as the system writes them, such as "09:00 and 17:00".
automations-words-daily = 매일 { $times }
# A schedule that runs Monday to Friday. $times is such as "09:00".
automations-words-working-days = 평일마다 { $times }
# A schedule that runs on some weekdays. $days is such as "Monday and Friday", $times such as "09:00".
automations-words-weekly = 매주 { $days } { $times }
# A schedule that runs on one day of every month. $day is the day of the month, $times such as "09:00".
automations-words-monthly = 매월 { $day }일 { $times }
# A schedule that runs on one day of every year. $day is the day of the month, $month the month from 1 to 12, $times such as "09:00".
automations-words-yearly = 매년 { $month }월 { $day }일 { $times }
# A schedule with no sentence of its own. $cron is its cron expression.
automations-words-custom = 사용자 지정 일정: { $cron }
# A weekday inside a sentence: "Every Monday", "Next Run Monday at 09:00". $day is the weekday, 0 for Sunday.
automations-weekday = { $day ->
    [1] 월요일
    [2] 화요일
    [3] 수요일
    [4] 목요일
    [5] 금요일
    [6] 토요일
   *[0] 일요일
}
