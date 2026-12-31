## Settings > Diagnostics: the daemon, the agents, this machine, storage and logs.

# Line under the pane's top, beside the Refresh button.
diagnostics-intro = Concierge, 하네스 및 이 기기의 현재 상태예요.

# Button that reads the diagnostics again; keep it short.
diagnostics-refresh = 새로고침

# Alert when the diagnostics couldn't be read. { $reason } is why.
diagnostics-read-failed = 진단 정보를 읽지 못했어요 ({ $reason })

# Row label: the daemon (the background service) and, in Logs, where its log goes.
diagnostics-row-daemon = 데몬

# Row label: a version number.
diagnostics-row-version = 버전

# Row label: how long the daemon has run.
diagnostics-row-running-for = 실행 시간

# Row label: the daemon's process.
diagnostics-row-process = 프로세스

# Row value: the daemon's process id. { $pid } is the number.
diagnostics-process-pid = PID { $pid }

# Row label: the daemon's socket path.
diagnostics-row-socket = 소켓

# Button that restarts the daemon's service; keep it short.
diagnostics-restart-service = 서비스 다시 시작

# Button that cancels a restart waiting for working Tasks; keep it short.
diagnostics-cancel = 취소

# Note above the command that restarts the daemon from a terminal; it ends in a colon because the command follows.
diagnostics-restart-note = 실행 중인 작업이 끝날 때까지 기다려요. 터미널에서 아래 명령을 실행하는 것과 같아요.

# Row label: the program a Harness runs.
diagnostics-row-program = 프로그램

# Row label: whether a Harness is signed in.
diagnostics-row-signed-in = 로그인됨

# Row label: a sign-in the daemon started.
diagnostics-row-sign-in = 로그인

# Status word when Claude Code isn't found; one or two words.
diagnostics-not-found = 찾을 수 없음

# Reason under "Not found" for Claude Code. "claude" is the program's name.
diagnostics-not-found-reason = Claude Code를 설치하거나 claude가 PATH에 포함되도록 설정하세요.

# Row label: the sandbox that confines Tasks.
diagnostics-row-sandbox = 샌드박스

# Row label: the Wayland layer shell (Linux only).
diagnostics-row-layer-shell = 레이어 셸

# Row label: the display server, Wayland or X11 (Linux only).
diagnostics-row-display-server = 디스플레이 서버

# Row label for the global hotkey on macOS.
diagnostics-row-hotkey-macos = 전역 단축키

# Row label for the global hotkey on Linux: the GlobalShortcuts portal.
diagnostics-row-hotkey-linux = GlobalShortcuts 포털

# Section title: what this computer supports.
diagnostics-section-machine = 이 기기

# Section title: the login shell's environment.
diagnostics-section-environment = 환경

# Line under the Environment title.
diagnostics-environment-line = 모든 에이전트는 로그인 셸의 환경에서 실행돼요. 진단에는 로그인 셸의 PATH만 표시돼요.

# Row value when the daemon found no login shell PATH. PATH is the environment variable's name.
diagnostics-path-none = 로그인 셸의 PATH를 찾지 못해 데몬의 PATH를 표시해요.

# Section title: where Concierge keeps its data.
diagnostics-section-storage = 저장 공간

# Size line under a storage path when the size couldn't be read.
diagnostics-storage-unmeasured = 측정하지 못함

# Button that opens the folder holding Concierge's data in the file manager.
diagnostics-open-data-folder = 데이터 폴더 열기

# Storage row label: the database.
diagnostics-storage-database = 데이터베이스

# Storage row label: the Projects folder.
diagnostics-storage-projects = 프로젝트

# Storage row label: the Scratch folder.
diagnostics-storage-scratch = 작업 전용 공간

# Section title: where the logs go.
diagnostics-section-logs = 로그

# Tooltip on the button that copies the daemon's log path.
diagnostics-copy-path = 경로 복사

# Where the daemon's log goes when it writes to standard error.
diagnostics-log-stderr = 데몬을 시작한 프로세스의 표준 오류 출력이에요.

# Where the daemon's log goes before the daemon has answered.
diagnostics-log-pending = 데몬이 응답하면 표시돼요.

# Row label: the app's own log.
diagnostics-row-this-app = 이 앱

# Where the app's log goes on Linux; it ends in a colon because a command follows.
diagnostics-app-log-journal = 표준 오류 출력이에요. 데스크톱에서 시작했다면 일반적으로 세션 저널에 기록돼요.

# Where the app's log goes on macOS; it ends in a colon because a command follows.
diagnostics-app-log-macos = macOS는 표준 오류 출력을 보관하지 않아요. 출력을 보려면 Concierge를 종료한 뒤 터미널에서 시작하세요.

# Button that copies the whole diagnostics report to the clipboard.
diagnostics-copy-diagnostics = 진단 정보 복사

# Note beside the Copy diagnostics button after a copy.
diagnostics-copied-note = 복사했어요. 시크릿과 PATH를 제외한 환경 변수 값은 포함하지 않았어요.

# Note beside the Copy diagnostics button before a copy.
diagnostics-copy-note = 버그 신고에 사용할 수 있어요. 시크릿과 PATH를 제외한 환경 변수 값은 포함하지 않아요.

# Under the Restart button while the service restarts.
diagnostics-restart-asking = 서비스를 다시 시작하는 중…

# Under the Restart button while the daemon waits for working Tasks. { $count } is how many.
diagnostics-restart-waiting = 작업 { $count }개가 끝나면 다시 시작해요…

# Under the Restart button while the daemon restarts.
diagnostics-restart-restarting = 다시 시작 중…

# Under the Restart button when the restart failed. { $message } is why.
diagnostics-restart-failed = 서비스를 다시 시작하지 못했어요. { $message }

## Status words: one or two words with a coloured dot.

# Status word: the daemon answers.
diagnostics-word-running = 실행 중

# Status word: the app is connecting to the daemon.
diagnostics-word-connecting = 연결 중

# Status word: the daemon doesn't answer.
diagnostics-word-not-reachable = 연결할 수 없음

# Status word: nothing is known yet or the daemon said nothing.
diagnostics-word-unknown = 알 수 없음

# Status word: a Harness isn't installed on this Machine.
diagnostics-word-not-installed = 설치 안 됨

# Status word: yes, signed in.
diagnostics-word-yes = 예

# Status word: no, not signed in.
diagnostics-word-no = 아니요

# Status word: a sign-in is waiting for the user in the browser.
diagnostics-word-waiting = 대기 중

# Status word: a sign-in failed.
diagnostics-word-failed = 실패

# Status word: something works.
diagnostics-word-available = 사용 가능

# Status word: something doesn't work here.
diagnostics-word-unavailable = 사용 불가

# Status word: still asking.
diagnostics-word-checking = 확인 중

# Status word: the global hotkey is turned off.
diagnostics-word-off = 끔

## Status reasons: the sentence under a status word.

# Reason: the version of Claude Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-claude = Concierge가 지원하는 최소 버전 { $oldest }보다 이전 버전이에요. 'claude update'를 실행하거나 설치할 때 사용한 방법으로 업데이트하세요

# Reason: the version of Codex, Pi or Muse Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-harness = Concierge가 지원하는 최소 버전 { $oldest }보다 이전 버전이에요. 설치할 때 사용한 방법으로 업데이트하세요

# The same, where the update is offered below. $oldest is the oldest version that works.
diagnostics-too-old-updatable = Concierge가 지원하는 최소 버전 { $oldest }보다 이전 버전이에요

# Reason under "Not installed". { $program } is the program's name, such as codex.
diagnostics-not-installed-reason = { $program } 프로그램이 PATH에 포함되면 Concierge에서 찾을 수 있어요

# Reason under "Yes" for Pi: what signed in means for it.
diagnostics-pi-signed-in = 설정한 제공업체의 모델을 사용할 수 있어요

# Reason under "No": the sign-in button is above; the command follows after the colon.
diagnostics-sign-in-or-run = 아래에서 로그인하거나 터미널에서 이 명령을 실행하세요.

# Reason when a Harness's program isn't installed. { $program } is its name.
diagnostics-program-missing = { $program } 프로그램이 설치되지 않았어요

# Reason when Claude Code isn't installed. "claude" is the program's name.
diagnostics-claude-missing = claude가 설치되지 않았어요

# Reason under "Yes" for Claude Code. { $how } says how it is signed in.
diagnostics-signed-in-with = { $how } 방식 사용

# Reason while a sign-in waits. { $target } is the service signed in to.
diagnostics-sign-in-waiting = 브라우저에서 { $target }에 로그인 중

# Reason under the portal's status when its keys can't be changed by the app.
diagnostics-portal-keys = 데스크톱 설정에서 단축키를 바꿀 수 있어요

# Reason under "Off". { $switch } is an environment variable's name.
diagnostics-hotkey-off = { $switch } 설정으로 꺼져 있어요

# Reason when the compositor has no layer shell.
diagnostics-layer-missing = 이 컴포지터가 레이어 셸을 지원하지 않아 빠른 패널이 일반 창으로 열려요

# Reason when the display server is X11, which has no layer shell.
diagnostics-layer-x11 = X11은 레이어 셸을 지원하지 않아 빠른 패널이 일반 창으로 열려요
