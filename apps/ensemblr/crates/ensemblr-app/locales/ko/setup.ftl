## Setup: each check's name, its pill and problem, its fix buttons, the footer's rollup, and the wizard's two project dialogs (Clone GitHub repo, Create Project).

# A setup check's name, in Setup, Diagnostics and the wizard.
# Same as English.
setup-name-config = config.json
setup-name-store = Ensemblr 데이터 저장소
setup-name-root = 루트 폴더
setup-name-shell = 로그인 셸
setup-name-keyring = 키링
# Same as English.
setup-name-git = Git
# Same as English.
setup-name-linear = Linear

# The name of Ensemblr's built-in test agent, shown where a Harness is named.
setup-harness-fake = 테스트 에이전트

# A check's state, as its pill says it. Keep each pill short.
setup-state-pending = 확인하지 않음
setup-state-running = 확인 중
setup-state-passed = 준비됨
setup-state-failed = 해결 필요

# A check's problem in a pill's few words, the same in Setup, Diagnostics and the wizard. Keep each short.
setup-word-config-unparseable = 읽을 수 없음
setup-word-root = 사용할 수 없음
setup-word-root-shared = 사용 중인 폴더
setup-word-shell-fallback = 기본 PATH
setup-word-low-disk = 공간 부족
setup-word-keyring-unavailable = 응답 없음
setup-word-keyring-fallback = 파일에 저장됨
setup-word-not-installed = 설치되지 않음
setup-word-git-old = 워크트리를 지원하기에 버전이 낮음
setup-word-not-signed-in = 로그인하지 않음
setup-word-not-connected = 연결되지 않음
setup-word-linear-reconnect = 다시 로그인해야 함
setup-word-timed-out = 응답 없음
setup-word-exited = 실패

# A Harness check's problem in a pill's few words. Keep each short.
setup-word-harness-not-executable = 실행할 수 없음
setup-word-harness-version-unreadable = 버전을 알 수 없음
setup-word-harness-no-models = 모델 없음

# A Harness that runs on a version older than any Ensemblr was tested with: muted, the same words in Setup, Diagnostics and Settings › Harnesses.
setup-untested = 작동함 · 테스트하지 않은 버전

# The tooltip of the small mark beside a Harness whose version is newer than any Ensemblr was tested with. Reassuring: the Harness is Ready.
setup-newer = Ensemblr에서 테스트한 버전보다 최신 버전이에요. 정상적으로 작동할 것으로 예상되지만, 일부 새로운 기능은 Ensemblr에서 완전히 지원되지 않을 수 있어요.

# A Harness that answered but whose models couldn't be read, under its name in Setup and on the onboarding card.
setup-models-unreadable = 응답은 받았지만 Ensemblr가 모델 목록을 읽지 못했어요.
# The pill of that Harness: quiet, as the footer says it. Keep it short.
setup-models-unreadable-state = 모델을 읽을 수 없음
# What Check again does for it, the line after that sentence.
setup-models-unreadable-next = '다시 확인'을 누르면 모델 목록을 다시 요청해요.

# The line over a sign-in command for a Workspace on another Environment, whose daemon this computer's Sign in can't reach. $environment is the Environment's name.
setup-run-on = { $environment }에서 다음을 실행하세요.

# What a check that passed found, when it says nothing else.
setup-passed-config = 문제없이 읽었어요.
setup-passed-store = 열렸어요.
setup-passed-root = Ensemblr가 복제한 저장소와 워크스페이스를 여기에 저장할 수 있어요.
setup-passed-shell = 모든 에이전트에 로그인 셸의 PATH를 전달해요.
setup-passed-keyring = 시크릿은 시스템 키링에 저장돼요.
setup-passed-installed = 설치됐어요.
setup-passed-harness = 설치하고 로그인했어요.
setup-passed-linear = 연결됐어요.

# What a pending check waits for.
setup-pending-later = 이후 버전에서 제공해요.
setup-pending-not-checked = 아직 확인하지 않았어요.

# What a check that warns or fails found. $line and $column say where config.json stopped reading.
setup-problem-config-unparseable = config.json의 { $line }행 { $column }열을 읽을 수 없어요. 오류를 고칠 때까지 마지막으로 읽을 수 있었던 사본을 사용해요.
# $dirs names the managed folders, such as "repos/ and workspaces/"; $count is how many there are.
setup-problem-root-shared = 이미 항목이 있는 위치 { $count }곳: { $dirs }. 다른 Ensemblr 사본이 이 폴더를 사용 중일 수 있어요.
setup-problem-shell-fallback = 로그인 셸의 PATH를 읽지 못해 에이전트에 Ensemblr의 PATH를 전달해요.
# $free is a size such as "1.5 GB".
setup-problem-low-disk = Ensemblr 데이터 저장소의 여유 공간이 { $free }밖에 없어요.
setup-problem-keyring-unavailable = 시스템 키링이 응답하지 않아요.
setup-problem-keyring-fallback = 선택한 설정에 따라 시크릿을 Ensemblr 자체 파일에 저장해요.
# $version is the installed Git version; $major and $minor the oldest one that works.
setup-problem-git-old = Git { $version } 버전은 { $major }.{ $minor }보다 낮아서 하위 워크트리를 루트에 병합할 수 없어요.
setup-problem-git-missing = Git이 설치되지 않았어요. Ensemblr에서 워크스페이스를 사용하려면 Git이 필요해요.
setup-problem-linear-not-connected = 연결된 Linear 계정이 없어요.
setup-problem-linear-reconnect = Linear 계정 { $count }개를 다시 연결해야 해요.
setup-problem-timed-out = 10초 안에 응답하지 않았어요.
# $status is the exit status of the check's command.
setup-problem-exited = 점검 명령이 실패했어요(상태 코드 { $status }).
setup-problem-exited-unknown = 점검을 실행할 수 없어요.

# A Harness check's problem, as a sentence.
setup-harness-problem-not-installed = 설치되지 않았어요.
# $path is where Ensemblr looked for the program.
setup-harness-problem-not-executable = { $path } 경로의 프로그램을 실행할 수 없어요.
setup-harness-problem-version-unreadable = 실행됐지만 버전 정보가 없어요.
setup-harness-problem-not-signed-in = 로그인하지 않았어요.
setup-harness-problem-no-models = Ensemblr에서 실행할 수 있는 모델이 없어요.
setup-harness-problem-probe-timed-out = 제한 시간 내에 응답하지 않았어요.
setup-harness-problem-untested = { $version } 버전은 아직 Ensemblr에서 테스트하지 않았어요.

# A Harness older than Ensemblr can run, under its name. version: the oldest that works.
setup-harness-problem-too-old = Ensemblr를 쓰려면 { $version } 버전 이상이 필요해요.

# The managed folders, named, when there are none.
setup-managed-none = 폴더
# The managed folders, named, when there are two or more. $rest is the earlier names joined by commas, $last the final name.
setup-managed-list = { $rest } 및 { $last }

# A fix's button: runs a command the user copies. Keep it short.
setup-fix-run-in-terminal = 터미널에서 실행
# Says where a sign-in's terminal opened. $workspace is the Workspace's name.
setup-fix-terminal-started = 로그인을 마치려면 '{ $workspace }'의 독을 열어 주세요.
# A fix's button: opens a page of instructions. Keep it short.
setup-fix-open-instructions = 지침 열기
# A fix's button; $pane is a Settings pane's name. Keep it short.
setup-fix-open-pane = { $pane } 열기
# A fix's button: opens config.json in the editor. Keep it short.
setup-fix-open-config = config.json 열기
# A fix's button: picks a program from disk. Keep it short.
setup-fix-choose-program = 프로그램 선택
# A fix's button: picks another root folder. Keep it short.
setup-fix-choose-root = 다른 폴더 선택

# The toast after a fix's command was copied.
setup-copied = 복사했어요. 터미널에서 실행한 뒤 다시 확인하세요.
# Runs one check again. Keep it short.
setup-retry = 다시 확인
# Diagnostics' one button that runs every check again. Keep it short.
setup-check-all = 모두 다시 확인
# Under a command a fix offers.
setup-run-then-check = 터미널에서 다음을 실행하고 '다시 확인'을 선택하세요.

# A fact under a check: a version. $version is the version number.
setup-fact-version = 버전 { $version }
# A fact under a check: the account a tool is signed in as.
setup-fact-account = { $account } 계정으로 로그인함

# A size in bytes; $value is a whole number.
setup-bytes-plain = { $value }바이트
# A size in a larger unit; $value is a number such as 15 or 1.5, $unit is KB, MB, GB or TB.
# Same as English.
setup-bytes-unit = { $value } { $unit }

# The footer popover's setup line while checks run.
setup-summary-checking = 설정 점검 중…
# The footer popover's setup line when everything is fine.
setup-summary-ready = 설정 및 준비 완료
# The footer popover's setup line when something deserves a look.
setup-summary-looking = 준비됨 · 확인할 항목 { $count }개
# The footer popover's setup line when no agent works.
setup-summary-not-ready = 아직 준비된 에이전트 없음

# The popover's heading over the checks.
setup-heading = 설정 점검
# Opens Settings → Diagnostics.
setup-open-diagnostics = 진단 열기
# Opens Settings.
setup-settings = 설정

# The toast after the diagnostics bundle was copied. $path is where it was saved.
setup-bundle-copied = 진단 정보 번들을 복사했어요. 저장 위치: { $path }
# Shows the saved bundle in its folder.
setup-show-in-folder = 폴더에서 보기

## The wizard's project dialogs (phase 15 §1.6).

# Its Location row.
setup-location = 위치
# Where a clone or a new project goes when no folder was chosen and the root isn't known yet.
setup-default-folder = Ensemblr의 repos 폴더
# Picks another folder. Keep it short.
setup-browse = 찾아보기
# The clone dialog's confirm button. Keep it short.
setup-clone = 저장소 복제
# Its confirm button while the clone runs. Keep it short.
setup-cloning = 복제 중…
# The clone dialog closed while its clone runs.
setup-clone-goes-on = 아직 복제 중이에요. 복제가 끝나면 첫 워크스페이스가 열려요.
# Create project closed while the Project is made.
setup-create-goes-on = 아직 프로젝트를 만드는 중이에요. 준비되면 첫 워크스페이스가 열려요.
# Recent repos while the daemon is away.
setup-recent-offline = Ensemblr가 다시 연결되면 여기에 저장소가 표시돼요.
# The row that clones what was typed. $repository is the text typed.
setup-clone-typed = { $repository } 복제
# The pill of a private repository. Keep it short.
setup-private = 비공개

# Quick start's title.
setup-quick-start-title = 프로젝트 만들기
# Quick start's one line.
setup-quick-start-note = 로컬 폴더를 만들고 새 Git 저장소를 초기화해요.
# Its name field's label.
setup-name = 프로젝트 이름
# The name field's placeholder.
# Same as English.
setup-name-placeholder = my-new-project
# Its parent folder row.
setup-parent = 상위 폴더
# The Environment picker's tooltip in the flows that add a Project.
setup-environment-tip = 프로젝트를 저장할 기기 선택
# Quick start's line when asking `gh` for the owners failed. $why is the reason `gh` gave.
setup-kept-local = 이 기기에만 저장돼요. 사유: { $why }
# Its confirm button. Keep it short.
setup-create = 만들기
# The Create button while the repository is made. Keep it short.
setup-creating = 만드는 중…
# Why an organization can't take a new repository: no access. Keep it short.
setup-blocked-no-access = 접근 권한 없음
# Why an organization can't take a new repository: only owners may. Keep it short.
setup-blocked-owners-only = 소유자만
# A GitHub account the user owns, among the owners. $login is the account.
setup-owner-you = { $login } (나)

# Same as English.
setup-name-forge-installed = { $forge ->
    [gitlab] GitLab CLI
   *[other] GitHub CLI
}

setup-name-forge-signed-in = { $forge ->
    [gitlab] GitLab 로그인
   *[other] GitHub 로그인
}

setup-word-too-old = 너무 오래됨

# $forge is the forge the CLI is for: github, gitlab or other.
setup-passed-forge-signed-in = { $forge ->
    [gitlab] GitLab에 로그인했어요.
   *[other] github.com에 로그인했어요.
}

# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-missing = { $forge ->
    [gitlab] GitLab CLI인 glab이 설치되지 않았어요. 병합 요청을 사용하려면 설치하세요.
   *[other] GitHub CLI인 gh가 설치되지 않았어요. 풀 리퀘스트를 사용하려면 설치하세요.
}

# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-signed-out = { $forge ->
    [gitlab] GitLab CLI에 로그인하지 않았어요. 병합 요청을 사용하려면 로그인하세요.
   *[other] GitHub CLI에 로그인하지 않았어요. 풀 리퀘스트를 사용하려면 로그인하세요.
}

# $hosts lists the GitLab hosts a Project needs glab to be signed in to, such as "gitlab.com, git.acme.dev".
setup-problem-glab-signed-out-hosts = GitLab CLI가 { $hosts }에 로그인하지 않았어요. 로그인해야 그곳의 병합 요청을 사용할 수 있어요.

# $minimum is the oldest glab version that works, such as 1.122.0.
setup-problem-glab-old = glab이 { $minimum }보다 오래됐어요. Ensemblr가 로그인한 계정을 읽을 수 있는 첫 버전이 { $minimum }이에요. Homebrew나 GitLab 설치 페이지에서 업데이트하세요.

# One GitLab account in a signed-in row. $user is the login, $host the host such as gitlab.com.
setup-fact-host-account = { $host }의 { $user }

# A GitLab host glab is signed in to when it didn't say the user. $host is the host.
setup-fact-host = { $host }

# A GitLab host whose token comes from the environment. $host is the host, $variable the variable's name, such as GITLAB_TOKEN.
setup-fact-host-environment = { $host }, { $variable }에서 가져옴

# The same with the login. $user is the login.
setup-fact-host-account-environment = { $host }의 { $user }, { $variable }에서 가져옴

# A fact under a forge CLI's check: its git protocol, https or ssh. $protocol is it in capitals.
setup-fact-git-protocol = Git 프로토콜 { $protocol }

# Same as English.
setup-name-kaneo = Kaneo
setup-passed-kaneo = 연결됨
setup-word-kaneo-reconnect = 다시 연결 필요
setup-word-kaneo-spec-refused = 사양 거부됨
setup-word-kaneo-unreachable = 연결할 수 없음
setup-word-kaneo-key-ambiguous = 키 중복
setup-problem-kaneo-not-connected = Kaneo는 선택 사항입니다. 설정 › 연동에서 계정을 연결하세요.
setup-problem-kaneo-reconnect = 설정 › 연동에서 Kaneo 계정을 다시 연결하세요.
setup-problem-kaneo-spec-refused = 이 Kaneo 인스턴스에 필요한 API 작업이 없습니다. v2.29.3부터 지원됩니다.
setup-problem-kaneo-unreachable = Kaneo에 연결할 수 없습니다. 주소를 확인하고 다시 시도하세요.
setup-problem-kaneo-key-ambiguous = 키 { $key }를 쓰는 Kaneo 프로젝트가 여러 개예요. 설정 › { settings-rows-repository } › { settings-pane-issues }에서 원하는 프로젝트를 고르세요.
