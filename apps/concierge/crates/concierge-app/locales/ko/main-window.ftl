## The main window: its sidebar, title bar, welcome screen, confirmations, notices, and the words the composer's meter and Harness-specific lines use.

# The composer's context meter, to a screen reader and in its tooltip. $percent is a whole number.
main-window-context-window-full = 컨텍스트 창 { $percent }% 사용
# The context panel once the window is mostly full. $harness is the Harness's name.
main-window-context-window-compacts = 컨텍스트 창이 가득 차면 { $harness } 하네스가 대화를 요약해요.

# Above the composer when this Machine lacks the Task's Harness: the history reads, nothing can be sent. $harness is the Harness's name.
main-window-harness-missing = 이 작업에 필요한 { $harness } 하네스가 이 컴퓨터에 설치되지 않았어요. 여기서 계속하려면 { $harness } 하네스를 설치하세요.
# Under a Harness in a picker. $program is the command's name.
main-window-harness-pick-detail = 이 컴퓨터에서 { $program } 명령을 실행해요.
# How the history names a Harness's own pick of a model or thinking level. $harness is the Harness's name.
main-window-harness-default = { $harness } 기본값
# The composer's placeholder. $agent is the agent's name.
main-window-harness-ask-anything = { $agent }에게 무엇이든 물어보세요…
# The question card's note field. $agent is the agent's name.
main-window-harness-note-placeholder = { $agent }에게 남길 메모
# The welcome line. $agent is the agent's name.
main-window-harness-welcome-question = { $agent }에게 어떤 작업을 맡길까요?
# The Connectors button's tooltip. $count is already worded, such as "2 Connectors"; $agent is the agent's name.
main-window-harness-connectors-tooltip = 이 작업의 { $agent } 에이전트가 사용할 수 있는 { $count }
# The Outputs panel's Work files heading tooltip. $agent is the agent's name.
main-window-harness-work-files-tooltip = 스냅샷이나 로그처럼 { $agent } 에이전트가 보관한 작업용 파일
# The tooltip of "Send without it" in the composer's strip. $agent is the agent's name.
main-window-harness-wont-reach-folder = 이 메시지로는 { $agent } 에이전트가 폴더에 접근할 수 없어요
# The tooltip of "Send without it" under a message the daemon refused. $agent is the agent's name.
main-window-harness-wont-reach-unmapped = 이 기기에서 경로를 연결하지 않은 폴더에는 { $agent } 에이전트가 접근할 수 없어요

## Notices about the daemon, Claude Code, the tray icon and the keyboard shortcut.

# The reason shown when nothing answers on the daemon's socket. $socket is its path.
main-window-status-nothing-answers = { $socket } 소켓이 응답하지 않아요
# A notice's headline when the Mac has no menu-bar icon.
main-window-status-menu-bar-missing = Concierge에서 메뉴 막대 아이콘을 추가하지 못했어요.
# A notice's headline when the desktop has no tray icon.
main-window-status-tray-missing = Concierge에서 트레이 아이콘을 추가하지 못했어요.
# What a missing menu-bar icon means for closing the window, when the Dock icon brings the app back.
main-window-status-tray-mac-returns = 이 창을 닫아도 Concierge는 계속 실행돼요. Dock 아이콘을 클릭하면 이 창이 열리고, 아이콘 메뉴에서 앱을 종료할 수 있어요.
# What a missing menu-bar icon means for closing the window, when nothing brings the app back.
main-window-status-tray-mac-quits = 이 창을 닫으면 Concierge가 종료돼요.
# What a missing tray icon means for closing the window on Linux, when the app can be started again.
main-window-status-tray-linux-returns = 이 창을 닫아도 Concierge는 계속 실행돼요. 창을 다시 열려면 Concierge를 시작하고, 앱을 종료하려면 Ctrl+Q를 누르세요. GNOME에서 트레이 아이콘을 표시하려면 AppIndicator 확장 기능을 설치하고 켜세요.
# What a missing tray icon means for closing the window on Linux, when nothing brings the app back.
main-window-status-tray-linux-quits = 이 창을 닫으면 Concierge가 종료돼요. GNOME에서는 AppIndicator 확장 기능을 설치하고 켠 뒤 Concierge를 다시 시작하세요.
# What to do when the global shortcut couldn't be bound, on the Mac.
main-window-status-hotkey-mac = 메뉴 막대 아이콘에서 빠른 패널을 열 수 있어요.
# What to do when the global shortcut couldn't be bound, on Linux. Keep the quoted command as it is.
main-window-status-hotkey-linux = 데스크톱 키보드 설정에서 'concierge-app --quick-panel'을 단축키에 연결하세요.
# A notice's headline when the global keyboard shortcut couldn't be set up.
main-window-status-hotkey-failed = Concierge에서 키보드 단축키를 설정하지 못했어요.
# A notice's headline while the UI reaches the daemon for the first time.
main-window-status-connecting = 연결 중…
# A notice's headline while the connection to the daemon is coming back.
main-window-status-reconnecting = 다시 연결 중…
# A notice's headline when the daemon isn't running.
main-window-status-not-running = Concierge가 백그라운드에서 실행 중이 아니에요.
# The notice's detail when the daemon isn't running. $reason says why.
main-window-status-not-running-detail = 다시 시도하거나 기다리세요. Concierge에서 계속 다시 시도해요. ({ $reason })
# A notice's headline when the daemon doesn't answer.
main-window-status-not-responding = Concierge가 응답하지 않아요.
# The notice's detail when the daemon doesn't answer. $reason says why.
main-window-status-not-responding-detail = 서비스를 다시 시작하세요. 실행 중인 작업이 중지되며 다음 메시지를 보내면 이어서 진행돼요. ({ $reason })
# A notice's headline when the daemon can't be reached for another reason.
main-window-status-cant-reach = 백그라운드의 Concierge에 연결할 수 없어요.
# A notice's headline when the check couldn't tell whether Claude Code is signed in.
main-window-status-claude-unknown = Claude Code 로그인 여부를 확인하지 못했어요.
# A notice's headline when the installed Claude Code is too old and its version is unknown. $oldest is a version number.
main-window-status-claude-old = 이 Claude Code는 Concierge가 지원하는 최소 버전 { $oldest }보다 이전 버전이에요.
# A notice's headline when the installed Claude Code is too old. $version and $oldest are version numbers.
main-window-status-claude-old-version = Claude Code { $version } 버전은 Concierge가 지원하는 최소 버전 { $oldest }보다 이전 버전이에요.
# The notice's detail for an old Claude Code. Keep the quoted command as it is.
main-window-status-claude-update = 'claude update'를 실행하거나 설치할 때 사용한 방법으로 업데이트한 뒤 다시 확인하세요.
# A notice's headline when a Harness's check couldn't tell whether it is ready. $harness is its name.
main-window-status-harness-unknown = Concierge에서 { $harness } 하네스를 사용할 수 있는지 확인하지 못했어요.
# A notice's headline when the daemon couldn't be asked about Claude Code.
main-window-status-claude-check-failed = Claude Code를 확인하지 못했어요.

## The line under the Task header while changes wait for the turn at work to end.

# A waiting change, the first or a later one of the line below. $first is "yes" for the line's start, which takes a capital in English. $project is the Project's name.
main-window-waiting-moves = { $first ->
    [yes] { $project } 프로젝트로 이동
   *[no] { $project } 프로젝트로 이동
    }
# A waiting change when the Project's name isn't known yet. $first is "yes" for the line's start.
main-window-waiting-moves-unnamed = { $first ->
    [yes] 새 프로젝트로 이동
   *[no] 새 프로젝트로 이동
    }
# A waiting change. $first is "yes" for the line's start. $level is an Access level's name.
main-window-waiting-access-level = { $first ->
    [yes] { $level }(으)로 변경
   *[no] { $level }(으)로 변경
    }
# A waiting change. $first is "yes" for the line's start. $grant is a Grant's name.
main-window-waiting-grant = { $first ->
    [yes] { $grant } 켜기
   *[no] { $grant } 켜기
    }
# A waiting change. $first is "yes" for the line's start.
main-window-waiting-connectors = { $first ->
    [yes] 새 커넥터 설정 적용
   *[no] 새 커넥터 설정 적용
    }
# A waiting change. $first is "yes" for the line's start.
main-window-waiting-writable = { $first ->
    [yes] 폴더를 읽기 및 쓰기로 변경
   *[no] 폴더를 읽기 및 쓰기로 변경
    }
# Adds one more waiting change to the earlier ones of the line. $rest is what came before, $next the change.
main-window-waiting-comma = { $rest }, { $next }
# Joins the waiting changes. $rest is the earlier ones, already joined, $last the final one.
main-window-waiting-and = { $rest }, { $last }
# The line under the Task header. $changes lists what waits, as "Moves into Taxes and switches to Full access".
main-window-waiting-line = 이번 응답 차례가 끝나면 적용돼요 ({ $changes }).

# What the sidebar calls a Task that has no title yet.
main-window-untitled-task = 새 작업

## The Task rows: what a turn did and what the Task is doing now.

# What a turn did to its files, when it only changed some. $count is how many.
main-window-tally-changed = 파일 { $count }개 변경
# What a turn did to its files, when it only created some. $count is how many.
main-window-tally-created = 파일 { $count }개 생성
# What a turn did to its files, when it created some and changed others.
main-window-tally-created-changed = 파일 { $created }개 생성, { $changed }개 변경
# What the Task is doing, in a word: its message is on its way.
main-window-activity-sending = 보내는 중
# What the Task is doing, in a phrase: it asked a question.
main-window-activity-waiting = 답변 대기 중
# What the Task is doing, in a word: the agent is writing its answer.
main-window-activity-writing = 작성 중
# What the Task is doing when several tools run at once. $count is how many.
main-window-activity-running-tools = 도구 { $count }개 실행 중
# What the Task is doing, in a word: the agent is thinking.
main-window-activity-thinking = 생각 중
# The name a failure gives a tool call whose tool has no name.
main-window-failed-last-tool = 마지막 도구 호출
# What a failed turn says. $name is the tool's name.
main-window-tool-failed = { $name } 실패
# What a failed turn says, with the reason. $name is the tool's name, $why the first line of its output.
main-window-tool-failed-why = { $name } 실패 ({ $why })

## The settings list's groups and sections.

# A heading over a group of settings sections.
main-window-group-app = 앱
# A heading over a group of settings sections.
main-window-group-tasks = 작업
# A heading over a group of settings sections.
main-window-group-you = 사용자
# A heading over a group of settings sections.
main-window-group-help = 도움말
# A settings section's name in the list; keep it short.
main-window-section-general = 일반
# A settings section's name in the list; keep it short.
main-window-section-hotkeys = 단축키
# A settings section's name in the list; keep it short.
main-window-section-defaults = 새 작업의 기본값
# A settings section's name in the list; keep it short.
main-window-section-account = 계정
# A settings section's name in the list; keep it short.
main-window-section-connectors = 커넥터
# A settings section's name in the list; keep it short.
main-window-section-ensemblr = Ensemblr 브리지
# A settings section's name in the list; keep it short.
main-window-section-skills = 스킬
# A settings section's name in the list; keep it short.
main-window-section-network = 네트워크
# A settings section's name in the list; keep it short.
main-window-section-storage = 작업 및 저장 공간
# A settings section's name in the list; keep it short.
main-window-section-diagnostics = 진단
# A settings section's name in the list; keep it short.
main-window-section-about = 정보

## The sidebar's foot and the notice banner.

# A Task mark's tooltip while it works.
main-window-mark-working = 진행 중
# A Task mark's tooltip while it waits for the user.
main-window-mark-needs-you = 확인 필요
# A Task mark's tooltip when its last turn failed.
main-window-mark-failed = 실패
# At the foot of the sidebar while the connection to the daemon comes back; keep it short.
main-window-problem-reconnecting = 다시 연결 중…
# At the foot of the sidebar when the daemon isn't running; keep it short.
main-window-problem-not-running = Concierge가 실행 중이 아니에요
# At the foot of the sidebar when the daemon doesn't answer; keep it short.
main-window-problem-not-responding = Concierge가 응답하지 않아요
# At the foot of the sidebar when the daemon can't be reached; keep it short.
main-window-problem-cant-reach = Concierge에 연결할 수 없어요
# The Settings button's tooltip. $keys is its keyboard shortcut.
main-window-settings-tip = 설정 ({ $keys })
# The tooltip of a notice's close button.
main-window-dismiss = 닫기
# A notice's button; keep it short.
main-window-remedy-try-again = 다시 시도
# A notice's button; keep it short.
main-window-remedy-check-again = 다시 확인
# A notice's button; keep it short.
main-window-remedy-got-it = 확인
# A notice's button; keep it short.
main-window-remedy-restart-when-idle = 작업이 끝나면 다시 시작
# A notice's button; keep it short.
main-window-remedy-restart-now = 지금 다시 시작
# A notice's button; keep it short.
main-window-remedy-cancel = 취소
# A notice's button; keep it short.
main-window-remedy-restart-service = 서비스 다시 시작

# A Task mark's label while it waits for the user's answer to a question.
main-window-mark-needs-your-answer = 답변 필요
# What a Task says while another Machine is at work on a message from another Account. $by is that Account, $machine the Machine.
main-window-elsewhere-working-on = { $machine } 기기에서 { $by } 님의 메시지를 처리 중
# What a Task says while another Machine is at work on it. $machine is the Machine's name.
main-window-elsewhere-at-work = { $machine } 기기에서 작업 중
# The note under a long tool text that was cut. $count is how many characters are not shown.
main-window-more-characters = … 외 { $count }자

## The sidebar's Automations and the row menus shared by Automations, Projects and Tasks.

# The question when the user leaves the Automation editor with unsaved edits.
main-window-automation-discard-question = 이 자동화의 변경 사항을 저장할까요?
# A button in that question; keep it short.
main-window-automation-keep-editing = 계속 편집
# A button in that question; keep it short.
main-window-automation-discard = 버리기
# A button in that question; keep it short.
main-window-automation-save = 저장
# The sidebar's placeholder when there are no Automations.
main-window-automations-none = 아직 자동화가 없어요
# The sidebar section's heading over the Automations.
main-window-automations-heading = 자동화
# The sidebar row that starts a new Automation.
main-window-new-automation = 새 자동화
# A row menu's item that renames the row.
main-window-rename = 이름 변경
# A row menu's item that turns an Automation's Trigger off.
main-window-automation-disable = 끄기
# A row menu's item that turns an Automation's Trigger on.
main-window-automation-enable = 켜기
# A row menu's item that opens the dialog moving a thing to another Account.
main-window-move-to-account = 계정으로 이동…
# A row menu's item that deletes the row; the question follows.
main-window-delete = 삭제…
# A row menu's submenu that moves a thing into a Project.
main-window-move-to-project = 프로젝트로 이동
# The submenu's item that takes a thing out of any Project.
main-window-no-project = 프로젝트 없음

## The title bar's buttons.

# The tooltip of the title bar's button while the sidebar is shown.
main-window-title-hide-sidebar = 사이드바 숨기기
# The tooltip of the title bar's button while the sidebar is hidden.
main-window-title-show-sidebar = 사이드바 보기
# The tooltip of the window's minimize button.
main-window-title-minimize = 최소화
# The tooltip of the window's restore button.
main-window-title-restore = 복원
# The tooltip of the window's maximize button.
main-window-title-maximize = 최대화
# The tooltip of the window's close button.
main-window-title-close = 닫기

## The sidebar's Projects.

# The label of the dialog button that confirms a deletion; keep it short.
main-window-confirm-delete = 삭제
# The placeholder of the box a new Project is named in.
main-window-project-name-placeholder = 프로젝트 이름
# The sidebar's placeholder when there are no Projects.
main-window-projects-none = 아직 프로젝트가 없어요
# The sidebar section's heading over the Projects.
main-window-projects-heading = 프로젝트
# The tooltip of the button that starts a new Project.
main-window-project-new-tip = 새 프로젝트
# The tooltip of the line under the naming box, which moves the new Project to the next Account. $account is that Account's name.
main-window-project-account-tip = 클릭하면 { $account } 계정으로 전환
# The tooltip of a Project row's button that starts a Task in it.
main-window-project-new-task-tip = 이 프로젝트에서 새 작업 시작
# The tooltip of a Project row's menu button.
main-window-project-actions = 프로젝트 메뉴
# The tooltip of a folded Project's chevron.
main-window-project-show-tasks = 프로젝트의 작업 펼치기
# The tooltip of an open Project's chevron.
main-window-project-fold-tasks = 프로젝트의 작업 접기
# A Project menu's item that opens the Project.
main-window-project-open = 프로젝트 열기
# A Project menu's item that opens the Project's Connectors.
main-window-project-connectors = 커넥터…
# A Project menu's item that opens the Project's Instructions.
main-window-project-instructions = 지침
# A Project menu's item that attaches a Folder.
main-window-project-attach-folder = 폴더 첨부
# A Project menu's item that attaches a Folder the agent can only read.
main-window-project-attach-folder-read-only = 읽기 전용으로 폴더 첨부
# A Project menu's item that asks where the Project goes.
main-window-project-move-to = 이동…
# A Project row's tooltip when it has no Folders. $name is the Project's name; the name goes on the first line.
main-window-project-tooltip-no-folders = { $name }
    아직 폴더가 없어요
# The tooltip of the arrow beside New Chat.
main-window-new-menu-tip = 다른 시작 방법
# An item of the menu beside New Chat.
main-window-new-cowork-task = 새 협업 작업
# An item of the menu beside New Chat.
main-window-new-project = 새 프로젝트

## The sidebar's Tasks.

# The sidebar section's heading over the pinned Tasks.
main-window-tasks-pinned = 고정됨
# The sidebar's placeholder when there are no Tasks.
main-window-tasks-none = 작업이 여기에 표시돼요
# The sidebar section's heading over the Tasks.
main-window-tasks-heading = 작업
# A Task menu's item that unpins the Task.
main-window-task-unpin = 고정 해제
# A Task menu's item that pins the Task.
main-window-task-pin = 고정
# A Task menu's item that opens its Project's directory in the file manager.
main-window-task-open-project-directory = 프로젝트 디렉터리 열기
# The Move to Project submenu's disabled item when there are no Projects.
main-window-task-no-projects = 아직 프로젝트가 없어요
# The Move to Project submenu's item that takes the Task out of its Project.
main-window-task-remove-from-project = 프로젝트에서 제외
# The question before deleting a Task. $title is the Task's title.
main-window-task-delete-question = '{ $title }' 작업을 삭제할까요?

## The Setup screen and the welcome screen.

# The Setup screen's title.
main-window-setup-title = Concierge 설정
# The Setup screen's first paragraph.
main-window-setup-intro = 이 컴퓨터에 Claude Code, Codex 또는 Pi 중 하나를 설치하고 로그인해야 해요. 아래에서 Claude Code 또는 Codex를 설정하세요.
# What the Setup screen says while the daemon restarts to use a Harness it found. $harness is the Harness's name.
main-window-setup-restarting = { $harness } 하네스를 찾았어요. Concierge에서 이 하네스를 사용하기 위해 백그라운드 서비스를 다시 시작하고 있어요…
# The line beside the Pi documentation button.
main-window-setup-pi-works = Pi도 사용할 수 있어요. 설정 방법은 Pi 문서를 참고하세요.
# The button that opens Pi's documentation.
main-window-setup-pi-docs = Pi 문서
# The Setup screen's button that checks the Harnesses again; keep it short.
main-window-setup-check-again = 다시 확인
# The welcome screen's hint under the question.
main-window-welcome-hint = 채팅을 시작하거나 폴더에서 작업하세요. 사이드바에서 기존 작업을 열 수도 있어요.
# The welcome screen's button that starts a Chat; keep it short.
main-window-welcome-new-chat = 새 채팅
# The welcome screen's button that starts a Cowork task; keep it short.
main-window-welcome-new-cowork = 새 협업 작업
# The title of the pane shown while nothing answers for the daemon.
main-window-offline-title = Concierge가 백그라운드 서비스에 연결할 수 없어요
# The line under that title.
main-window-offline-detail = 서비스가 응답하면 채팅, 작업, 자동화가 다시 표시돼요. Concierge에서 계속 연결을 시도해요.
# The pane's button that reaches for the daemon again; keep it short.
main-window-offline-try-again = 다시 시도

## The sidebar's search.

# The placeholder of the sidebar's search box.
main-window-search-placeholder = 모든 작업 검색
# The sidebar section's heading over the search hits.
main-window-search-results = 검색 결과
# The sidebar's placeholder when a search matches nothing.
main-window-search-no-match = 일치하는 항목이 없어요
# The sidebar's placeholder in an Account group with nothing in it.
main-window-nothing-here = 아직 항목이 없어요
# The tooltip over an Account's heading when the Account syncs. $name is the Account's name, $host the server it syncs through.
main-window-account-syncs-through = { $name }
    { $host } 서버를 통해 동기화

# The line under the new Project's naming box. $account is the Account it will go in.
main-window-project-in-account = { $account } 계정에 속함

## Notices about an app and a background service of different versions.

# The notice's title when the background service is newer than the app.
main-window-skew-newer-title = Concierge를 종료했다가 다시 열어 업데이트하세요.
# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-newer-detail = 이 앱은 { $app } 버전이고 백그라운드 서비스는 { $daemon } 버전이에요.
# The notice's title when the app was updated under a running background service.
main-window-skew-older-title = Concierge가 업데이트됐어요. 마무리하려면 백그라운드 서비스를 다시 시작하세요.
# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-older-detail = 이 앱은 { $app } 버전이지만 서비스는 아직 { $daemon } 버전으로 실행 중이에요. '작업이 끝나면 다시 시작'은 실행 중인 작업을 기다려요. '지금 다시 시작'은 작업을 중지하며, 다음 메시지를 보내면 이어서 진행돼요.
# The notice's title while the app asks the service to restart.
main-window-skew-asking = 백그라운드 서비스에 다시 시작을 요청하는 중…
# Under the waiting title: when the restart happens.
main-window-skew-waiting-detail = 작업이 끝나는 즉시 다시 시작해요.
# The notice's title while the service restarts.
main-window-skew-restarting = 백그라운드 서비스를 다시 시작하는 중…
# The notice's title when the service couldn't be asked to restart.
main-window-skew-failed = Concierge에서 백그라운드 서비스에 다시 시작을 요청하지 못했어요.
# The notice's title while the restart waits for working Tasks. $busy is how many.
main-window-skew-waiting-title = 작업 { $busy }개가 끝나면 다시 시작해요…
# The notice's title when the app is older than a service that speaks another protocol.
main-window-skew-incompatible-newer-title = 계속 사용하려면 Concierge를 업데이트하세요.
# Under that title. $app and $daemon are the two protocol versions.
main-window-skew-incompatible-newer-detail = 업데이트한 뒤 다시 여세요. 이 앱이 백그라운드 서비스보다 이전 버전이에요({ $app }, { $daemon }).
# The notice's title when the service speaks an older protocol than the app.
main-window-skew-incompatible-older-title = 업데이트를 마치려면 서비스를 다시 시작하세요.
# Under that title.
main-window-skew-incompatible-older-detail = 실행 중인 작업이 중지되며 다음 메시지를 보내면 이어서 진행돼요.
# The notice's title when the protocol versions are equal but the service refuses.
main-window-skew-incompatible-equal-title = 버전을 맞추려면 Concierge를 다시 시작하세요.

# The header's menu entry for the Task's own scratch folder.
main-window-place-scratch = 작업 전용 공간
# The header's menu entry for the Project's own folder.
main-window-place-project-directory = 프로젝트 디렉터리
