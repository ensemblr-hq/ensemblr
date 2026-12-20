## The tray: its tooltip, the close-window and quit notices, the Stop all question and the needs-you notification.

# The tray's tooltip while Workspaces wait for the user. $count is how many.
tray-waiting = 워크스페이스 { $count }개에 응답 필요

# A notice's summary when the first closed window leaves the app running. $app is the app's name.
tray-still-running = { $app } 앱이 계속 실행 중이에요
# That notice's body when no agent runs.
tray-still-running-none = 트레이에서 계속 실행돼요. 트레이에서 다시 여세요.
# That notice's body while agents run. $count is how many.
tray-still-running-agents = 에이전트 { $count }개가 계속 작업해요. 트레이에서 다시 여세요.

# A notice's summary after Quit while Sessions run. $app is the app's name.
tray-quit = { $app } 앱이 종료됐어요
# That notice's body. $count is how many agents keep working.
tray-quit-agents = 에이전트 { $count }개가 계속 작업해요. 데몬에서 실행을 유지해요.

# What a notification says under a Workspace's name when an agent waits for approval.
tray-needs-you-approval = 에이전트가 승인을 기다려요
# What a notification says when an agent has a question.
tray-needs-you-question = 에이전트가 질문에 대한 답변을 기다려요
# What a notification says when a script waits for a password.
tray-needs-you-password = 스크립트가 비밀번호 입력을 기다려요
# What a notification says when a plan is ready for review.
tray-needs-you-plan = 에이전트가 계획 검토를 기다려요

# The question before Stop all agents and quit when only the daemon runs.
tray-stop-all-title-none = 데몬을 중지하고 종료할까요?
# The question before Stop all agents and quit. $count is how many Sessions run.
tray-stop-all-title = 세션 { $count }개를 중지하고 종료할까요?
# What that question says under its title.
tray-stop-all-body = 이 기기의 모든 에이전트가 턴 도중에 중지되고 데몬도 중지돼요. 다른 기기의 에이전트는 계속 실행돼요.
# The button that stops them; keep it short.
tray-stop-all-ok = 중지하고 종료

# What a notification on the lock screen says when an agent has an update; it names no Workspace or Session.
tray-agent-update = 에이전트의 새 소식이 있어요.
# A desktop notification's default action, as a server that shows actions labels it.
tray-notification-open = 열기

# What a notification says when an agent left the user a message no Concierge could take.
tray-needs-you-notification = 에이전트가 메시지를 남겼습니다
