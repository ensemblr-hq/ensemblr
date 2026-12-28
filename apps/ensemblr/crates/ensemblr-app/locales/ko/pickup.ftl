## Issue pickup in Repository → Scripts (ADR 0275): its rows, its Add and Edit dialog, the ready marker's menu and a run's record. Tracker names, branches, Workspace names, spans and file names stay as written.

# The section's title.
pickup-title = 이슈 자동 착수
# What the section is for.
pickup-intro = 준비된 이슈를 처리할 에이전트를 시작합니다.
pickup-empty = 이 프로젝트는 이슈에 자동 착수하지 않습니다.
pickup-loading = 자동 착수 설정을 읽는 중…
# Button that opens the dialog for a new pickup.
pickup-add = 자동 착수 추가
pickup-edit = 편집
# Menu item of a row.
pickup-remove = 제거…
# Menu item on a pickup the Workspace removes: puts the block back.
pickup-keep = 유지
# Button that opens the menu of statuses and labels.
pickup-choose = 선택
# Tooltip of a row's ⋯ button.
pickup-more = 더 보기
# A refused write: somebody else changed settings.toml meanwhile.
pickup-file-changed = 읽은 뒤 파일이 바뀌어 아무것도 저장하지 않았습니다. 다시 변경하세요.
pickup-file-unwritable = 아무것도 저장하지 않았어요. 이대로 쓰면 settings.toml의 일부가 사라지므로 파일에서 직접 바꿔 주세요.

# The card of teams and projects whose issues are picked up.
pickup-scope-title = 이슈 출처
pickup-scope-linear-teams = Linear 팀
pickup-scope-linear-teams-hint = 여기서 백로그에 표시할 Linear 이슈도 결정합니다.
pickup-scope-linear-teams-all = 이 프로젝트들의 모든 팀
pickup-scope-linear-projects = Linear 프로젝트
pickup-scope-linear-projects-all = 이 팀들의 모든 프로젝트
pickup-scope-kaneo-projects = Kaneo 프로젝트
# A list of teams or projects with nothing in it. $tracker is Linear or Kaneo.
pickup-scope-none = 없음: { $tracker } 이슈에 자동 착수하지 않음
pickup-scope-add-team = 팀 추가
pickup-scope-add-linear-project = Linear 프로젝트 추가
pickup-scope-add-kaneo-project = Kaneo 프로젝트 추가
# Tooltip of a chip's × button. $name is the team or project.
pickup-scope-remove-tip = { $name } 제거
# Under a list that the Workspace changes. $entries is the list on the base branch.
pickup-scope-merged = 기준 브랜치: { $entries }
pickup-scope-merged-none = 기준 브랜치: 없음
# Under a list of the file that isn't used, because the user picked links for the tracker in Repository → Issues. $tracker is Linear or Kaneo.
pickup-scope-picked = 사용하지 않습니다. 대신 { settings-pane-issues }에서 { $tracker }용으로 고른 내용을 사용합니다.
pickup-scope-from-app = { settings-pane-issues }에서 골랐습니다.
# Tooltip of a chip no connected account knows.
pickup-scope-unknown = 연결된 계정 중 이 항목을 가진 계정이 없습니다.
pickup-scope-repository = 저장소

# Before the ready status or label of a row, which follows it.
pickup-row-marked = 다음 표시가 있는 이슈
# $active is how many picked-up Sessions are at work, $limit how many are allowed.
pickup-row-at-work = { $limit }개 중 { $active }개 작업 중
# $limit is the most Sessions at once, 1 to 10.
pickup-row-at-most = 동시에 최대 { $limit }개
pickup-row-batched = 준비된 모든 이슈를 세션 하나로 처리
pickup-row-unbatched = 이슈마다 세션 하나
# $ago is a span such as 4m. $started and $left are counts of issues.
pickup-row-latest = { $ago } 전 마지막 실행: { $started }개 시작, { $left }개 제외
# $ago is a span such as 4m.
pickup-row-latest-none = { $ago } 전 마지막 실행: 준비된 이슈 없음
pickup-row-latest-checked = { $ago } 전 마지막 실행: 보관 여부 확인
pickup-row-changed = 켠 뒤 상태나 프롬프트가 바뀌었습니다. 확인하고 다시 켜세요.
# Under a pickup that is off because what is picked under Repository → Issues is no longer what it was when the user turned it on.
pickup-row-links-changed = 켠 뒤 { settings-pane-issues }에서 고른 내용이 바뀌었습니다. 확인하고 다시 켜세요.
pickup-repository-changed = 켤 때는 { $approved }에서 이슈를 가져왔지만 지금은 { $now }에서 가져옵니다. 이대로 쓰려면 다시 켜세요.
pickup-repository-gone = 켤 때는 { $approved }에서 이슈를 가져왔지만 지금은 읽는 저장소가 없습니다. 다시 켜세요.
pickup-repository-new = 켤 때는 읽는 저장소가 없었지만 지금은 { $now }에서 이슈를 가져옵니다. 이대로 쓰려면 다시 켜세요.
pickup-row-not-merged = 병합되지 않음
# Over the keys the Workspace changes. $branch is the Workspace's branch.
pickup-row-after-merge = { $branch } 병합 후:
# A pickup the Workspace removes. $branch is its branch.
pickup-row-removed = { $branch }에서 제거합니다. 병합할 때까지 실행됩니다.
# Tooltip of the switch of a pickup that isn't merged.
pickup-row-switch-not-merged = 먼저 병합하세요. 기준 브랜치에 있는 설정만 실행됩니다.

pickup-skip-linear = Linear 이슈에 자동 착수하지 않습니다. 팀이나 프로젝트를 하나 이상 지정하세요.
pickup-skip-kaneo = Kaneo 이슈에 자동 착수하지 않습니다. 프로젝트를 하나 이상 지정하세요.
# $tracker is Linear or Kaneo. The pick made in Repository → Issues is damaged on that Machine.
pickup-skip-links-unreadable = { $tracker } 이슈에 자동 착수하지 않습니다. { settings-pane-issues }에서 고른 내용을 읽을 수 없습니다.
# $key is a Linear team's key.
pickup-skip-team-ambiguous = { $key }는 여러 Linear 조직의 팀을 가리키므로 건너뜁니다. 목록에서 올바른 팀을 선택하세요.
# $key is a Kaneo project's key.
pickup-skip-project-ambiguous = { $key }는 여러 Kaneo 조직의 프로젝트를 가리키므로 건너뜁니다. 목록에서 올바른 프로젝트를 선택하세요.
pickup-forge-unknown = 저장소의 포지를 확인할 수 없습니다. Linear 또는 Kaneo만 사용한다면 git.forge = "none"으로 설정하세요.
pickup-skip-unknown-link = 연결된 { $tracker } 계정에 { $name }이(가) 없어 여기서는 이슈에 착수하지 않습니다.
pickup-skip-unknown-marker = { $marker }(이)라는 라벨이나 열린 상태가 없어({ $trackers }) 준비된 이슈가 없습니다.

pickup-form-add-title = 이슈 자동 착수 추가
# $name is the pickup.
pickup-form-edit-title = { $name } 편집
pickup-form-name = 이름
pickup-form-status = 준비 상태
pickup-form-label = 준비 레이블
pickup-form-status-or-label = 준비 상태 또는 레이블
pickup-form-prompt = 프롬프트
pickup-form-prompt-hint = 이슈 링크는 그 뒤에 추가됩니다.
# Field label: how often it looks for issues.
pickup-form-every = 실행 간격
# Field label: the most Sessions at once.
pickup-form-at-most = 최대
# After the At most field.
pickup-form-at-most-unit = 개 이슈 동시 처리
pickup-form-at-most-unit-batched = 개 세션 동시 실행
pickup-form-batch = 준비된 이슈를 함께 처리
pickup-form-batch-help = 세션 하나가 준비된 이슈를 모두 맡습니다. 한 번에 최대 { $count }개입니다.
# $workspace is the Workspace whose settings.toml is written.
pickup-form-saved-in = { $workspace }에 저장됩니다. 해당 브랜치를 병합하면 적용됩니다.
pickup-form-turns-off = 병합하면 꺼지며 다시 켤 때까지 실행되지 않습니다.
pickup-form-stale = 이 대화상자를 연 뒤에 파일이 바뀌었어요. 닫고 다시 열어 주세요.
pickup-form-add = 추가
pickup-form-save = 저장
pickup-form-saving = 저장 중…

pickup-problem-name = 문자, 숫자, 하이픈을 최대 64자까지 사용하세요.
pickup-problem-name-taken = 다른 자동화가 이 이름을 사용합니다.
pickup-problem-marker = 상태나 레이블을 입력하세요.
pickup-problem-prompt = 프롬프트를 입력하세요.
pickup-problem-goal = 프롬프트는 /goal 명령일 수 없어요. 목표는 직접 설정해야 해요.
pickup-problem-every = 정수에 s, m 또는 h를 붙여 입력하세요. 예: 15m.
pickup-problem-every-short = 최소 간격은 1m입니다.
pickup-problem-at-most = 1에서 10 사이의 숫자를 입력하세요.

# A group of the ready marker's menu. $forge is GitHub or GitLab.
pickup-choices-labels = { $forge } 레이블
pickup-choices-reading = 상태를 읽는 중…
pickup-choices-reading-labels = 레이블을 읽고 있어요…
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-choices-failed = 지금은 { $tracker }을(를) 읽을 수 없습니다. 이름을 직접 입력할 수 있습니다.
pickup-choices-no-team = 먼저 팀을 지정하세요.
pickup-choices-no-project = 먼저 프로젝트를 지정하세요.
# $tracker is Linear or Kaneo. Every link was removed under Repository → Issues, which counts instead of the file.
pickup-choices-none-picked = { $tracker } 이슈에 자동 착수하지 않습니다. { settings-pane-issues }에서 고른 항목이 없습니다.
pickup-choices-no-status = { $tracker }에 이 이름의 열린 상태가 없습니다.
pickup-choices-no-label = { $tracker }에 이 이름의 레이블이 없습니다.
# $teams is a list of team or project keys.
pickup-choices-partly = 일부 팀에 없습니다: { $teams }에 없음.
pickup-choices-partly-projects = 모든 프로젝트에 있지는 않아요: { $projects }에 없어요.

pickup-remove-title = { $name }을(를) 제거할까요?
# $workspace is the Workspace whose settings.toml is written.
pickup-remove-body = { $workspace }의 settings.toml에서 제거합니다. 해당 브랜치를 병합할 때까지 자동 착수는 실행됩니다.
pickup-remove-body-unmerged = { $workspace }의 settings.toml에서 제거합니다.
pickup-remove-ok = 제거

pickup-run-show = 실행 보기
# $name is the pickup.
pickup-run-title = { $name }의 마지막 실행
pickup-run-started = 시작됨
pickup-run-left-out = 제외됨
# A reason issues were left out; their identifiers follow it.
pickup-run-taken = 이미 워크스페이스가 있음
pickup-run-over-limit = 한도 초과
# $reason says why.
pickup-run-not-created = 워크스페이스를 만들지 못했습니다: { $reason }
pickup-run-interrupted = 시작 전에 중지됨
# After the first identifiers of a long list.
pickup-run-more = 외 { $count }개
pickup-run-more-left-out = { $count ->
       *[other] 이슈 { $count }개가 더 제외되었습니다.
    }
pickup-run-none-ready = 준비된 이슈가 없었습니다.
pickup-run-archive-check = 끝난 워크스페이스를 보관할 수 있는지 확인했습니다. 새 이슈는 다음 주기를 기다립니다.
pickup-run-looking = 준비된 이슈를 찾는 중…
# After an issue whose agent never started. $reason says why.
pickup-run-not-started = 에이전트가 시작되지 않았습니다: { $reason }
pickup-run-starting = 에이전트를 시작하는 중…
# Where an issue's Workspace name would be once it is gone.
pickup-run-gone = 워크스페이스가 제거됨
pickup-run-archived = { $workspace } (보관됨)
pickup-run-not-connected = 해당 위치에서 { $tracker }에 로그인하지 않았습니다.
pickup-run-truncated = { $tracker }에 한 번 실행으로 읽을 수 있는 수보다 많은 이슈가 있습니다.
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-run-unread = { $tracker }을(를) 읽지 못했습니다.
# $tool is gh or glab.
pickup-run-unread-missing = { $tracker }을(를) 읽지 못했습니다: { $tool }이(가) 설치되지 않았습니다.
pickup-run-unread-signed-out = { $tracker }을(를) 읽지 못했습니다: { $tool }에 로그인하지 않았습니다.
pickup-run-unread-limited = { $tracker }을(를) 읽지 못했습니다: 요청을 제한하고 있습니다.