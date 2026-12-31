## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Ensemblr에 오신 것을 환영해요
onboarding-title-harness = 에이전트 선택
onboarding-title-linear = 트래커
onboarding-title-ready = 준비 완료

# The sentence under a step's title.
onboarding-line-welcome = 각 에이전트는 별도의 워크스페이스에서 작업해요. 어떻게 시작할까요?
onboarding-line-harness = Ensemblr는 이미 사용 중인 에이전트 프로그램을 실행해요. 하나만 설치하고 로그인하면 돼요.
onboarding-line-linear = 이슈를 작업하려면 Linear 또는 Kaneo를 연결하세요. 나중에 할 수도 있습니다.
onboarding-line-ready = 지금까지 마친 설정이에요. 나중에 설정에서 바꿀 수 있어요.

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = { $of }단계 중 { $number }단계

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $of }개 중 { $resolved }개 준비됨
# A start card's title.
onboarding-start-remote = 프로젝트 복제

onboarding-start-folder = 프로젝트 열기
onboarding-start-new = 빠른 시작
# The line under a start card's title.
onboarding-start-line-remote = GitHub, GitLab 또는 아무 git URL에서요.

onboarding-start-line-folder = 이 기기에 이미 체크아웃된 저장소를 현재 위치에서 사용해요.
onboarding-start-line-new = 새 비공개 저장소를 만들어요.
# Ready's primary button for the start picked.
onboarding-perform-remote = 프로젝트 복제

onboarding-perform-folder = 폴더 열기
onboarding-perform-new = 프로젝트 만들기

# Ready's primary button when no start was picked: finishes the wizard.
onboarding-open-ensemblr = Ensemblr 열기

# Footer button: goes back a step.
onboarding-back = 뒤로
# Footer button: defers a step.
onboarding-later = 나중에 하기
# Footer button: runs the checks again.
onboarding-check-again = 다시 확인
# Footer button: goes on.
onboarding-continue = 계속
# Welcome's one way out: finishes the wizard at once, leaving every step. Settings opens it again.
onboarding-skip = 지금은 건너뛰기

# Why Continue is off on the agent step. Sits beside "Do this later".
onboarding-blocked-harness = 먼저 에이전트 하나를 준비하세요.
# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = 아직 확인하지 않음
onboarding-state-running = 확인 중…
onboarding-state-passed = 준비됨

# What an agent card says when its program isn't there.
onboarding-no-program = PATH에서 찾을 수 없음

# A line on Muse Code's card. Settings and Harnesses are the names of the window and its pane.
onboarding-muse-training = 구독을 쓰면 보내는 내용을 Meta가 학습에 쓸 수 있어요. 설정의 하네스에서 끌 수 있어요.

# A fix's button; keep it short. Copy puts a command on the clipboard.
onboarding-fix-copy = 복사
onboarding-fix-open-guide = 가이드 열기
onboarding-fix-open-settings = 설정 열기
onboarding-fix-open-file = 파일 열기

# Linear's row name on its step.
# Same as English.
onboarding-linear = Linear
# What a disconnected Linear row says.
onboarding-linear-later = 지금 연결하거나 나중에 설정에서 연결할 수 있어요.
# Linear, connected.
onboarding-connected = 연결됨
# Linear, not connected.
onboarding-not-connected = 연결되지 않음

# A gated step's name in Ready's summary.
onboarding-summary-harness = 에이전트
# Same as English.
onboarding-summary-linear = 트래커

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = { $harness }의 준비가 끝났어요.
# Linear step resolved, in Ready's summary.
onboarding-done-linear = 연결했어요.
# Any other step resolved, in Ready's summary.
onboarding-done-other = 설정했어요.

# Ready's title while no agent can start yet.
onboarding-almost-ready = 거의 다 됐어요

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = 에이전트 하나를 설치하고 로그인해야 에이전트를 시작할 수 있어요.
onboarding-consequence-pull-requests = gh 또는 glab을 설치하고 로그인해야 풀 리퀘스트와 병합 요청을 사용할 수 있어요.
onboarding-consequence-issues = 작업 공간이 Linear 또는 Kaneo 이슈에 연결되지 않습니다.

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = 열기

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Linear를 연결하기 전에 설정에서 시크릿 저장소를 선택하세요.

onboarding-title-forge = Git 호스팅 연결

onboarding-line-forge = Ensemblr는 git과 함께 GitHub에는 gh, GitLab에는 glab을 사용해 저장소를 복제하고 워크스페이스에서 풀 리퀘스트나 병합 요청을 열어요. 설치하고 로그인한 호스팅이 하나만 있으면 돼요.

# Why Continue is off on the forge step.
onboarding-blocked-forge = 먼저 git을 설치한 다음 gh 또는 glab을 설치하고 로그인하세요.

onboarding-summary-forge = Git 호스팅

# Forge step resolved, in Ready's summary. $forge is the forge that is ready: github, gitlab, or other when both.
onboarding-done-forge = { $forge ->
    [github] GitHub 준비가 끝났어요.
    [gitlab] GitLab 준비가 끝났어요.
   *[other] GitHub와 GitLab 준비가 끝났어요.
}

# The forge step's button that opens a forge the user doesn't use, to set it up on purpose. $forge is github, gitlab or other.
onboarding-forge-set-up-too = { $forge ->
    [github] GitHub도 설정하기
    [gitlab] GitLab도 설정하기
   *[other] 다른 서비스도 설정하기
}
