## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = Ensemblr 0.2에서 이동

# Closes the review.
cutover-close = 닫기

# Copies the review as a text report.
cutover-copy-report = 보고서 복사

# Button that runs the reviewed plan.
cutover-run = 전환 실행

# Leaves a review with nothing left to run.
cutover-done = 완료

# Shown while the old installation is scanned.
cutover-scanning = 기존 설치 확인 중…

# Shown while the plan runs.
cutover-applying = 검토한 항목 이동 중…

# Headline when the plan is ready.
cutover-ready = 이동 준비 완료

# Explains the ready plan.
cutover-ready-detail = 아래 항목을 모두 검토해 주세요. 전환을 실행하면 이 계획대로 이동해요. 원본이 변경되면 Ensemblr는 쓰기 전에 중지해요.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = 계속하려면 Ensemblr 0.2를 종료해 주세요.

# Explains the blocked state.
cutover-blocked-detail = 이전 앱과 데몬을 종료하면 Ensemblr가 다시 확인해요.

# Headline when there is nothing to move.
cutover-empty = 이동할 항목 없음

# Explains the empty state.
cutover-empty-detail = Ensemblr 0.2 폴더에서 프로젝트, 워크스페이스 또는 재개 가능한 세션을 찾지 못했어요.

# Headline when the scan failed.
cutover-failed = Ensemblr가 기존 설치를 확인하지 못했어요.

# Headline after the plan ran.
cutover-applied = 전환 완료

# Headline when everything was already moved.
cutover-repeated = 모든 항목이 이미 이동되어 있어요

# Button that scans again.
cutover-try-again = 다시 확인

# Why a ready plan can't run yet, beside its button.
cutover-only-release = 릴리스 빌드에서만 전환을 실행할 수 있어요.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Ensemblr 데몬을 기다리고 있어요.

# How to go back to Ensemblr 0.2 after cutover.
cutover-rollback = Ensemblr 0.2의 파일은 그대로 남아 있어요. 이전 버전으로 돌아가려면 현재 Ensemblr를 종료하고 0.2를 다시 열어 주세요.

# The place items move from; a product name.
# Same as English.
cutover-source = Ensemblr 0.2

# The place items move to: this Release build; a channel name.
cutover-destination = 릴리스

# Summary row label.
cutover-projects = 프로젝트

# Summary row label.
cutover-workspaces = 워크스페이스

# Summary row label.
cutover-sessions = 재개 가능한 세션

# Summary row label: items left behind.
cutover-skipped = Ensemblr 0.2에 남김

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = 이동하지 않음

# A row's verdict before a run: the item will be moved.
cutover-adopt = 이동 예정

# A row's verdict once cutover ran.
cutover-adopted = 이동됨

# A row's verdict: the item is already here.
cutover-already-present = 이미 있음

# The summary's labels, read after their number: "3 will move".
cutover-already-present-count = 이미 있음

cutover-skipped-count = 0.2에 남김

# The summary's two rows: what the scan found, and what happens to it.
cutover-found = 발견

cutover-outcome = 결과

cutover-not-migrated-count = 이동하지 않음

# The summary's label for moved items, after a run: "3 moved".
cutover-adopt-count-moved = 이동됨

# The summary's label for items that will move, before a run: "3 will move".
cutover-adopt-count-will = 이동 예정

# The noun after a number of Projects in the summary; singular.
cutover-project-one = 프로젝트

# The noun after a number of Projects in the summary; plural.
cutover-project-other = 프로젝트

# The noun after a number of Workspaces in the summary; singular.
cutover-workspace-one = 워크스페이스

# The noun after a number of Workspaces in the summary; plural.
cutover-workspace-other = 워크스페이스

# The noun after a number of resumable Sessions in the summary; singular.
cutover-session-one = 재개 가능한 세션

# The noun after a number of resumable Sessions in the summary; plural.
cutover-session-other = 재개 가능한 세션

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = 프로젝트 { $projects }개, 워크스페이스 { $workspaces }개, 재개 가능한 세션 { $sessions }개를 옮겼어요.

# A kind of data cutover doesn't move.
cutover-not-migrated-board = 보드의 열과 순서
cutover-not-migrated-pins = 고정된 워크스페이스
cutover-not-migrated-chat-tabs = 열린 채팅 탭과 순서
cutover-not-migrated-ui-preferences = 창 및 인터페이스 설정

# One kind of data not moved, whose count Ensemblr 0.2 never kept; singular. Shown after a number of kinds.
cutover-not-counted-one = 유형 더 이동하지 않음, 항목 수 알 수 없음

# The same, plural.
cutover-not-counted-other = 유형 더 이동하지 않음, 항목 수 알 수 없음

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
