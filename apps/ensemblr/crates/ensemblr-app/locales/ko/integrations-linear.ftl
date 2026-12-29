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
integrations-linear-refresh = 이슈 다시 불러오기
# The search box's placeholder: what it searches.
integrations-linear-search = 제목 또는 번호 검색
# While Linear's search answers and the loaded issues hold no match.
integrations-linear-searching = 이슈 검색 중…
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
# Reconnect.
integrations-linear-reconnect = 다시 연결
# The open issue's Edit, beside its title.
integrations-linear-edit-issue = 이슈 편집
# The open issue's way to its page on Linear, beside Edit.
integrations-linear-open-in-linear = Linear에서 열기
# Loading.
integrations-linear-loading = 이슈 불러오는 중…
# Empty.
integrations-linear-empty = 이 필터에 맞는 이슈가 없어요.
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
integrations-linear-accounts-line = 연결된 조직이에요. 저장소에 속하는 이슈는 { settings-rows-repository } › { settings-pane-issues }에서 고르세요.
# The connect row's name while no account is listed.
integrations-linear-not-connected = 연결된 Linear 계정이 없어요
# All organizations.
integrations-linear-all-organizations = 모든 조직
# Organization.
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
# Stops a sign-in under way.
integrations-linear-cancel-sign-in = 로그인 취소
# An organization's line: who is signed in, and its state.
integrations-linear-signed-in-as = { $viewer } 계정으로 로그인 · { $state }
# An account row's line: who signed in, its state, and why Reconnect is off when it is.
integrations-linear-account-line-blocked = { $viewer } 계정으로 로그인 · { $state }. { $why }
# The Settings row's title: Linear's Work on issue → Custom script opening an issue here.
integrations-linear-script-title = Linear에서 이슈 작업하기
# The row's words while Linear's coding tools file is read.
integrations-linear-script-checking = Linear 코딩 도구 파일을 읽는 중…
# The row's words when Linear's file has no Work on issue command.
integrations-linear-script-missing = Linear의 Work on issue → Custom script를 설정하면 이슈를 새 워크스페이스에서 열고 이슈를 초안에 넣어요.
# The row's words when Linear's file runs this install.
integrations-linear-script-ensemblr = 스크립트가 설치되었습니다.
# The row's words when Linear's file runs an Ensemblr at another path.
integrations-linear-script-other-ensemblr = Linear의 Custom script가 { $path }에 있는 Ensemblr를 실행해요. 이 설치본을 실행하도록 업데이트하세요.
# The row's words when Linear's file runs another program's command.
integrations-linear-script-other = Linear의 Custom script가 { $path }을(를) 실행해요. 여기서 이슈를 열려면 교체하세요.
# The row's words when Linear's file can't be read as JSON.
integrations-linear-script-unreadable = { $path }에 있는 Linear 코딩 도구 파일을 JSON으로 읽을 수 없어서 Ensemblr는 그대로 두어요. 고치거나 삭제한 뒤 설정을 다시 여세요.
# The note that Custom script is also a switch in Linear's settings.
integrations-linear-script-turn-on = Linear 설정에서 Custom script를 켜세요.
# The link to Linear's coding tools settings.
integrations-linear-script-open-linear = Linear 설정 열기
# The row's button when Linear's file has no entry.
integrations-linear-script-set-up = 설정
# The row's button when the entry runs an Ensemblr at another path.
integrations-linear-script-update = 업데이트
# The row's button when the entry runs another command, and the confirmation's button.
integrations-linear-script-replace = 교체
# The row's button while the file is written.
integrations-linear-script-working = 쓰는 중…
# The question before another command is replaced.
integrations-linear-script-replace-title = Linear의 Custom script를 교체할까요?
# What replacing copies first and what it keeps.
integrations-linear-script-replace-body = Linear의 Custom script가 { $path }을(를) 실행해요. Ensemblr는 먼저 Linear 파일을 coding-tools.json.bak으로 복사한 뒤 Work on issue 명령만 바꾸고, 파일의 나머지는 그대로 둬요.
# A toast: no connected organization has the issue Linear passed.
integrations-linear-script-refused-not-found = 연결된 Linear 조직 중에 { $identifier }이(가) 있는 곳이 없어요.
# A toast: the issue is in more than one connected organization.
integrations-linear-script-refused-ambiguous = 연결된 Linear 조직 여러 곳에 { $identifier }이(가) 있어요. 이슈 보기에서 이슈의 조직을 고른 다음 ‘{ integrations-linear-new-workspace }’을 선택하세요.
# A toast: no Project fits the issue.
integrations-linear-script-refused-no-project = { $identifier }에 맞는 프로젝트가 없어요. Linear에서 이슈를 받는 프로젝트의 폴더를 고르거나 설정 › { settings-rows-repository } › { settings-pane-issues }에서 이슈의 팀이나 프로젝트를 추가하세요.
# A toast: several Projects fit the issue, named.
integrations-linear-script-refused-several-projects = { $identifier }은(는) 여러 프로젝트에 해당해요: { $projects }. Linear에서 그중 한 프로젝트의 폴더를 고르세요.
# A toast: several Projects fit the issue.
integrations-linear-script-refused-several-projects-unnamed = { $identifier }은(는) 여러 프로젝트에 해당해요. Linear에서 그중 한 프로젝트의 폴더를 고르세요.
# A toast: Linear's coding tools file can't be read and was left alone.
integrations-linear-script-refused-unreadable = Ensemblr가 { $path }에 있는 Linear 코딩 도구 파일을 읽을 수 없어 그대로 두었어요.
# A toast: another program's command is in Linear's file and was left alone.
integrations-linear-script-refused-other-command = Linear의 Custom script가 { $path }을(를) 실행해서 Ensemblr는 그대로 두었어요. 설정 › 연동 › Linear에서 교체하세요.

integrations-linear-open-integrations = 연동 설정 열기
integrations-linear-new-workspace = 새 작업 공간
# The Issues view's button when a live Workspace already holds the issue.
integrations-linear-open-workspace = 작업 공간 열기
integrations-linear-apply-immediately = 변경 사항이 즉시 적용됩니다
integrations-linear-open-in-view = 이슈 보기에서 열기
integrations-linear-open-in-browser = 브라우저에서 열기
integrations-linear-another-organization = 다른 조직
integrations-linear-waiting-for-organization = 다시 연결하려면 브라우저에서 { $organization }을 선택하세요.
integrations-issues-view-refused-project = { $identifier }을(를) 받는 프로젝트에서 작업 공간을 선택한 뒤 여기서 다시 시도하세요. 프로젝트가 받는 이슈는 설정 › { settings-rows-repository } › { settings-pane-issues }에서 고를 수 있어요.
integrations-issues-view-refused-several-projects = { $identifier }은(는) 여러 프로젝트에 해당해요: { $projects }. 그중 하나의 작업 공간을 선택한 뒤 여기서 다시 시도하세요.

integrations-linear-waiting = 플릿을 기다리는 중

integrations-linear-waiting-line = Linear가 이 로그인을 거부했고, 더 새로운 로그인을 가졌을 수 있는 플릿의 기기가 아직 응답하지 않았어요.

integrations-linear-connect-again = 다시 연결

integrations-linear-why-waiting = 플릿을 기다리고 있어요

integrations-linear-disconnect-body-fleet = 플릿의 모든 기기에서 해당 조직의 토큰과 캐시된 이슈를 제거해요.
integrations-linear-state-closed = 닫힘
integrations-issues-all-repositories = 모든 저장소
integrations-issues-all-containers = 모든 팀과 저장소
integrations-issues-capped-one = { $repository } 저장소는 최근에 업데이트한 열린 이슈 100개를 표시해요. 나머지는 검색으로 찾을 수 있어요.
integrations-issues-capped-many = { $count ->
   *[other] 저장소 { $count }곳은 최근에 업데이트한 열린 이슈 100개만 표시해요. 나머지는 검색으로 찾을 수 있어요.
}
integrations-issues-read-only = 이 이슈는 변경할 수 없어요.
integrations-issues-picture = 이미지
integrations-issues-repositories = { $count ->
   *[other] 저장소 { $count }곳
}
integrations-issues-saving = 저장 중…
integrations-issues-stale = 연결이 끊겨 이슈를 다시 읽기 전까지는 변경할 수 없어요. 입력한 내용은 남아 있어요.
integrations-issues-replaced = 이 주소에는 이제 다른 이슈가 있어서 여기서는 이 이슈를 열거나 변경할 수 없어요.
integrations-issues-switched = 이 이슈를 연 뒤에 계정이 바뀌었어요. 변경하려면 이전 계정으로 돌아가거나 이슈를 다시 여세요.
integrations-issues-switched-editing = 이 이슈를 연 뒤에 계정이 바뀌었어요. 초안을 저장하려면 이전 계정으로 돌아가고, 처음부터 다시 하려면 취소를 누르세요.
integrations-issues-search-capped-one = { $repository } 저장소에는 표시한 것보다 일치하는 이슈가 더 있어요. 단어를 더해 검색을 좁히세요.
integrations-issues-search-capped-many = { $count ->
   *[other] 저장소 { $count }곳에는 표시한 것보다 일치하는 이슈가 더 있어요. 단어를 더해 검색을 좁히세요.
}
integrations-issues-conflict-title = 다른 사람이 제목을 바꿨어요. 초안은 남아 있고, 다시 저장하면 그 내용을 덮어써요.
integrations-issues-conflict-description = 다른 사람이 설명을 바꿨어요. 초안은 남아 있고, 다시 저장하면 그 내용을 덮어써요.
integrations-issues-conflict-both = 다른 사람이 제목과 설명을 바꿨어요. 초안은 남아 있고, 다시 저장하면 그 내용을 덮어써요.
integrations-issues-current-title = { $forge ->
    [gitlab] 현재 GitLab의 제목
   *[other] 현재 GitHub의 제목
}
integrations-issues-current-description = { $forge ->
    [gitlab] 현재 GitLab의 설명
   *[other] 현재 GitHub의 설명
}
integrations-issues-dropped = { $field ->
    [title] 새 제목이 반영되지 않았어요.
    [description] 새 설명이 반영되지 않았어요.
    [state] 상태 변경이 반영되지 않았어요.
   *[assignee] 담당자 변경이 반영되지 않았어요.
}
integrations-issues-failure-unknown-repository = 이 이슈는 여기 있는 어느 프로젝트의 저장소에도 없어요.
integrations-issues-failure-not-found = 이 이슈는 더 이상 없어요.
integrations-issues-failure-not-an-issue = 이슈가 아니에요.
integrations-issues-failure-denied = 이 이슈를 변경할 권한이 없어요.
integrations-issues-failure-sign-in-changed = 이 이슈를 연 뒤에 계정이 바뀌었어요.
integrations-issues-failure-unread-missing = { $forge ->
    [gitlab] glab가 설치되어 있지 않아요.
   *[other] gh가 설치되어 있지 않아요.
}
integrations-issues-failure-unread-signed-out = { $forge ->
    [gitlab] glab에 로그인하지 않았어요.
   *[other] gh에 로그인하지 않았어요.
}
integrations-issues-failure-unread-limited = { $forge ->
    [gitlab] GitLab에서 요청을 제한하고 있어요. 나중에 다시 시도하세요.
   *[other] GitHub에서 요청을 제한하고 있어요. 나중에 다시 시도하세요.
}
integrations-issues-failure-unread-failed = { $forge ->
    [gitlab] glab 실행에 실패했어요. 이유는 로그에 있어요.
   *[other] gh 실행에 실패했어요. 이유는 로그에 있어요.
}
