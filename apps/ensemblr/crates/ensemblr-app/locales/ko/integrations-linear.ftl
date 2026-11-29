## Linear's view, account and failure words.

# What `failure` says. Case: linear-client-id-missing.
integrations-linear-failure-linear-client-id-missing = 이 빌드에 Linear 앱이 설정되어 있지 않아요.
# What `failure` says. Case: linear-not-connected.
integrations-linear-failure-linear-not-connected = 이슈를 보려면 Linear를 연결해 주세요.
# What `failure` says. Case: linear-reconnect-required.
integrations-linear-failure-linear-reconnect-required = 이 Linear 계정에 다시 로그인해 주세요.
# What `failure` says. Case: linear-ambiguous-account.
integrations-linear-failure-linear-ambiguous-account = 여러 조직에 해당 이슈가 있어요. 조직을 선택해 주세요.
# What `failure` says.
integrations-linear-failure-linear-not-found = Linear에서 { $issue } 이슈를 찾을 수 없어요.
# What `failure` says. Case: linear-rate-limited.
integrations-linear-failure-linear-rate-limited = Linear가 요청량을 제한하고 있어요. 잠시 후 다시 시도해 주세요.
# What `failure` says. Case: linear-permission-denied.
integrations-linear-failure-linear-permission-denied = Linear가 변경을 허용하지 않았어요.
# What `failure` says. Case: linear-unreachable.
integrations-linear-failure-linear-unreachable = Linear에 연결할 수 없어요.
# What `failure` says. Case: linear-sign-in-timed-out.
integrations-linear-failure-linear-sign-in-timed-out = Linear 로그인 시간이 초과됐어요.
# What `failure` says. Case: linear-sign-in-denied.
integrations-linear-failure-linear-sign-in-denied = Linear 로그인이 거부됐어요.
# What `failure` says. Case: linear-sign-in-canceled.
integrations-linear-failure-linear-sign-in-canceled = Linear 로그인이 취소됐어요.
# What `failure` says. Case: linear-sign-in-ports-busy.
integrations-linear-failure-linear-sign-in-ports-busy = Linear 로그인에 사용할 수 있는 로컬 콜백 포트가 없어요.
# What `failure` says. Case: linear-asset-host-refused.
integrations-linear-failure-linear-asset-host-refused = 이 이미지는 Linear의 업로드 호스트에서 제공한 것이 아니에요.
# Why an organization's issues didn't load, as the clause after its name. Case: reconnect-required.
integrations-linear-why-reconnect-required = 설정에서 다시 로그인
# Why an organization's issues didn't load, as the clause after its name. Case: rate-limited.
integrations-linear-why-rate-limited = Linear 요청량 제한 중
# Why an organization's issues didn't load, as the clause after its name. Case: permission-denied.
integrations-linear-why-permission-denied = Linear 접근 거부
# Why an organization's issues didn't load, as the clause after its name. Case: unreachable.
integrations-linear-why-unreachable = Linear에 연결할 수 없음
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
# Same as English.
integrations-linear-narrowed-account = { $organization } ({ $why })
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
integrations-linear-narrowed = { $who }의 새 이슈를 불러오지 못했어요. 이전에 불러온 이슈를 표시해요.
# Loads the list again after some organizations failed.
integrations-linear-retry = 다시 시도
# What `notice` says. Case: linear-narrowed.
integrations-linear-notice-linear-narrowed = 일부 조직에서 새 이슈를 불러오지 못했어요. 이전에 불러온 이슈를 표시해요.
# What `notice` says. Case: linear-revoke-failed.
integrations-linear-notice-linear-revoke-failed = 이 기기에서 계정을 제거했지만 Linear에서 권한 취소를 확인하지 못했어요.
# What `notice` says. Case: linear-close-out-skipped.
integrations-linear-notice-linear-close-out-skipped = 연결된 이슈의 조직이 이 기기에 연결되어 있지 않아 이슈를 이동하지 않았어요.
# Issues.
integrations-linear-issues = 이슈
# Reset filters.
integrations-linear-reset-filters = 필터 초기화
# Refresh's tooltip: what it reloads.
integrations-linear-refresh = Linear에서 이슈 다시 불러오기
# The search box's placeholder: what it searches.
integrations-linear-search = 제목 또는 번호 검색
# While Linear's search answers and the loaded issues hold no match.
integrations-linear-searching = Linear에서 검색 중…
# The empty search's way out.
integrations-linear-clear-search = 검색어 지우기
# The list's words when `query` matches no issue.
integrations-linear-no-match = '{ $query }'에 맞는 이슈가 없어요.
# Connect.
integrations-linear-connect = Linear 연결
# Disconnect.
integrations-linear-disconnect = 연결 해제
# The question before a Linear organization is disconnected.
integrations-linear-disconnect-title = 이 Linear 조직의 연결을 해제할까요?
# What disconnecting removes.
integrations-linear-disconnect-body = 이 기기에서 해당 조직의 토큰과 캐시된 이슈를 제거해요.
# Confirm disconnect.
integrations-linear-confirm-disconnect = 연결 해제 확인
# Reconnect.
integrations-linear-reconnect = 다시 연결
# The open issue's Edit, beside its title.
integrations-linear-edit-issue = 이슈 편집
# The open issue's way to its page on Linear, beside Edit.
integrations-linear-open-in-linear = Linear에서 열기
# Loading.
integrations-linear-loading = Linear 이슈 불러오는 중…
# Empty.
integrations-linear-empty = 이 필터에 맞는 Linear 이슈가 없어요.
# Above the open issue when it replaces the list in a narrow window.
integrations-linear-back = 이슈 목록으로 돌아가기
# Pick.
integrations-linear-pick = 상세 정보를 볼 이슈를 선택해 주세요.
# Comments.
integrations-linear-comments = 댓글
# Description.
integrations-linear-description = 설명
# Priority.
integrations-linear-priority = 우선순위
# Accounts.
# Same as English.
integrations-linear-accounts = Linear
# Accounts line.
integrations-linear-accounts-line = 이 기기에 연결된 조직이에요.
# Not connected.
integrations-linear-not-connected = 연결된 Linear 계정이 없어요.
# All organizations.
integrations-linear-all-organizations = 모든 조직
# Organization.
integrations-linear-organization = 조직
# All teams.
integrations-linear-all-teams = 모든 팀
# Team.
integrations-linear-team = 팀
# Any assignee.
integrations-linear-any-assignee = 모든 담당자
# Assigned to me.
integrations-linear-assigned-to-me = 내게 할당됨
# Unassigned.
integrations-linear-unassigned = 미할당
# State.
integrations-linear-state = 상태
# The state filter with none chosen.
integrations-linear-all-states = 모든 상태
# A workflow type's name, where Linear's own state name isn't known. Case: triage.
integrations-linear-state-triage = 분류 대기
# A workflow type's name, where Linear's own state name isn't known. Case: backlog.
integrations-linear-state-backlog = 백로그
# A workflow type's name, where Linear's own state name isn't known. Case: unstarted.
integrations-linear-state-unstarted = 시작 전
# A workflow type's name, where Linear's own state name isn't known. Case: started.
integrations-linear-state-started = 진행 중
# A workflow type's name, where Linear's own state name isn't known. Case: completed.
integrations-linear-state-completed = 완료
# A workflow type's name, where Linear's own state name isn't known. Case: canceled.
integrations-linear-state-canceled = 취소됨
# A workflow type's name, where Linear's own state name isn't known. Case: open.
integrations-linear-state-open = 열림
# Assignee.
integrations-linear-assignee = 담당자
# No states.
integrations-linear-no-states = 알려진 상태 없음
# Title.
integrations-linear-title = 제목
# Writes the title and the description, then leaves editing.
integrations-linear-save = 저장
# Leaves editing, dropping what wasn't saved.
integrations-linear-cancel = 취소
# The issue window's label. Case: window.
integrations-linear-scope-window = 최근 항목
# The issue window's label. Case: started.
integrations-linear-scope-started = 진행 중
# The issue window's label. Case: unstarted.
integrations-linear-scope-unstarted = 시작 전
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-urgent = 긴급
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-high = 높음
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-medium = 보통
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-low = 낮음
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-no-priority = 우선순위 없음
# An issue with no description.
integrations-linear-no-description = 설명이 없어요.
# No comments.
integrations-linear-no-comments = 아직 댓글이 없어요.
# An issue in no Linear project.
integrations-linear-no-project = Linear 프로젝트 없음
# Why Connect Linear is off with no OAuth app.
integrations-linear-no-client-id = 이 빌드에는 로그인에 사용할 Linear 앱이 없어요. config.json의 app.linear.clientId에 Linear OAuth 앱의 클라이언트 ID를 추가해 주세요.
# The Connect button while the sign-in starts.
integrations-linear-starting = 시작 중…
# Why Connect Linear is off with no secret store.
integrations-linear-store-first = 먼저 위에서 시크릿 저장소를 선택해 주세요.
# An organization whose token lapsed.
integrations-linear-reconnect-required = 다시 연결 필요
# An account that signs in fine.
integrations-linear-connected = 연결됨
# The sign-in row's name.
integrations-linear-sign-in = Linear 로그인
# Stops a sign-in under way.
integrations-linear-cancel-sign-in = 로그인 취소
# An organization's line: who is signed in, and its state.
integrations-linear-signed-in-as = { $viewer } 계정으로 로그인 · { $state }
# An account row's line: who signed in, its state, and why Reconnect is off when it is.
integrations-linear-account-line-blocked = { $viewer } 계정으로 로그인 · { $state }. { $why }
