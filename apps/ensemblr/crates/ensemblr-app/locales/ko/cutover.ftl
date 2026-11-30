## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = Ensemblr 0.2에서 이동

# Closes the review.
cutover-close = 나중에

# Copies the review as a text report.
cutover-copy-report = 보고서 복사

# Button that runs the reviewed plan.
cutover-run = 적용

# Leaves a review with nothing left to run.
cutover-done = 완료

# Shown while the old installation is scanned.
cutover-scanning = 기존 설치 확인 중…

# Shown while the plan runs.
cutover-applying = 추가 중…

# Headline when the plan is ready.
cutover-ready = 추가 준비 완료

# Explains the ready plan.
cutover-ready-detail = 적용하기 전에 아래 계획을 검토하세요. 변경 사항이 있으면 새 계획부터 검토하세요.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Ensemblr 0.2가 아직 실행 중입니다

# Explains the blocked state.
cutover-blocked-detail = Ensemblr 0.2를 종료한 뒤 다시 확인하세요.

# Headline when there is nothing to move.
cutover-empty = 추가할 항목 없음

# Explains the empty state.
cutover-empty-detail = 이 계획을 적용해 이 폴더의 검토를 마칠 수 있습니다.

# Headline when the scan failed.
cutover-failed = Ensemblr가 검토를 마치지 못했습니다

# Headline after the plan ran.
cutover-applied = 검토 완료

# Headline when everything was already moved.
cutover-repeated = 새로 가져온 프로젝트, 워크스페이스 또는 세션이 없습니다.

# Button that scans again.
cutover-try-again = 다시 확인

# Why a ready plan can't run yet, beside its button.
cutover-only-release = 설치된 Ensemblr에서만 이 작업을 할 수 있습니다.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Ensemblr 데몬을 기다리고 있어요.

# Summary row label.
cutover-projects = 프로젝트

# Summary row label.
cutover-workspaces = 워크스페이스

# Summary row label.
cutover-sessions = 재개 가능한 세션

# Summary row label: items left behind.
cutover-skipped = Ensemblr 0.2에 남김

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = 가져오지 않는 항목

# A row's verdict before a run: the item will be moved.
cutover-adopt = 추가 예정

# A row's verdict once cutover ran.
cutover-adopted = 추가됨

# A row's verdict: the item is already here.
cutover-already-present = 이미 있음

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = 프로젝트 { $projects }개, 워크스페이스 { $workspaces }개, 재개 가능한 세션 { $sessions }개를 추가했습니다.

# A kind of data cutover doesn't move.
cutover-not-migrated-board = 보드의 열과 순서
cutover-not-migrated-pins = 고정된 워크스페이스
cutover-not-migrated-chat-tabs = 열린 채팅 탭과 순서
cutover-not-migrated-ui-preferences = 창 및 인터페이스 설정

# A row's count when Ensemblr 0.2 kept none.
cutover-observed-unknown = Ensemblr 0.2에서 집계하지 않음

# A row's count in Ensemblr 0.2. { $count } is a number.
cutover-observed-count = Ensemblr 0.2에서 { $count }개 발견

# Why an item is left in Ensemblr 0.2.
cutover-skip-unsafe-path = 안전하지 않은 경로
cutover-skip-missing = 경로가 더 이상 없음
cutover-skip-not-directory = 폴더가 필요해요
cutover-skip-not-repository = 지원하는 Git 저장소가 없어요
cutover-skip-broken-worktree = 손상된 Git 워크트리
cutover-skip-branch-collision = 다른 워크스페이스에서 이미 사용하는 브랜치
cutover-skip-session-collision = 세션이 이미 다른 워크스페이스에 속해 있어요
cutover-skip-malformed-config = 설정을 안전하게 읽을 수 없어요

# A Harness's name; product names, keep as is.
# Same as English.
cutover-harness-claude-code = Claude Code
# Same as English.
cutover-harness-codex = Codex
# Same as English.
cutover-harness-pi = Pi
cutover-harness-fake = 테스트 에이전트

# A skipped item 0.2's files don't name.
cutover-unreadable-item = 읽을 수 없는 항목

# Heading for confirming the suggested root folder.
cutover-root-title = 루트 폴더 확인

# Why the folder needs confirmation.
cutover-root-detail = Ensemblr 0.2에서 사용하는 폴더를 확인하세요. 다른 폴더를 선택해도 0.2는 기존 위치를 계속 사용합니다.

# Explains why the folder picker is unavailable.
cutover-environment-root = 환경 변수가 이 폴더를 지정합니다.

# What Apply changes and what to close before continuing.
cutover-before-apply = 적용을 선택하면 변경이 시작됩니다. Ensemblr는 0.2의 데이터베이스와 워크스페이스 파일을 그대로 둡니다. 계속하려면 Ensemblr 0.2를 종료하세요.

# Explains which root Ensemblr uses after Apply.
cutover-root-after-apply = 가져올 항목이 없어도 적용하면 Ensemblr가 이 폴더를 루트 폴더로 사용합니다.
cutover-fixed-root-recovery = Ensemblr가 이 루트 폴더를 사용할 수 없습니다. 폴더를 지정하는 환경 변수를 변경한 뒤 Ensemblr와 데몬을 다시 시작하세요.

# Confirms the proposed folder and checks it.
cutover-confirm-root = 폴더 확인

# Opens the folder picker.
cutover-change-root = 다른 폴더 선택

# Returns to the root selection step.
cutover-review-root = 폴더 변경

# The proposed folder does not exist.
cutover-root-missing = Ensemblr가 이 폴더를 찾지 못했습니다. 확인하기 전에 폴더를 복원하세요.

# The confirmed folder was replaced during Apply.
cutover-root-changed = 적용 중에 폴더가 바뀌었습니다.

# Some evidence about the old installation could not be read.
cutover-evidence = Ensemblr가 0.2 설치의 일부를 확인하지 못했습니다. 폴더를 확인해 가져올 수 있는 항목을 살펴보세요.

# Recovery when some of the requested changes may already be in place.
cutover-review-again = 일부 변경 사항은 이미 반영되었을 수 있습니다. 안전하게 다시 확인하고 새 계획을 검토할 수 있습니다.
cutover-root-interrupted = 일부 변경 사항이 이미 적용되었을 수 있습니다. 폴더를 확인하고 새 계획을 검토하세요. 계속하기 전에 Ensemblr 0.2를 종료하세요. 0.2의 데이터베이스와 워크스페이스 파일은 그대로 유지됩니다.

# Opens the confirmation for turning off future offers.
cutover-decline = 다시 제안하지 않기

# Heading of the permanent decline confirmation.
cutover-decline-title = 이 검토를 다시 제안하지 않도록 할까요?

# Explains how to open the review manually after declining.
cutover-decline-detail = 앱 메뉴나 명령 팔레트에서 ‘Ensemblr 0.2에서 이동…’을 선택하면 언제든 열 수 있습니다.

# Turns off future offers.
cutover-decline-confirm = 다시 제안하지 않기

# Closes the permanent decline confirmation.
cutover-cancel = 취소

# Heading of the settings section.
cutover-settings = 설정

# The same settings file is already in use.
cutover-settings-shared = 두 버전은 같은 설정 파일을 사용합니다. 기존 설정이 이미 적용되어 있습니다.
cutover-settings-source = Ensemblr 0.2의 설정 파일
cutover-settings-destination = 이 버전의 설정 파일

# Explains why imported executable settings need review.
cutover-settings-run-later = 가져온 스크립트, 명령, 실행 파일 경로는 나중에 실행에 사용될 수 있습니다. 적용하기 전에 값을 확인하세요.

# Heading for settings that will be imported.
cutover-settings-imported = 가져올 설정

# Heading for settings already set in the destination.
cutover-settings-kept = 이미 설정된 항목

# Heading for settings the plan will skip.
cutover-settings-skipped = 건너뛸 설정

# A managed setting needs separate setup.
cutover-settings-managed = 관리되는 설정입니다. 이 버전에서 별도로 설정하세요.

# This version cannot use the value.
cutover-settings-invalid = 이 버전에서는 이 값을 사용할 수 없습니다.

# An existing setting conflicts with the proposed value.
cutover-settings-conflict = 이미 사용 중인 설정과 충돌합니다.

# Counts of Projects, Workspaces and resumable Sessions found.
cutover-found-summary = { $projects } { $projects ->
        [one] 프로젝트
       *[other] 프로젝트
    } · { $workspaces } { $workspaces ->
        [one] 워크스페이스
       *[other] 워크스페이스
    } · { $sessions } { $sessions ->
        [one] 재개 가능한 세션
       *[other] 재개 가능한 세션
    }

# Counts by outcome before or after Apply.
cutover-outcome-summary = { $adopt } { $tense ->
        [applied] 추가됨
       *[review] 추가 예정
    } · { $present } 이미 있음 · { $skipped } 0.2에 남김 · { $omitted } 가져오지 않음{ $unknown ->
        [0] { "" }
        [one] { " · " }{ $unknown } 유형 더 가져오지 않음, 항목 수 알 수 없음
       *[other] { " · " }{ $unknown } 유형 더 가져오지 않음, 항목 수 알 수 없음
    }

# Heading for settings imported by Apply.
cutover-settings-imported-done = 가져온 설정

# Heading for settings skipped by Apply.
cutover-settings-skipped-done = 건너뛴 설정
