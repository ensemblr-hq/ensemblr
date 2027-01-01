## Setup: the cards for Claude Code, Codex and Muse Code, installing and signing in, and Computer use's prompt and overlay.

# Status on a harness card: found, but Concierge has to restart to check it.
setup-status-found = 찾음

# Status on a harness card.
setup-status-not-installed = 설치 안 됨

# Setup status: the program is there, but too old to run a Task.
setup-status-too-old = 너무 오래됨

# Status on a harness card.
setup-status-not-signed-in = 로그인 안 됨

# Status on a harness card.
setup-status-signed-in = 로그인됨

# Status on a harness card when the check couldn't tell.
setup-status-unknown = 알 수 없음

# Detail under the Found status.
setup-detail-checks-after-restart = Concierge를 다시 시작한 후 확인해요

# Detail on a harness card. $version is a version number such as 2.1.296.
setup-detail-version = 버전 { $version }

# The version of a program too old to run a Task, and the oldest one that can.
setup-detail-too-old = { $version } 버전이에요. Concierge를 쓰려면 { $oldest } 버전 이상이 필요해요.

# Shown while an install runs. $harness is Claude Code, Codex or Muse Code.
setup-fix-installing = { $harness } 설치 중…

# Shown while an install brings a program that is too old up to date. $harness is Claude Code, Codex or Muse Code.
setup-fix-updating = { $harness } 업데이트 중…

# Shown while signing in happens in the browser.
setup-fix-finish-signing-in = 브라우저에서 로그인을 완료하세요.

# Shown for a moment while a sign-in with a code asks for that code.
setup-fix-getting-code = 로그인 코드를 가져오는 중…

# Over the one-time code of a sign-in. The page opens with the button under it.
setup-fix-enter-code = 페이지에 이 코드를 입력해 주세요

# Button that opens the page that takes the code, in the browser.
setup-fix-open-page = 페이지 열기

# Headline when an install failed.
setup-fix-install-failed = 설치를 완료하지 못했어요.

# Primary install button.
setup-fix-install = 설치

# Primary install button when the program is there but too old.
setup-fix-update = 업데이트

# Second install button. It says only how it differs from the first.
setup-fix-use-homebrew = Homebrew 사용

# Button, second choice beside Update for a Muse Code that Homebrew installed: runs the vendor's installer instead.
setup-fix-use-meta-installer = Meta 설치 프로그램 사용

# The same button for a Codex that Homebrew installed.
setup-fix-use-openai-installer = OpenAI 설치 프로그램 사용

# Under Claude Code's install button: whose installer runs and where it comes from.
setup-fix-says-install-claude-code = claude.ai의 Anthropic 설치 프로그램을 실행해요

# Under Codex's install button.
setup-fix-says-install-codex = chatgpt.com의 OpenAI 설치 프로그램을 실행해요

# Under Muse Code's install button.
setup-fix-says-install-muse = dev.meta.ai의 Meta 설치 프로그램을 실행해요

# Tooltip of the Homebrew button. $cask is the cask it installs.
setup-fix-says-install-homebrew = Homebrew의 { $cask } 캐스크를 실행해요

# Under a sign-in button. $harness is Claude Code or Codex.
setup-fix-says-sign-in-harness = 브라우저에서 { $harness } 로그인 페이지를 열어요

# Under Muse Code's sign-in button.
setup-fix-says-sign-in-muse = Meta 페이지에 입력할 코드를 보여 줘요

# Where no install button is offered. $harness is Claude Code, Codex or Muse Code.
setup-fix-guide = { $harness } 설치 방법은 여러 가지예요. 가이드에 따라 설치하면 Concierge에서 계속 진행할 수 있어요.

# The same when the program is there but too old. $harness is its name.
setup-fix-guide-update = { $harness } 업데이트는 설치할 때 쓴 방법으로 하세요. 방법은 가이드에 있고, 업데이트가 끝나면 Concierge가 계속 진행해요.

# Button that opens the setup guide in the browser.
setup-fix-open-guide = 설정 가이드 열기

# Primary sign-in button.
setup-fix-sign-in = 로그인

# Second sign-in button for Claude Code.
setup-fix-use-console = Console 계정 사용

# Tooltip on that button.
setup-fix-use-console-tip = 구독 대신 Anthropic Console 계정을 사용해요

# Headline when signing in failed.
setup-fix-sign-in-failed = 로그인을 완료하지 못했어요. 다시 시도하세요.

# Button that stops a running install.
setup-fix-stop = 중지

# Button that cancels a running sign-in.
setup-fix-cancel = 취소

# Button that closes the output of a run.
setup-fix-hide-details = 상세 정보 숨기기

# Button that opens the output of a run.
setup-fix-show-details = 상세 정보 보기

# Under a sign-in that runs in the browser. The command shows below it.
setup-fix-browser-didnt-open = 브라우저가 열리지 않으면 터미널에서 이 명령을 실행하세요.

# Over the command of a failed run.
setup-fix-or-run-in-terminal = 또는 터미널에서 실행하세요.

# Shown in an output box with no lines.
setup-fix-nothing-printed = 아직 출력이 없어요.

# The keys that stop Computer use on Linux, before the desktop names its own. Shown inside a sentence.
setup-kill-switch-default-linux = 변경하지 않았다면 Ctrl+Alt+Shift+Esc

# The keys that stop Computer use on macOS. Shown inside a sentence.
# Same as English.
setup-kill-switch-default-macos = Control-Option-Shift-Escape

# Title of the Computer use consent prompt. $agent is Claude or Codex.
setup-computer-use-question = { $agent } 에이전트의 컴퓨터 사용을 허용할까요?

# Body of the consent prompt. $title is the Task's title, $agent is Claude or Codex.
setup-computer-use-body = '{ $title }' 작업에서 컴퓨터 사용을 요청했어요. 이번 응답 차례가 끝날 때까지 { $agent } 에이전트가 화면을 보고 앱에서 포인터를 움직이고 클릭하고 입력해요.

# The overlay's line while Computer use runs. $agent is Claude or Codex, $title the Task's title.
setup-computer-use-overlay-line = { $agent } 에이전트가 '{ $title }' 작업에 컴퓨터를 사용 중이에요

# Under the consent prompt. $kill_switch names the keys that stop it.
setup-computer-use-bar-note = 컴퓨터를 사용하는 동안 화면 상단에 막대가 표시돼요. 막대의 중지 버튼이나 { $kill_switch } 단축키로 종료할 수 있어요.

# Button on the consent prompt.
setup-computer-use-deny = 허용 안 함

# Button on the consent prompt.
setup-computer-use-allow = 이번에만 허용

# Hint on the overlay. $kill_switch names the keys that stop it.
setup-computer-use-overlay-hint = 중지 버튼이나 { $kill_switch } 단축키로 종료할 수 있어요.

# Button on the overlay that stops Computer use. Keep it short.
setup-computer-use-stop = 중지
