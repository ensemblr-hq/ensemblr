## The shell's words: the title band, History, the empty and error states (phase 7, Builder A).

# The product's name, beside its mark when nothing else is named.
# Same as English.
shell-product = Ensemblr
# What the breadcrumb calls a view that isn't one Workspace. Case: workspace.
shell-view-workspace = 워크스페이스
# What the breadcrumb calls a view that isn't one Workspace. Case: board.
shell-view-board = 보드
# What the breadcrumb calls a view that isn't one Workspace. Case: history.
shell-view-history = 기록
# What the breadcrumb calls a view that isn't one Workspace. Case: linear.
# Same as English.
shell-view-linear = Linear
# What the breadcrumb calls a view that isn't one Workspace. Case: cutover.
shell-view-cutover = 검토
# What the breadcrumb calls a view that isn't one Workspace. Case: settings.
shell-view-settings = 설정
# What the breadcrumb calls a view that isn't one Workspace. Case: onboarding.
shell-view-onboarding = 설정 마법사
# A disabled command's tooltip: what it is, and why it can't run now.
# Same as English.
shell-disabled = { $label }: { $reason }
# The Linux title band's menu button.
shell-main-menu = 메뉴
# The welcome screen's line under the wordmark, with no Project yet.
shell-welcome-first = 코딩 에이전트를 각자의 워크트리에서 동시에 실행하세요.
# The line with Projects but no Workspace shown.
shell-welcome-again = 사이드바에서 워크스페이스를 선택하거나 프로젝트를 추가하세요.
# The failure's action: connect again now.
shell-retry = 다시 시도
# The centre when the daemon can't be reached; the app keeps trying.
shell-unreachable = Ensemblr 데몬에 연결할 수 없어요.
# Unreachable next.
shell-unreachable-next = Ensemblr가 계속 연결을 시도해요. 상태가 바뀌지 않으면 시도 간격이 길어져요.
# The button that copies the path a refusal shows, and what it says once it has.
shell-copy-path = 경로 복사
# Path copied.
shell-path-copied = 복사했어요.
# Said once a command is copied.
shell-copied = 복사됨
# The local history couldn't be opened: what the screen says.
shell-history-unreadable = Ensemblr가 로컬 기록을 열 수 없어요.
# History unreadable next.
shell-history-unreadable-next = 데이터베이스 파일이 손상됐거나 읽을 수 없어요. 복구 도움말에서 파일 위치를 확인하고 파일을 다른 곳으로 옮긴 뒤 다시 시도하세요. Ensemblr가 새 빈 기록으로 시작해요. 저장소와 워크트리는 그대로 유지돼요.
# Shows the database file in the file manager.
shell-recovery-help = 복구 도움말
# The disclosure over the log's last lines.
shell-details = 상세 정보
# Hide details.
shell-hide-details = 상세 정보 숨기기
# The buttons beside Retry when the daemon left a log: open it, and copy what the screen says with the log's end, to paste in a report.
shell-open-log = 로그 열기
# Copy diagnostics.
shell-copy-diagnostics = 진단 정보 복사
# Diagnostics copied.
shell-diagnostics-copied = 복사했어요.
# The no-daemon screen as text: what it says, the log's path and end.
shell-diagnostics = 로그: { $display }
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-reason = 오류: { $why }. 문제를 고친 뒤 다시 시도하세요.
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-forbidden-place-next = Ensemblr를 종료하고 { $dirs }에 별도 폴더를 지정하거나 변수 설정을 해제한 뒤 다시 여세요.
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-places-next = HOME이 설정되어 있고 { $dirs }에 절대 경로가 지정되어 있는지 확인하세요. 그런 다음 Ensemblr를 종료하고 다시 여세요.
# The centre when the daemon speaks another protocol version.
shell-incompatible = 실행 중인 데몬은 다른 버전의 Ensemblr에서 시작됐어요.
# Incompatible next.
shell-incompatible-next = 터미널에서 다음 명령으로 데몬을 중지한 뒤 다시 시도하세요. Ensemblr가 맞는 버전의 데몬을 시작해요.
# The command that stops it. The app can't ask it to stop: it refuses this version's handshake.
# Same as English.
shell-stop-old-daemon = pkill -x ensemblr-daemon
# An archived Workspace's changes when it changed nothing.
shell-no-changes = 변경 사항 없음
# The button that widens History back to every Project.
shell-every-project = 모든 프로젝트 표시
# History with nothing archived.
shell-nothing-archived = 보관된 항목 없음
# Nothing archived line.
shell-nothing-archived-line = 보관한 워크스페이스의 브랜치와 작업 내용은 유지돼요. 여기에서 복원할 수 있어요.
shell-lock = 일괄 삭제 방지 잠금
shell-unlock = 잠금 해제
shell-locked-no-tick = 일괄 삭제되지 않도록 잠겨 있어요. 선택하려면 잠금을 해제해 주세요.
# The box over History's rows, with none ticked.
shell-select-all = 모두 선택
# The same box once some are ticked.
shell-selected = { $count }개 선택됨
# The button that deletes the ticked Workspaces, after asking.
shell-delete-selected = { $count }개 삭제
# Its dialog's title, for more than one; one alone asks as its row's Delete does.
shell-delete-many-title = 워크스페이스 { $count }개를 삭제할까요?
# Its body.
shell-delete-many-body = 보관된 작업, 워크트리, 해당 워크스페이스가 만든 브랜치를 영구 삭제해요.

# The right panel's tab for the agents; keep it short.
shell-right-panel-tab-agents = 에이전트
# The right panel's tab for every file in the Workspace; keep it short.
shell-right-panel-tab-all-files = 모든 파일
# The right panel's tab for the changes; keep it short.
shell-right-panel-tab-changes = 변경 사항
# The right panel's tab for the pull request's checks; keep it short.
shell-right-panel-tab-checks = 검사
# The dock's tab that runs the setup script; keep it short.
shell-dock-tab-setup = 설정
# The dock's tab that runs the run script; keep it short.
shell-dock-tab-run = 실행
# The dock's tab for a terminal; keep it short.
shell-dock-tab-terminal = 터미널

# Why the daemon is down, in the no-daemon screen: it is the generic next step.
shell-down-log-says = 로그에서 원인을 확인하세요. 문제를 고친 뒤 다시 시도하세요.
# The no-daemon screen's headline when the daemon stopped as it started.
shell-down-stopped = Ensemblr 데몬이 시작 도중에 중지됐어요.
# What to do when Ensemblr couldn't run the daemon at all.
shell-down-not-run = Ensemblr가 데몬을 실행하지 못했어요. 설치 여부를 확인한 뒤 다시 시도하세요.
# The no-daemon screen's headline when the daemon refused the folder it was given.
shell-down-forbidden-place = 다른 Ensemblr 채널, Ensemblr 0.2 또는 Concierge에서 사용하는 폴더라 데몬이 사용할 수 없어요.
# The no-daemon screen's headline when something else sits where the daemon's socket goes.
shell-down-socket-occupied = 데몬 소켓 위치에 다른 항목이 있어요.
# What to do when something else sits where the daemon's socket goes.
shell-down-socket-occupied-next = 해당 항목을 옮기거나 삭제한 뒤 다시 시도하세요.
# The no-daemon screen's headline when the daemon couldn't listen on its socket.
shell-down-listen = 데몬이 소켓에서 연결을 수신할 수 없어요.
# The no-daemon screen's headline when the daemon couldn't prepare one of its folders.
shell-down-directory = 데몬이 필요한 폴더를 준비하지 못했어요.
# What to do when the daemon couldn't prepare one of its folders.
shell-down-directory-next = 로그에서 폴더와 오류를 확인하세요. 문제를 고친 뒤 다시 시도하세요.
# The no-daemon screen's headline when the daemon couldn't start watching files.
shell-down-watch = 데몬이 파일 감시를 시작하지 못했어요.
# The no-daemon screen's headline when the daemon couldn't read an environment variable.
shell-down-environment = 데몬이 환경 변수 하나를 읽지 못했어요.
# What to do when the daemon couldn't read an environment variable.
shell-down-environment-next = 로그에서 변수 이름을 확인하세요. 값을 수정하거나 설정을 해제한 뒤 Ensemblr를 종료하고 다시 여세요.
# The no-daemon screen's headline when the daemon couldn't work out where to keep its files.
shell-down-places = 데몬이 파일을 저장할 위치를 확인하지 못했어요.

# A Workspace with no changes against its Base branch, in the title band.
shell-changes-none = 아직 변경 사항 없음
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-files = 파일 { $files }개
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added = +{ $added } · 파일 { $files }개
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-removed = −{ $removed } · 파일 { $files }개
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added-removed = +{ $added } −{ $removed } · 파일 { $files }개
# History's title line: how many Workspaces are archived.
shell-archived = 보관된 워크스페이스 { $count }개
# History's title line narrowed to one Project.
shell-archived-in = { $project }의 보관된 워크스페이스 { $count }개
