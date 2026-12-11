## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Ensemblr에 오신 것을 환영해요
onboarding-title-harness = 에이전트 선택
onboarding-title-linear = Linear 연결
onboarding-title-ready = 준비 완료

# The sentence under a step's title.
onboarding-line-welcome = 각 에이전트는 별도의 워크스페이스에서 작업해요. 어떻게 시작할까요?
onboarding-line-harness = Ensemblr는 이미 사용 중인 에이전트 프로그램을 실행해요. 하나만 설치하고 로그인하면 돼요.
onboarding-line-linear = 선택 사항이에요. 연결하면 에이전트가 담당 이슈를 읽고 진행 상태를 바꿀 수 있어요.
onboarding-line-ready = 지금까지 마친 설정이에요. 나중에 설정에서 바꿀 수 있어요.

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = { $of }단계 중 { $number }단계

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $of }개 중 { $resolved }개 준비됨

onboarding-start-folder = 프로젝트 열기
onboarding-start-new = 빠른 시작

# The line under a start card's title.
onboarding-start-line-github = 내 저장소를 복제하거나 URL로 다른 저장소를 복제해요.
onboarding-start-line-folder = 이 기기에 이미 체크아웃된 저장소를 현재 위치에서 사용해요.
onboarding-start-line-new = 새 비공개 저장소를 만들어요.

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
onboarding-summary-linear = Linear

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
# $forge is the forge picked on the forge step: github, gitlab, or other when both.
onboarding-consequence-pull-requests = { $forge ->
    [github] GitHub에 로그인해야 풀 리퀘스트를 사용할 수 있어요.
    [gitlab] GitLab에 로그인해야 병합 요청을 사용할 수 있어요.
   *[other] GitHub와 GitLab에 로그인해야 풀 리퀘스트와 병합 요청을 사용할 수 있어요.
}
onboarding-consequence-issues = 워크스페이스를 Linear 이슈에 연결할 수 없어요.

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = 열기

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Linear를 연결하기 전에 설정에서 시크릿 저장소를 선택하세요.

onboarding-title-forge = { $forge ->
    [github] GitHub 설정
    [gitlab] GitLab 설정
   *[other] GitHub와 GitLab 설정
}

onboarding-line-forge = { $forge ->
    [github] Ensemblr는 git과 gh로 저장소를 복제하고 워크스페이스에서 풀 리퀘스트를 열어요. 두 프로그램을 모두 설치하고 gh에 로그인하세요.
    [gitlab] Ensemblr는 git과 glab으로 저장소를 복제하고 워크스페이스에서 병합 요청을 열어요. 두 프로그램을 모두 설치하고 glab에 로그인하세요.
   *[other] Ensemblr는 git, gh, glab으로 저장소를 복제하고 워크스페이스에서 풀 리퀘스트와 병합 요청을 열어요. 모두 설치하고 로그인하세요.
}

# The forge step's question, over its choice.
onboarding-forge-label = 저장소는 어디에 있나요?

# The forge step's choices: the forge to set up. "Both" sets up GitHub and GitLab.
# Same as English.
onboarding-forge-github = GitHub

# Same as English.
onboarding-forge-gitlab = GitLab

onboarding-forge-both = 둘 다

# A start card's title. $forge is the forge picked on the forge step: github, gitlab, or other when none or both.
onboarding-start-forge = { $forge ->
    [github] GitHub 프로젝트 열기
    [gitlab] GitLab 프로젝트 열기
   *[other] 호스팅된 프로젝트 열기
}

# Ready's primary button for the start picked. $forge is the forge picked on the forge step: github, gitlab, or other when both.
onboarding-perform-forge = { $forge ->
    [github] GitHub 프로젝트 열기
    [gitlab] GitLab 프로젝트 열기
   *[other] 프로젝트 복제
}

# Why Continue is off on the forge step. $forge is the forge picked: github, gitlab, or other when both.
onboarding-blocked-forge = { $forge ->
    [github] 먼저 git과 gh를 설치하고 GitHub에 로그인하세요.
    [gitlab] 먼저 git과 glab을 설치하고 GitLab에 로그인하세요.
   *[other] 먼저 git, gh, glab을 설치하고 GitHub와 GitLab에 로그인하세요.
}

onboarding-summary-forge = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] GitHub와 GitLab
}

# Forge step resolved, in Ready's summary.
onboarding-done-forge = 로그인했어요.
