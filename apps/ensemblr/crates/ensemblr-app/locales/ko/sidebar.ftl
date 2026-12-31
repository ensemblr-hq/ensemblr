## The sidebar's words: the nav, the rows' accessible names, the footer's health phrases, and the dialogs its rows open (phase 7, Builder B).

# The raised button at the top, and its menu's other two ways to add a Project (Open project… is [`OPEN_PROJECT`]).
sidebar-new-project = 새 프로젝트
# Open repository: clones from GitHub, GitLab or any git address.
sidebar-open-hosted-project = 저장소 열기…
# Quick start.
sidebar-quick-start = 빠른 시작…
# The search button's tooltip.
sidebar-search = 프로젝트 및 워크스페이스 검색
# The filter field's placeholder.
sidebar-filter-placeholder = 프로젝트 및 워크스페이스 필터링
# The nav's rows.
sidebar-board = 보드
# History.
sidebar-history = 기록
# The Issues view, while a tracker account is connected.
# Same as English.
sidebar-issues = 이슈
# Needs you.
sidebar-needs-you = 응답 필요
# The pinned group's header.
sidebar-pinned = 고정됨
# The Projects' header, below the pinned group.
sidebar-projects = 프로젝트
# A Project header's + button's tooltip, naming the Project it adds to.
sidebar-new-in = { $project }에 새 워크스페이스 만들기
# A row's menu button.
sidebar-row-menu = 더 보기
# The empty sidebar.
sidebar-no-projects = 아직 프로젝트가 없어요.
# Its action.
sidebar-open-project = 프로젝트 열기
# New project's menu item that opens a folder.
sidebar-open-project-item = 프로젝트 열기…
# The folder picker's button.
sidebar-open-project-prompt = 열기
# A filter that matches nothing.
sidebar-no-matches = 일치하는 프로젝트나 워크스페이스가 없어요.
# The footer's help button.
sidebar-shortcuts = 키보드 단축키
# The rename dialog.
sidebar-rename-title = 워크스페이스 이름 바꾸기
# Its button.
sidebar-rename = 이름 바꾸기
# Its note: what follows the name.
sidebar-rename-note = 이 워크스페이스가 만든 브랜치도 새 이름을 따라요.
# The archive dialog's title.
sidebar-archive-title = { $name } 워크스페이스를 보관할까요?
# Its body.
sidebar-archive-body = 워크트리를 제거해요. 작업 내용은 기록에 남아 복원할 수 있어요. Git이 무시하는 파일은 .context와 ‘복사할 파일’에 해당하는 파일을 빼고 삭제돼요.
# Its button.
sidebar-archive = 보관
# The delete dialog's title.
sidebar-delete-title = { $name } 워크스페이스를 삭제할까요?
# Its body.
sidebar-delete-body = 보관된 작업, 워크트리, 이 워크스페이스가 만든 브랜치를 영구 삭제해요.
# Its button.
sidebar-delete = 삭제
# A Harness's name. Case: claude-code.
# Same as English.
sidebar-harness-claude-code = Claude Code
# A Harness's name. Case: codex.
# Same as English.
sidebar-harness-codex = Codex
# A Harness's name. Case: pi.
# Same as English.
sidebar-harness-pi = Pi
# Muse Code's name.
# Same as English.
sidebar-harness-muse = Muse Code
# A Harness's name. Case: fake.
sidebar-harness-fake = 테스트 에이전트
# What a mark says to a screen reader and in its tooltip. Case: idle.
sidebar-mark-name-idle = 대기 중
# What a mark says to a screen reader and in its tooltip. Case: working.
sidebar-mark-name-working = 작업 중
# What a mark says to a screen reader and in its tooltip. Case: needs-approval.
sidebar-mark-name-needs-approval = 승인 필요
# What a mark says to a screen reader and in its tooltip. Case: needs-answer.
sidebar-mark-name-needs-answer = 질문에 답변 필요
# What a mark says to a screen reader and in its tooltip. Case: needs-password.
sidebar-mark-name-needs-password = 비밀번호 입력 필요
# What a mark says to a screen reader and in its tooltip. Case: needs-review.
sidebar-mark-name-needs-review = 계획 검토 필요
# What a mark says to a screen reader and in its tooltip. Case: needs-notification.
sidebar-mark-name-needs-notification = 에이전트의 메시지 확인 필요
# What a mark says to a screen reader and in its tooltip. Case: finished.
sidebar-mark-name-finished = 완료 · 읽지 않음
# A Workspace mark's tooltip for a failed Session: its `session`'s name ahead of what `said` says.
# Same as English.
sidebar-session-failed = { $session }: { $said }
# Where a Workspace's branch and pull request stand, in words. $forge is `github`, `gitlab` or `other`: a merge request on GitLab, a pull request elsewhere. $number is its number.
sidebar-git-name-number = { $forge ->
    [gitlab] 병합 요청 !{ $number }
   *[other] 풀 리퀘스트 #{ $number }
}
# What a Workspace's pull request is called before its number is known. $forge is `github`, `gitlab` or `other`.
sidebar-git-name-pull-request = { $forge ->
    [gitlab] 병합 요청
   *[other] 풀 리퀘스트
}
# Where a Workspace's branch and pull request stand, in words. Case: branch. $forge is `github`, `gitlab` or `other`.
sidebar-git-name-branch = { $forge ->
    [gitlab] 아직 병합 요청 없음
   *[other] 아직 풀 리퀘스트 없음
}
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-draft = { $pr } · 초안
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-open = { $pr } 열림
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-checking = { $pr } 열림 · 검사 실행 중
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-failing = { $pr } 열림 · 검사 실패
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-conflicting = { $pr } 열림 · 기준 브랜치와 충돌
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-ready = { $pr } 열림 · 병합 가능
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-merged = { $pr } 병합됨
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-closed = { $pr } 닫힘
# Where a Workspace's branch and pull request stand, in words. Case: done.
sidebar-git-name-done = 보관됨
# The footer's phrase and each popover line's. Case: ready.
sidebar-health-ready = 준비됨
# The footer's phrase and each popover line's. Case: checking.
sidebar-health-checking = 에이전트 확인 중
# The footer's phrase and each popover line's. Case: connecting.
sidebar-health-connecting = 연결 중
# The footer's phrase and each popover line's. Case: unreachable.
sidebar-health-unreachable = 데몬이 실행 중이 아님
# The footer's phrase and each popover line's. Case: incompatible.
sidebar-health-incompatible = 데몬을 다시 시작해야 함
# The footer's phrase and each popover line's. Case: no-agent.
sidebar-health-no-agent = 설치된 에이전트 없음
# The footer's phrase and each popover line's.
sidebar-health-setup = { $setup } 해결 필요
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-installed = { $harness } 설치되지 않음
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-executable = { $harness } 실행할 수 없음
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-version-unreadable = { $harness } 버전 정보 없음
# The footer's phrase: the Harness is older than Ensemblr can run. harness: its name.
sidebar-health-harness-too-old = { $harness } 버전이 너무 오래됨
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-signed-in = { $harness } 로그인하지 않음
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-no-models = { $harness } 모델 없음
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-timed-out = { $harness } 응답 없음
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-models-unreadable = { $harness } 모델을 읽을 수 없음
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-installed = 설치되지 않음
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-executable = 실행할 수 없음
# A popover line's state for a Harness with a problem.
sidebar-line-state-version-unreadable = 버전 정보 없음
# A Harness's state beside its name: older than Ensemblr can run.
sidebar-line-state-too-old = 너무 오래됨
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-signed-in = 로그인하지 않음
# A popover line's state for a Harness with a problem.
sidebar-line-state-no-models = 모델 없음
# A popover line's state for a Harness with a problem.
sidebar-line-state-timed-out = 응답 없음
# A popover line's state for a Harness with a problem.
sidebar-line-state-models-unreadable = 모델을 읽을 수 없음
# What a popover line is about. Case: daemon.
sidebar-line-daemon = 데몬
# A popover line's state, after its subject. Case: ready.
sidebar-line-state-ready = 준비됨
# A popover line's state, after its subject. Case: checking.
sidebar-line-state-checking = 확인 중
# A popover line's state, after its subject. Case: connecting.
sidebar-line-state-connecting = 연결 중
# A popover line's state, after its subject. Case: unreachable.
sidebar-line-state-unreachable = 실행 중이 아님
# A popover line's state, after its subject. Case: incompatible.
sidebar-line-state-incompatible = 다른 버전
# A popover line's state, after its subject. Case: no-agent.
sidebar-line-state-no-agent = 설치된 항목 없음
# A popover line's state, after its subject. Case: setup.
sidebar-line-state-setup = 해결 필요
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script-port = { $script } 실행 중(:{ $port })
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script = { $script } 실행 중
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-shell = { $shell }에서 { $command } 실행 중
