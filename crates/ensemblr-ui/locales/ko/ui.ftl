## The timeline: durations, counts, the work line, an answer's actions, picture placeholders and shell lines.

# A call that waits for the user's answer, beside its diamond. Keep it short.
ui-timeline-waiting-for-you = 답변 대기 중

# How long a call took, under a second: less than a tenth of a second. "s" is seconds. Keep it short.
ui-timeline-duration-under-a-tenth = 0.1초 미만

# How long a call took under ten seconds, one decimal: "0.4s". $secs is whole seconds, $tenth one digit. Keep it short.
ui-timeline-duration-tenths = { $secs }.{ $tenth }초

# How long a call took under a minute: "12s". Keep it short.
ui-timeline-duration-seconds = { $secs }초

# How long a call took under an hour: "2m 11s" (minutes, seconds). Keep it short.
ui-timeline-duration-minutes = { $minutes }분 { $secs }초

# How long a call took an hour or more: "1h 2m" (hours, minutes). Keep it short.
ui-timeline-duration-hours = { $hours }시간 { $minutes }분

# A turn's running clock under a minute: "12s". Keep it short.
ui-timeline-elapsed-seconds = { $secs }초

# A turn's running clock under an hour: "3m 05s". $secs is padded to two digits. Keep it short.
ui-timeline-elapsed-minutes = { $minutes }분 { $secs }초

# A turn's running clock of an hour or more: "1h 02m". $minutes is padded to two digits. Keep it short.
ui-timeline-elapsed-hours = { $hours }시간 { $minutes }분

# A count of tool calls in a work line: "4 tool calls".
ui-timeline-tool-calls = 도구 호출 { $count }회

# A count of a sub-agent's steps: "14 steps".
ui-timeline-steps = { $count }단계

# A diff summary's head over the changed files: "3 files changed".
ui-timeline-files-changed = 파일 { $count }개 변경

# The control under a folded file grid. With exactly two files it says both.
ui-timeline-show-all-files = { $count ->
    [2] 파일 2개 모두 보기
   *[other] 파일 { $count }개 모두 보기
}

# The chip that ends a folded diff summary's row, for the files left out: "9 more". No "+", which would read as an added-lines count. Keep it short.
ui-timeline-more-files = { $count }개 더

# The control under a file grid shown whole, which folds it again. Keep it short.
ui-timeline-show-fewer = 간단히 보기

# The tooltip of a file grid's controls once it shows whole.
ui-timeline-fold-files = 첫 행만 보기

# A settled turn's work line: "Worked for 9s · 4 tool calls". $time is a stopwatch time, $calls the tool-call count.
ui-timeline-worked = { $time } 동안 작업 · { $calls }

# What failed on the way, after the work line's headline: "1 failed". Keep it short.
ui-timeline-failed = { $count }개 실패

# What an image read's placeholder says while its picture is found.
ui-timeline-loading = 불러오는 중…

# A picture's size in pixels: "1920 × 1080".
# Same as English.
ui-timeline-pixels = { $width } × { $height }

# A thinking block's line once it is done and its length isn't known.
ui-timeline-thought = 사고 과정

# A thinking block's line once it is done: "Thought for 12s". $time is a duration.
ui-timeline-thought-for = { $time } 동안 생각함

# A sub-agent card's facts: "14 steps · 2m 11s". $steps is the step count, $time a stopwatch time.
# Same as English.
ui-timeline-sub-agent-facts = { $steps } · { $time }

# The tooltip of the Stop button on a running Subagent's row, which stops that one alone.
ui-timeline-stop-sub-agent = 이 하위 에이전트 중지

# The button on the line of a shell command that holds the turn: the command goes on beside the conversation.
ui-timeline-move-to-background = 백그라운드로 이동
# The tooltip of that button: what a press does.
ui-timeline-move-to-background-tip = 명령은 계속 실행되고 에이전트는 작업을 이어 가요.

# The task list's line: "Tasks · 3 of 7 done".
ui-timeline-tasks = 할 일 · { $all }개 중 { $done }개 완료

# A test run's line when nothing failed: "612 passed".
ui-timeline-tests-passed = { $passed }개 통과

# A test run's line when some failed: "612 passed · 2 failed".
ui-timeline-tests-passed-failed = { $passed }개 통과 · { $failed }개 실패

# A rate limit's line while it counts down: "Resets in 1:42:10". $left is the countdown clock.
ui-timeline-resets-in = { $left } 후 초기화

# What an answer cut short by a stop ends with.
ui-timeline-stopped = 완료하기 전에 중지됐어요.

# What a prompt on its way says under it.
ui-timeline-sending = 보내는 중…

# The label over a call's raw input in the plain preset. Keep it short.
ui-timeline-details = 상세 정보

# The label over an opened call's input. Keep it short.
ui-timeline-input = 입력

# The label over an opened call's output. Keep it short.
ui-timeline-output = 출력

# What a call cut to its start says under it.
ui-timeline-shown-first = 처음 2 KB만 표시해요.

# A long prompt's way to the rest. Keep it short.
ui-timeline-show-more = 더 보기

# A long prompt's way back to its start. Keep it short.
ui-timeline-show-less = 접기

# The final answer's copy button. Keep it short.
ui-timeline-copy = 복사

# The final answer's copy button once pressed. Keep it short.
ui-timeline-copied = 복사됨

# The final answer's menu row that copies it without Markdown.
ui-timeline-copy-plain = 일반 텍스트로 복사

# The tooltip of the final answer's menu of other ways to copy.
ui-timeline-more-copy = 다른 복사 옵션

# A checkpoint's action, which restores the chat to it. Keep it short.
ui-timeline-restore = 복원

# The tooltip of Restore on a diff summary's head: what the press does to the files.
ui-timeline-restore-tip = 파일을 이 턴 이전 상태로 되돌리기

# A branchable prompt's action. Keep it short.
ui-timeline-branch = 여기서 분기

# The tooltip of a prompt's branch action: what the press makes.
ui-timeline-branch-tip = 이 프롬프트까지의 채팅을 유지하는 세션 분기 만들기

# The accessible description of a prompt's branch action.
ui-timeline-branch-description = 이 프롬프트까지의 채팅을 유지하는 세션 분기를 새 탭에서 열어요

# Shown when a Session branch didn't open, before the reason.
ui-timeline-branch-failed = 여기서 분기하지 못했어요

# Asks again for a Session branch that didn't open. Keep it short.
ui-timeline-try-again = 다시 시도

# The tooltip and accessible name of a control that focuses the chat tab called $title.
ui-timeline-focus-tab = { $title } 탭으로 이동
ui-timeline-open-in-tab = 탭에서 열기
ui-timeline-open-file-in-tab = { $path }을(를) 탭에서 열기

# What a Question the user left unanswered says in an answered-questions panel.
ui-timeline-no-answer = 답변 없음

# A picture placeholder's reason when the file is gone.
ui-timeline-picture-no-file = 파일이 없어요.

# A picture placeholder's reason when the picture is past the size caps.
ui-timeline-picture-too-large = 너무 커서 미리 볼 수 없어요.

# A picture placeholder's reason when the file doesn't decode.
ui-timeline-picture-unreadable = 이미지로 읽지 못했어요.

# A picture placeholder's reason when what came back was a link, not a picture.
ui-timeline-picture-not-a-picture = 이미지 파일이 아니에요.

# A shell call's whole line while it runs: "Running git status". $target is the command's name.
ui-timeline-shell-running = { $target } 실행 중

# A shell call's whole line once done: "Ran git status". $target is the command's name.
ui-timeline-shell-ran = { $target } 실행함

# A shell call's whole line while it runs, when its command can't be summed up.
ui-timeline-shell-running-a-command = 명령 실행 중

# A shell call's whole line once done, when its command can't be summed up.
ui-timeline-shell-ran-a-command = 명령 실행함
## Timeline: how the Session's tool calls, file tiles and sub-agent cards draw.

# Hover tip on an opened image read's picture preview; says what a click does.
ui-timeline-draw-open-picture = 이미지 뷰어에서 열기

# Small label over a sub-agent card's result when the sub-agent's call was refused; also over a tool line's refused result. Keep it to one word.
ui-timeline-draw-refused = 거부됨

# Small label over a sub-agent card's result when the call succeeded. Keep it to one word.
ui-timeline-draw-result = 결과

# Small label on a tool line whose call the user stopped. Keep it to one word.
ui-timeline-draw-stopped = 중지됨

# Tooltip of the chevron button on a file card that folds the first lines of the file away.
ui-timeline-draw-hide-first-lines = 처음 몇 줄 숨기기

# Tooltip of the chevron button on a file card that unfolds the first lines of the file.
ui-timeline-draw-show-first-lines = 처음 몇 줄 보기

# Label of the quiet button on an opened Markdown file's card while the source shows; it switches to the formatted view. Keep it short.
ui-timeline-draw-formatted = 서식 적용

# Tooltip of the "Formatted" button.
ui-timeline-draw-show-formatted = 서식을 적용해 보기

# Label of the quiet button on an opened Markdown file's card while the formatted view shows; it switches to the source. Keep it short.
ui-timeline-draw-source = 원문

# Tooltip of the "Source" button.
ui-timeline-draw-show-source = 원문 보기

# Muted note under a file card's first lines, saying the card shows only the start of the file.
ui-timeline-draw-showing-start = 앞부분만 표시해요. 전체 내용을 보려면 파일을 여세요.
## Dictation: the microphone button, its status line and the speech-model download. Model picker: the composer's model chooser.

# Composer status line, before the first speech-model download. { $size } is the model's size, such as "503 MB".
ui-dictation-download-question = { $size } 음성 모델을 다운로드할까요? 모델은 이 기기에만 저장돼요.

# The speech model's name in Settings. A product name; keep it as it is.
# Same as English.
ui-dictation-model-cohere = Cohere Transcribe 2 Nano

# The line under that name: every language the model hears.
ui-dictation-model-cohere-about = 아랍어, 중국어, 네덜란드어, 영어, 프랑스어, 독일어, 그리스어, 이탈리아어, 일본어, 한국어, 폴란드어, 포르투갈어, 스페인어, 베트남어.

# The other speech model's name in Settings. "Whisper" is a product name.
# Same as English.
ui-dictation-model-whisper = Whisper base

# The line under that name.
ui-dictation-model-whisper-about = 영어만 지원해요.

# Status line while a recording is transcribed.
ui-dictation-transcribing = 텍스트로 변환 중…

# Status line while the microphone starts.
ui-dictation-starting = 마이크를 시작하는 중…

# Tooltip of the microphone button when another composer is dictating.
ui-dictation-tip-in-use = 다른 메시지 입력창에서 받아쓰기를 사용 중이에요

# Tooltip of the microphone button while recording. Enter is a key name.
ui-dictation-tip-finish = 받아쓰기 완료 (Enter)

# Tooltip of the microphone button while the microphone starts. Esc is a key name.
ui-dictation-tip-stop = 마이크 중지 (Esc)

# Tooltip of the microphone button when idle.
ui-dictation-tip-dictate = 받아쓰기

# Button in the status line that dismisses the download question; keep it short.
ui-dictation-not-now = 나중에

# Button in the status line that starts the speech-model download; keep it short.
ui-dictation-download = 다운로드

# Status line while this composer downloads the speech model.
ui-dictation-downloading = 음성 모델을 다운로드하는 중…

# Same, with progress. $progress is like "12 of 78 MB".
ui-dictation-downloading-progress = 음성 모델을 다운로드하는 중… { $progress }

# Status line while another composer downloads the speech model.
ui-dictation-downloading-elsewhere = 다른 곳에서 이미 음성 모델을 다운로드하고 있어요…

# Same, with progress. $progress is like "12 of 78 MB".
ui-dictation-downloading-elsewhere-progress = 다른 곳에서 이미 음성 모델을 다운로드하고 있어요… { $progress }

# Button that stops the speech-model download; keep it short.
ui-dictation-cancel = 취소

# Status line while recording; the elapsed time follows it.
ui-dictation-listening = 듣는 중

# Hint beside the recording time. Enter and Esc are key names.
ui-dictation-listening-keys = Enter로 완료 · Esc로 취소

# Tooltip of the button that closes a dictation error.
ui-dictation-close = 닫기

# Download progress in megabytes. $downloaded and $total are whole numbers.
ui-dictation-progress = { $total } MB 중 { $downloaded } MB

# A size in megabytes. $megabytes is a whole number.
# Same as English.
ui-dictation-size = { $megabytes } MB

# Model picker: placeholder of the search field.
ui-model-picker-search = 모델 검색

# Model picker: tooltip of the Favorites tab in the rail.
ui-model-picker-favorites = 즐겨찾기

# Model picker: heading of the thinking-levels column.
ui-model-picker-thinking = 사고 수준

# Model picker: tag on a model's default thinking level; keep it short.
ui-model-picker-default = 기본값

# Model picker: title of the empty Favorites tab.
ui-model-picker-no-favorites = 아직 즐겨찾기가 없어요

# Model picker: the line under the empty Favorites title.
ui-model-picker-no-favorites-line = 모델에 별표를 표시하면 여기에 나타나요.

# Model picker: shown in the levels column for a model without thinking levels.
ui-model-picker-no-levels = 이 모델에는 사고 수준 설정이 없어요.

# Model picker footer: the normal-speed segment; keep it short.
ui-model-picker-standard = 표준

# Model picker footer: the fast-mode segment; keep it short.
ui-model-picker-fast = 빠름

# Model picker: tooltip of an unstarred model's star.
ui-model-picker-star = 즐겨찾기에 추가

# Model picker: tooltip of a starred model's star.
ui-model-picker-unstar = 즐겨찾기에서 제거

# Model picker: a Harness tab with no models yet. $harness is the Harness name.
ui-model-picker-no-models = { $harness } 하네스가 시작되면 모델이 표시돼요

# Model picker: the list when the search matches nothing. $query is what the user typed.
ui-model-picker-no-match = '{ $query }'에 맞는 모델이 없어요
## Shared parts: Markdown chrome (charts, pictures, tables, code), command boxes, dialogs, composer frame

# Under a chart block whose JSON could not be drawn.
ui-markdown-chart-undrawn = 차트를 그리지 못했어요.

# Chart toolbar button that switches to the numbers as a table; keep it short.
ui-markdown-chart-view-data = 데이터 보기

# Tooltip of the "View data" button.
ui-markdown-chart-view-data-tip = 수치를 표로 보기

# Chart toolbar button, shown while the table is open, that goes back to the chart; keep it short.
ui-markdown-chart-view-chart = 차트 보기

# Tooltip of the "View chart" button.
ui-markdown-chart-view-chart-tip = 차트 다시 보기

# Tooltip of the chart's copy button: copies the chart's numbers.
ui-markdown-chart-copy-data = 데이터 복사

# Tooltip of the chart's copy button right after it copied.
ui-markdown-chart-copied = 복사됨

# Button on a picture placeholder that loads a picture from the web; keep it short.
ui-markdown-picture-load-image = 이미지 불러오기

# Placeholder text while a picture is on its way.
ui-markdown-picture-loading = 불러오는 중…

# Tooltip of the play button over a video preview: opens the video in the user's player.
ui-markdown-picture-play = 동영상 플레이어에서 재생

# Tooltip of a picture preview: opens the file in the user's image viewer.
ui-markdown-picture-open = 이미지 뷰어에서 열기

# Placeholder reason when the app draws no pictures from the web or files.
ui-markdown-media-not-shown = 여기에는 아직 이미지가 표시되지 않아요.

# Tooltip of a table's copy button right after it copied.
ui-markdown-table-copied = 복사됨

# Tooltip of a table's copy button: copies the table as Markdown.
ui-markdown-table-copy = 표 복사

# Label and tooltip of a code block's copy button right after it copied; keep it short.
ui-markdown-code-copied = 복사됨

# Tooltip of a code block's copy button.
ui-markdown-code-copy = 코드 복사

# Tooltip of the copy icon inside a box that holds a terminal command.
ui-commands-copy-command = 명령 복사

# Tooltip of the copy icon inside a box that holds a short code, such as a one-time sign-in code.
ui-commands-copy-code = 코드 복사

# Italic note under a warning when a question was left without an answer.
ui-parts-no-answer = 답변 없음

# Tooltip of a dialog's close button.
ui-dialog-close = 닫기

# Hint the composer frame shows while files are dragged over it.
ui-composer-drop = 놓아서 첨부

# Text of a dialog's Cancel button. Keep it short.
ui-dialog-cancel = 취소

# A Connector's setting: the agent uses it. Keep it short.
ui-setting-allowed = 허용

# A Connector's setting: every call asks first. Keep it short.
ui-setting-ask-first = 먼저 묻기

# A Connector's setting: the agent doesn't get it. Keep it short.
ui-setting-off = 끔

# The Sandboxed Access level's name. Keep it short.
ui-access-sandboxed = 샌드박스

# The Folder access Access level's name. Keep it short.
ui-access-folder-access = 폴더 접근

# The Home access Access level's name. Keep it short.
ui-access-home-access = 홈 폴더 접근

# The Full access Access level's name. Keep it short.
ui-access-full-access = 전체 접근

# The Browser control Grant's name. Keep it short.
ui-grant-browser-control = 브라우저 제어

# The Computer use Grant's name. Keep it short.
ui-grant-computer-use = 컴퓨터 사용

# A thinking level's name: Low. Keep it short.
ui-thinking-low = 낮음

# A thinking level's name: Medium. Keep it short.
ui-thinking-medium = 보통

# A thinking level's name: High. Keep it short.
ui-thinking-high = 높음

# A thinking level's name: Extra high. Keep it short.
ui-thinking-extra-high = 매우 높음

# A thinking level's name: Max. Keep it short.
ui-thinking-max = 최대

## About's trade mark row.

# The row's label in About. Keep it short.
ui-trade-mark-label = 상표

# The row's value. $number is the mark's number in the EU register, $owner its owner's name. Name the EU, and never use the ® symbol.
ui-trade-mark-notice = Ensemblr는 { $owner }의 유럽연합 등록 상표입니다(등록번호 { $number }).

# Why signing in to Claude Code failed. `claude auth login` is a command: keep it as it is.
# Its program, $program, is in none of the $directories directories searched.
ui-claude-sign-in-not-found = 디렉터리 { $directories }개에서 { $program } 프로그램을 찾지 못했어요.
# Its program, the file $program, couldn't be started. $detail is the system's own message.
ui-claude-sign-in-not-launched = { $program } 프로그램을 실행하지 못했어요: { $detail }
# It ended with an exit code, having printed $said last.
ui-claude-sign-in-exited-saying = 로그인이 완료되지 않았어요. 다시 시도하세요. (claude auth login, 종료 코드 { $code }: { $said })
# It ended with an exit code and printed nothing.
ui-claude-sign-in-exited = 로그인이 완료되지 않았어요. 다시 시도하세요. (claude auth login, 종료 코드 { $code })
# It was stopped, having printed $said last.
ui-claude-sign-in-stopped-saying = 로그인이 완료되지 않았어요. 다시 시도하세요. (claude auth login 중지됨: { $said })
# It was stopped and had printed nothing.
ui-claude-sign-in-stopped = 로그인이 완료되지 않았어요. 다시 시도하세요. (claude auth login 중지됨)
# Nobody finished in the browser in time.
ui-claude-sign-in-timed-out = { $minutes }분 안에 로그인이 완료되지 않아 기다리기를 멈췄어요.
# Ensemblr can't tell how it ended. $detail is the system's own message.
ui-claude-sign-in-lost-track = 로그인 상태를 더 이상 확인할 수 없어요: { $detail }
