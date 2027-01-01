## A Task's timeline: its status words, tool lines, Subagents, outputs and the Task view's header and controls.

# What a Subagent's card says when Claude gave it no description.
timeline-subagent-undescribed = 하위 에이전트
# How many Subagents are running, in words.
timeline-subagents-running = 하위 에이전트 { $count }개 실행 중

# The line under a file's name: what the Task did to it.
timeline-file-created = 생성됨
# The line under a file's name: what the Task did to it.
timeline-file-changed = 변경됨
# The line under a file's name when the file isn't there any more.
timeline-file-missing = 없음

# The heading of the Work files section. $count is how many files there are.
timeline-work-files-heading = 작업용 파일 ({ $count }개)

## The screen of a deleted Task.

# What the screen of a deleted Task says.
timeline-task-deleted = 이 작업은 삭제됐어요
# The button on that screen, which closes the Task; keep it short.
timeline-deleted-back = 뒤로

## The Outputs panel and its toggle.

# The tooltip of the header icon that shows the Outputs panel.
timeline-outputs-show = 결과 파일 보기
# The tooltip of the header icon that hides the Outputs panel.
timeline-outputs-hide = 결과 파일 숨기기
# The header icon's label while the panel is hidden. $count is how many Outputs there are.
timeline-outputs-toggle-count = 결과 파일 { $count }개
# The tooltip of an Output that lives on another Machine. $machine is its name, $path the file's path there.
timeline-output-on-machine-path = { $machine } 기기의 { $path }
# The line under the name of an Output that lives on another Machine. $machine is its name.
timeline-output-on-machine = { $machine } 기기에 있음

## The Task view's timeline lines.

# The label of a printed command's output when the command has no name.
timeline-command-output = 명령 출력
# A notice's link; keep it short.
timeline-open-network-settings = 네트워크 설정 열기
# A notice's link; keep it short.
timeline-open-connectors = 커넥터 열기
# A notice's link that picks a stopped turn up again; keep it short.
timeline-continue = 계속
# The heading when the user declined to answer questions. $agent is the agent's name, $count how many questions it asked.
timeline-declined-questions = { $agent } 에이전트의 질문 { $count }개에 답하지 않기로 했어요
# The word on an approval line the user allowed.
timeline-approval-allowed = 허용됨
# The word on an approval line the user denied.
timeline-approval-denied = 거부됨
# The word on an approval line that was withdrawn before the user answered.
timeline-approval-withdrawn = 철회됨

## A Subagent's card, and a message that waits or was refused.

# What a Subagent's card says when it was stopped before it reported.
timeline-subagent-stopped = 아무 내용도 보고하지 않고 중지됐어요.
# What a Subagent's card says while it has no result.
timeline-subagent-no-result = 아직 결과가 없어요.
# What the card of a Subagent that Concierge started says until it writes or does anything.
timeline-subagent-starting = 시작하는 중…
# What a held message says it waits for. $machine is the Machine's name.
timeline-held-for-machine = { $machine } 기기에서 작업을 마칠 때까지 대기 중
# What a held message says when it waits for a Machine the Task didn't name.
timeline-held-other-machine = 다른 기기에서 작업을 마칠 때까지 대기 중
# What a message held for this Task's own turn says.
timeline-held-here = 이 작업의 현재 응답이 끝날 때까지 대기 중
# What a refused message says. $reason is why the daemon refused it.
timeline-not-sent = 보내지 못했어요 ({ $reason })
# A refused message's button; keep it short.
timeline-retry = 다시 시도
# A refused message's button that sends it without the Folders this Machine hasn't mapped; keep it short.
timeline-send-without-it = 제외하고 보내기
# A refused message's button that puts it back in the message box; keep it short.
timeline-edit = 편집
# The tooltip of that button.
timeline-edit-tip = 메시지 입력창에 다시 넣기

## The permission card's buttons.

# The permission card's note while the Task is held back. $held is the reason without its final full stop.
timeline-permission-held = { $held }. 세션이 끝나면 답변하세요.
# The permission card's button that denies the call; keep it short.
timeline-permission-deny = 거부
# The permission card's button that allows this one call, beside a lasting allow; keep it short.
timeline-permission-allow-once = 한 번 허용
# The permission card's button that allows the call; keep it short.
timeline-permission-allow = 허용

## The Task view's menus, header and footer.

# A right-click menu's item that copies the selected text; keep it short.
timeline-menu-copy = 복사
# A right-click menu's item that selects all the text; keep it short.
timeline-menu-select-all = 모두 선택
# The tooltip of the button in the Task header that opens its Access level, Approval mode and Grants.
timeline-reach-tip = 접근 수준, 승인 모드 및 추가 권한
# When an Approval mode stops to ask, in a few words; starts lowercase and follows the Access level's name.
timeline-approval-ask = 실행하기 전에 물어요
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-auto = 영구 삭제하기 전에 물어요
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-never-ask = 커넥터를 사용할 때만 물어요
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-ask-line = 실행하기 전에 물어요
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-auto-line = 영구 삭제하기 전에 물어요
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-never-ask-line = 커넥터를 사용할 때만 물어요
# The error above the composer when the agent stopped. $agent is its name, $reason says why without a final full stop.
timeline-agent-stopped = { $agent } 실행이 중지됐어요 ({ $reason }). 다음 메시지를 보내면 다시 시작해요.
# Who a Task was shared by when the name isn't known.
timeline-the-owner = 소유자
# The empty Task's invitation. $agent is the agent's name.
timeline-say-what-you-need = 필요한 일을 적어 주세요. 첫 메시지를 보내면 { $agent } 에이전트가 시작해요.
# The history's line when the Task's Approval mode changed. $mode is its name.
timeline-notice-approval-mode = 승인 모드를 { $mode }(으)로 변경했어요.
# The history's line when the Task's model changed. $model is its name.
timeline-notice-model = 모델을 { $model }(으)로 변경했어요.
# The history's line when the Task's thinking level changed. $level is its name.
timeline-notice-thinking-level = 사고 수준을 { $level }(으)로 변경했어요.
# The history's line when the Task's Access level changed. $access is its name.
timeline-notice-access-level = 접근 수준을 { $access }(으)로 변경했어요.
# The history's line when a Folder was attached read and write. $path is the Folder's path.
timeline-notice-folder-attached = 폴더 { $path }을(를) 연결했어요.
# The history's line when a Folder was attached read only. $path is the Folder's path.
timeline-notice-folder-attached-read-only = 폴더 { $path }을(를) 읽기 전용으로 연결했어요.
# The history's line when a Folder was made read only. $path is the Folder's path.
timeline-notice-folder-made-read-only = 폴더 { $path }을(를) 읽기 전용으로 바꿨어요.
# The history's line when a Folder was made read and write. $path is the Folder's path.
timeline-notice-folder-made-read-write = 폴더 { $path }을(를) 읽기 및 쓰기로 바꿨어요.
# The history's line when a Folder was detached. $path is the Folder's path.
timeline-notice-folder-detached = 폴더 { $path } 연결을 해제했어요.
# The history's line when the Task was archived.
timeline-notice-archived = 보관했어요.
# The history's line when the Task came back from the archive.
timeline-notice-unarchived = 보관함에서 되돌렸어요.
# The history's line when the user stopped a turn.
timeline-notice-stopped = 중지했어요.
