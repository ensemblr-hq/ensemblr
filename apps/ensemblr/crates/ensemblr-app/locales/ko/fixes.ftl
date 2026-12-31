## Install and Sign-in fixes: their buttons, the line under them, what a run in progress says and how a failure reads.

# The main button of an Install. Keep it short.
fixes-install = 설치

# The main button of an install, when the program is there but too old.
fixes-update = 업데이트
# The main button of a Sign-in. Keep it short.
fixes-sign-in = 로그인
# The main button of a Sign-in the user already has. Keep it short.
fixes-sign-in-again = 다시 로그인
# The button of Claude Code's second way to sign in: an Anthropic Console account.
fixes-use-console = Console 계정 사용
# Ends a run. Keep it short.
fixes-stop = 중지
# Starts a failed run again. Keep it short.
fixes-try-again = 다시 시도
# Clears a failed run. Keep it short.
fixes-dismiss = 닫기
# Opens the page the code goes to. Keep it short.
fixes-open-page = 페이지 열기
# Under a failure's last lines; a command in a terminal follows.
fixes-run-yourself = 터미널에서도 실행할 수 있어요
# Over a code to type on a page; the code follows.
fixes-code-head = 페이지에 이 코드를 입력해 주세요
# The empty output of a run that printed nothing yet.
fixes-no-output = 아직 출력이 없어요.
# The account a Harness is signed in as. $account is its name.
fixes-signed-in-as = { $account } 계정으로 로그인됨

# The button of a way that isn't the first. $from names the package manager or the place the daemon uses.
fixes-use-from = { $from } 사용

# What a run says while it goes on: Git's installer is open in a window.
fixes-working-git-installer = macOS 설치 프로그램을 기다리고 있어요. 열린 창에서 설치를 완료해 주세요.
# What an install run says while it goes on.
fixes-working-installing = 설치 중…
# What an update of a program that is too old says while it goes on.
fixes-working-updating = 업데이트 중…
# What a sign-in run says before the browser opens.
fixes-working-starting-sign-in = 로그인 시작 중…
# What a sign-in run says while it waits for the browser.
fixes-working-finish-signing-in = 브라우저에서 로그인을 완료해 주세요.
# The same, for a named program. $name is the Harness's name or GitHub.
fixes-working-finish-signing-in-to = 브라우저에서 { $name } 로그인을 완료해 주세요.

# The line under a way's buttons: Git's install opens Apple's installer.
fixes-says-install-git = Apple의 Command Line Tools 설치 프로그램을 열어요
# The line under a way's buttons: a Harness through Homebrew. $cask is the cask's name.
fixes-says-install-harness-homebrew = Homebrew의 { $cask } 캐스크를 실행해요
# The line under a way's buttons: Codex's own installer.
fixes-says-install-codex = chatgpt.com의 OpenAI 설치 프로그램을 실행해요
# What Install does for Muse Code: whose installer it runs, and from where.
fixes-says-install-muse = dev.meta.ai의 Meta 설치 프로그램을 실행해요
# The line under a way's buttons: Claude Code's own installer.
fixes-says-install-claude-code = claude.ai의 Anthropic 설치 프로그램을 실행해요
# The line under a way's buttons: another Harness's own installer. $harness is its name.
fixes-says-install-harness = { $harness } 설치 프로그램을 실행해요
# The line under a way's buttons: Claude Code's Console sign-in.
fixes-says-sign-in-console = Anthropic Console 계정으로 로그인해요. 구독은 사용하지 않아요
# The line under a way's buttons: a Harness's sign-in. $harness is its name.
fixes-says-sign-in-harness = 브라우저에서 { $harness } 로그인 페이지를 열어요

# What Sign in does for Muse Code: a code shows here, and the user enters it on Meta's page.
fixes-says-sign-in-muse = Meta 페이지에 입력할 코드를 보여 줘요

# The line under a way's buttons: a forge's CLI through Homebrew. $forge is the forge: github, gitlab or other.
fixes-says-install-forge-homebrew = { $forge ->
    [gitlab] Homebrew의 glab 포뮬러를 실행해요
   *[other] Homebrew의 gh 포뮬러를 실행해요
}

# The line under a way's buttons: a forge's CLI from its releases. $forge is the forge: github, gitlab or other.
fixes-says-install-forge = { $forge ->
    [gitlab] GitLab 릴리스에서 glab을 다운로드하고 서명을 확인해요
   *[other] GitHub 릴리스에서 gh를 다운로드하고 서명을 확인해요
}

# The line under a way's buttons: a forge's CLI sign-in. $forge is the forge: github, gitlab or other.
fixes-says-sign-in-forge = { $forge ->
    [gitlab] 브라우저에서 GitLab CLI 로그인 페이지를 열어요
   *[other] 브라우저에서 GitHub CLI 로그인 페이지를 열어요
}

# The line over one GitLab host's sign-in command in Setup. $host is the host, such as gitlab.com.
fixes-sign-in-host = { $host }에 로그인

# The tooltip of Run in a terminal on a GitLab host's sign-in: glab asks how to sign in there, so Ensemblr never sees the token.
fixes-says-sign-in-terminal = glab 로그인 명령이 입력된 터미널을 열어요. 브라우저, 코드, 토큰 중 무엇을 쓸지는 거기서 고르세요.

# Under a GitLab sign-in command while no Workspace is open to run it in.
fixes-terminal-needs-workspace = 명령을 복사해 직접 터미널에서 실행하거나, 이 컴퓨터의 워크스페이스를 열어 여기서 실행하세요.
