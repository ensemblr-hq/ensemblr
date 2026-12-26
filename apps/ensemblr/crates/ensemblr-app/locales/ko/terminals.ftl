## Every word the dock and the terminals show (phase 9): the commands'.

# What a terminal's selection is called in the composer's tray.
terminals-selection = 터미널에서 선택한 텍스트

terminals-nothing-selected = 첨부할 텍스트를 터미널에서 선택하세요.

# The Run menu's submenu, one item a run script.
terminals-run-menu = 실행

# A script waits at a password prompt.
terminals-waiting-for-password = 비밀번호 입력 대기 중

# The setup script hasn't run.
terminals-setup-not-run = 아직 실행하지 않음

# What the Setup pane says before its script has run here.
terminals-setup-not-run-body = 이 워크스페이스에서 아직 설정 스크립트를 실행하지 않았어요.

# No setup script is set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-setup-script = 설정 스크립트 없음:

# No run scripts are set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-run-scripts = 실행 스크립트 없음:

# Where a Repository's scripts are set.
# Same as English.
terminals-settings-file = {"."}ensemblr/settings.toml

# The Setup pane's header names its script.
terminals-setup-name = 설정 스크립트

# The action an empty Setup or Run pane offers (phase 15's Settings).
terminals-set-up-scripts = 스크립트 설정

# Runs the setup script.
terminals-run-setup = 설정 스크립트 실행

# Stops a script.
terminals-stop = 중지

# Stops a script and runs it again; starts a fresh Shell in place of one that
# ended.
terminals-restart = 다시 시작

# Closes an ended Shell's tab.
terminals-close = 닫기

# A run script this Machine isn't offered.
terminals-not-available-here = 이 기기에서 사용할 수 없음

# Above a Shell that came back after a daemon restart: the history above the
# line is from before the restart.
terminals-restored = 다시 시작하기 전 상태에서 복원됨

# What the masked field holds before the user types.
terminals-password = 비밀번호

# Sends the password.
terminals-send = 보내기

# The prompt was gone when the answer arrived: nothing was sent.
terminals-prompt-closed = 응답이 도착하기 전에 입력 요청이 닫혔어요.

# The answer never reached Ensemblr's daemon.
terminals-prompt-unsent = Ensemblr에서 비밀번호를 보내지 못했어요.

# The bar's menu of run scripts.
terminals-run-scripts = 실행 스크립트

# The run scripts menu's last item: the Repository's Scripts pane.
terminals-configure = 구성

# The menu item for the new terminal command.
terminals-label-new-terminal = 새 터미널

# The menu item for the close terminal command.
terminals-label-close-terminal = 터미널 닫기

# The menu item for the next terminal command.
terminals-label-next-terminal = 다음 터미널

# The menu item for the previous terminal command.
terminals-label-previous-terminal = 이전 터미널

# The menu item for the run or stop default script command.
terminals-label-run-or-stop-default-script = 기본 스크립트 실행 또는 중지

# The menu item for the restart run script command.
terminals-label-restart-run-script = 실행 스크립트 다시 시작

# The menu item for the stop run script command.
terminals-label-stop-run-script = 실행 스크립트 중지

# The menu item for the run setup script command.
terminals-label-run-setup-script = 설정 스크립트 실행

# The menu item for the attach selection to chat command.
terminals-label-attach-selection-to-chat = 선택한 내용을 채팅에 첨부

# The menu item for the terminal copy command.
terminals-label-terminal-copy = 복사

# The menu item for the terminal paste command.
terminals-label-terminal-paste = 붙여넣기

# Why a terminal command is disabled: no dock.
terminals-reason-no-dock = 워크스페이스의 독에서 사용할 수 있어요.

# Why a terminal command is disabled: no terminal.
terminals-reason-no-terminal = 터미널 탭에서 사용할 수 있어요.

# Why a terminal command is disabled: no run scripts.
terminals-reason-no-run-scripts = 이 워크스페이스에 이 기기용 실행 스크립트가 없어요.

# Why a terminal command is disabled: nothing runs.
terminals-reason-nothing-runs = 실행 중인 실행 스크립트가 없어요.

# Why a terminal command is disabled: no setup script.
terminals-reason-no-setup-script = 이 워크스페이스에 설정 스크립트가 없어요.

# Why a terminal command is disabled: setup runs.
terminals-reason-setup-runs = 설정이 실행 중이에요.

# A toast: the terminal the request named has closed.
terminals-failure-unknown-terminal = 해당 터미널이 닫혔어요.

# A toast: a script of that kind already runs in the Workspace.
terminals-failure-conflict = 이 워크스페이스에 같은 종류의 스크립트가 이미 실행 중이에요.

# A toast: the Workspace has no Setup script.
terminals-failure-no-setup-script = 이 워크스페이스에 설정 스크립트가 없어요.

# A toast: the Workspace has no Run scripts.
terminals-failure-no-run-scripts = 이 워크스페이스에 실행 스크립트가 없어요.

# A toast: no Run script has that name. $script is the script's name as the dock shows it.
terminals-failure-unknown-run-script = { $script } 이름의 실행 스크립트가 없어요.

# A toast: a Run script isn't offered on this computer. $script is its name as the dock shows it.
terminals-failure-not-available-locally = { $script } 스크립트는 이 기기에서 사용할 수 없어요.

# A toast: the user typed into a script's output pane.
terminals-failure-read-only = 스크립트 출력에는 입력할 수 없어요. 동작을 바꾸려면 스크립트를 중지하고 다시 실행하세요.

# A toast: the terminal's program has ended.
terminals-failure-exited = 터미널 프로그램이 종료됐어요.

# A toast: the terminal can't take the request right now.
terminals-failure-busy = 터미널이 사용 중이에요. 잠시 후 다시 시도하세요.

# A toast: a paste was over the limit and none of it was sent. $megabytes is the limit in whole megabytes.
terminals-too-large = 붙여넣을 내용이 { $megabytes } MB를 넘어 전송하지 않았어요.

# Why a terminal's process didn't start: no shell was found.
terminals-spawn-shell-missing = 셸을 찾지 못해 터미널을 시작할 수 없어요.

# Why a terminal's process didn't start: the system refused a pseudo-terminal.
terminals-spawn-pty-unavailable = 시스템이 터미널을 열지 않아 시작할 수 없어요.

# Why a terminal's process didn't start: the program couldn't be launched.
terminals-spawn-exec-failed = 터미널에서 프로그램을 시작할 수 없어요.

# A dock tab's name followed by the Child worktree its Shell runs in. $tab is the tab's name, $worktree the worktree's name.
# Same as English.
terminals-tab-in = { $tab } · { $worktree }

# A Shell tab's name from the second one on. $terminal is the word for a terminal, $number the tab number.
# Same as English.
terminals-shell-tab = { $terminal } { $number }

# A terminal's state in a script pane's header and a tab's tooltip: running.
terminals-state-running = 실행 중

# A terminal's state: the script finished with code 0.
terminals-state-finished = 완료

# A terminal's state: stopped by a signal. $signal is the signal number.
terminals-state-signal = 시그널 { $signal }에 의해 중지됨

# A terminal's state: exited with a non-zero code. $code is the exit code.
terminals-state-code = 종료됨(코드 { $code })

# A terminal's state: ended with no code.
terminals-state-ended = 종료됨

# What the Run pane says while its script isn't running. $script is the script's name as the dock shows it.
terminals-not-running = { $script } 스크립트가 실행 중이 아니에요.

# Why a run script can't be picked in the run menu: this computer isn't offered it.
terminals-run-unavailable-here = 이 기기에서 사용할 수 없음

# Why a run script can't be picked in the run menu: another script runs. $script is the running script.
terminals-run-stop-first = 먼저 { $script } 중지

# A button that opens the address a run script listens on. $port is the port number.
terminals-open-port = :{ $port } 열기

# The bar's run button while a script runs. $script is the script's name.
terminals-stop-script = { $script } 중지

# The bar's run button's tooltip: what a click runs. $script is the script's name.
terminals-run-script = { $script } 실행

# The dock's toggle while the dock is open.
terminals-toggle-hide = 독 숨기기

# The dock's toggle while the dock is closed.
terminals-toggle-show = 독 표시
