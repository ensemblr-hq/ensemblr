## Builder C's words (ADR 0115): the Backlog's and the Workspaces from issues' codes, the Board's issue cards and toolbar, and the new Workspace dialog's Issues tab.

# What `failure` says. Case: no-linked-issue.
integrations-trackers-failure-no-linked-issue = 이 워크스페이스는 이슈에서 만들지 않았어요.
# What `failure` says. Case: issue-not-taken.
integrations-trackers-failure-issue-not-taken = 이 이슈는 그 저장소에 속하지 않아요. 다른 저장소를 선택하거나 설정 › { settings-rows-repository } › { settings-pane-issues }에서 이슈의 팀이나 프로젝트를 추가하세요.
integrations-trackers-failure-issue-links-unreadable = 설정 › { settings-rows-repository } › { settings-pane-issues }에서 이 저장소에 대해 고른 내용을 읽을 수 없어요. 이슈를 받지 않으며 이 기기에서는 바꿀 수 없어요.
# A change under Repository → Issues was refused, because it would have copied a list the settings file has a mistake in. $key is where, such as linear.projects.
integrations-trackers-failure-issue-links-file-unread = 변경된 내용이 없습니다. .ensemblr/settings.toml에서 { $key } 항목을 읽을 수 없습니다. 파일에서 고친 뒤 다시 시도하세요.
# The same for a settings file that doesn't parse at all.
integrations-trackers-failure-issue-links-file-unparseable = 변경된 내용이 없습니다. .ensemblr/settings.toml 파일을 읽을 수 없습니다. 파일을 고친 뒤 다시 시도하세요.
# What `notice` says.
integrations-trackers-notice-team-key-ambiguous = { $organizations }에서 { $key } 팀 키를 사용해요. 설정 › { settings-rows-repository } › { settings-pane-issues }에서 원하는 팀을 고르세요.
# The toast after a dismissal.
integrations-trackers-dismissed = 이 기기의 백로그에서 이슈를 숨겼어요.
# The source facet's choices. Case: all.
integrations-trackers-source-all = 모든 이슈
# The source facet's choices. Case: linear.
# Same as English.
integrations-trackers-source-linear = Linear
# The source facet's choices. Case: github.
# Same as English.
integrations-trackers-source-github = GitHub
# The sort's choices. Case: priority.
integrations-trackers-sort-priority = 우선순위
# The sort's choices. Case: updated.
integrations-trackers-sort-updated = 최근 업데이트
# The Assignee filter with nobody chosen.
integrations-trackers-anyone = 모든 담당자
# The Assignee filter's signed-in user.
integrations-trackers-me = 나
# The Assignee filter's nobody.
integrations-trackers-unassigned = 미할당
# The Assignee menu's heading over the people.
integrations-trackers-assignee = 담당자
# The issue view menu's heading over its sources.
integrations-trackers-source = 출처
# The issue view menu's heading over its sorts.
integrations-trackers-sort-by = 정렬 기준
# Refresh, the toolbar's.
integrations-trackers-refresh = 이슈 새로고침
# The toolbar's Refresh tooltip with when the issues were last refreshed. $stamp says it.
integrations-trackers-refresh-stamped = 이슈 새로고침 · { $stamp }
# The stamp before the sources answered once.
integrations-trackers-never-updated = 아직 업데이트되지 않음
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-stale = 마지막으로 가져온 시점: { $ago }
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-fresh = 업데이트: { $ago }
# One banner: the sources folded, and why they couldn't be read.
integrations-trackers-banner-sources = 출처 { $count }개
# One banner: the sources folded, and why they couldn't be read. Case: linear.
integrations-trackers-banner-linear = Linear에서 응답하지 않아 { $what } 읽기에 실패했어요. 마지막으로 가져온 이슈를 표시해요.
# A priority's name, Linear's scale.
integrations-trackers-priority-urgent = 긴급
# A priority's name, Linear's scale.
integrations-trackers-priority-high = 높음
# A priority's name, Linear's scale.
integrations-trackers-priority-medium = 보통
# A priority's name, Linear's scale.
integrations-trackers-priority-low = 낮음
# A priority's name, Linear's scale.
integrations-trackers-priority-no-priority = 우선순위 없음
# The empty Backlog when no tracker is connected.
integrations-trackers-no-trackers = 아직 이슈가 없어요. 설정에서 Linear 또는 Kaneo 계정을 연결하거나 GitHub 또는 GitLab 저장소를 추가하세요.
# Where a card's issue comes from: its tracker, then its Linear project, else its team's key, or its GitHub repository's name, short enough to stay whole on a narrow card.
# Same as English.
integrations-trackers-origin = { $tracker } · { $place }
# The card menu's.
integrations-trackers-open-in-linear = Linear에서 열기
# The card menu's.
integrations-trackers-create-workspace = 이슈에서 워크스페이스 만들기…
# The card menu's.
integrations-trackers-dismiss = 백로그에서 숨기기
# How to start work on a Board issue.
integrations-trackers-issue-card-tip = 두 번 클릭하거나 「{ board-column-in-progress }」으로 끌어 놓아 워크스페이스를 만드세요.
# A card waiting for its Workspace.
integrations-trackers-creating = 워크스페이스를 만드는 중…
# The repository choice's title.
integrations-trackers-choose-repository = 어느 저장소의 이슈인가요?
# The Issues dialog's title.
integrations-trackers-picker-title = 이슈에서 새 워크스페이스 만들기
# Its repository picker's label.
# Its button.
integrations-trackers-picker-create = 워크스페이스 만들기
# Its cancel button.
integrations-trackers-picker-cancel = 취소
# Its list with nothing in it.
integrations-trackers-picker-empty = 이 저장소에 시작 대기 중인 이슈가 없습니다.
# Its list when the search matches nothing.
integrations-trackers-picker-no-match = 이 저장소에 조건에 맞는 시작 대기 중인 이슈가 없습니다.
# Its list with no Project yet.
integrations-trackers-picker-no-project = 먼저 프로젝트를 여세요.
# Why no Workspace was made on another Machine. $machine is its name.
integrations-trackers-issue-not-signed-in = { $machine }에서 이 이슈의 계정에 로그인되어 있지 않아 Workspace를 만들지 않았습니다. 거기에서 로그인한 뒤 다시 시도하세요.
# How many issues the picker lists.
integrations-trackers-picker-count = 이슈 { $count }개

# The chip of a linked issue from a tracker the app has no name for; keep it short.
integrations-trackers-linked-issue-label = 이슈

# The source facet's choices. Case: gitlab.
# Same as English.
integrations-trackers-source-gitlab = GitLab

# One banner: the sources folded, and why they couldn't be read. Case: forge-missing. $forge is github or gitlab; gh and glab are the forges' command-line tools and stay as written.
integrations-trackers-banner-forge-missing = { $forge ->
    [gitlab] glab이 설치되지 않아 { $what } 읽기에 실패했어요. 마지막으로 가져온 이슈를 표시해요.
   *[other] gh가 설치되지 않아 { $what } 읽기에 실패했어요. 마지막으로 가져온 이슈를 표시해요.
}

# One banner: the sources folded, and why they couldn't be read. Case: forge-not-authenticated. $forge is github or gitlab.
integrations-trackers-banner-forge-not-authenticated = { $forge ->
    [gitlab] glab에 로그인하지 않아 { $what } 읽기에 실패했어요. 마지막으로 가져온 이슈를 표시해요.
   *[other] gh에 로그인하지 않아 { $what } 읽기에 실패했어요. 마지막으로 가져온 이슈를 표시해요.
}

# One banner: the sources folded, and why they couldn't be read. Case: forge-rate-limited. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-banner-forge-rate-limited = { $forge ->
    [gitlab] GitLab에서 요청을 제한해 { $what } 읽기에 실패했어요. 나중에 다시 시도하세요. 마지막으로 가져온 이슈를 표시해요.
   *[other] GitHub에서 요청을 제한해 { $what } 읽기에 실패했어요. 나중에 다시 시도하세요. 마지막으로 가져온 이슈를 표시해요.
}

# One banner: the sources folded, and why they couldn't be read. Case: forge-failed. $forge is github or gitlab.
integrations-trackers-banner-forge-failed = { $forge ->
    [gitlab] glab 오류로 { $what } 읽기에 실패했어요. 자세한 원인은 로그를 확인하세요. 마지막으로 가져온 이슈를 표시해요.
   *[other] gh 오류로 { $what } 읽기에 실패했어요. 자세한 원인은 로그를 확인하세요. 마지막으로 가져온 이슈를 표시해요.
}

# The card menu's. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-open-in-forge = { $forge ->
    [gitlab] GitLab에서 열기
   *[other] GitHub에서 열기
}
# Same as English.
integrations-trackers-source-kaneo = Kaneo
integrations-trackers-open-in-kaneo = Kaneo에서 열기
integrations-trackers-kaneo-column = 열
integrations-trackers-kaneo-labels = 라벨

integrations-trackers-kaneo-due = 마감일
integrations-trackers-kaneo-no-due = 마감일 없음
