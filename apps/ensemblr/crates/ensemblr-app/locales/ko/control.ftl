## Agent control: failure notices and the confirmation card an agent's request opens.

# What the daemon says when agents can't reach Ensemblr's control layer.
control-failure-unavailable = 현재 에이전트가 Ensemblr에 연결할 수 없어요.
# A confirmation answered or withdrawn before the user's answer arrived.
control-failure-unknown-confirmation = 이미 응답했거나 철회된 요청이에요.

# Who asks, as a sentence's subject: an agent whose tab the app doesn't know yet.
control-asker-unknown-tab = 에이전트
# Who asks, as a sentence's subject: an agent running in a Workspace terminal.
control-asker-terminal = 터미널에서 실행 중인 에이전트

# The card's title. $who is the asker, $action what it wants to do ("merge the pull request").
control-title-write = { $who }의 요청 · { $action }
# The card's title for a peer request. $who is the asker.
control-title-peer = { $who }에서 동료 대화 시작을 요청했어요
# The card's title for a frontier model. $who is the asker, $model the model's name.
control-title-frontier = { $who }에서 { $model } 모델 사용을 요청했어요
# The card's title for a settings change. $who is the asker.
control-title-settings = { $who }에서 Ensemblr 설정 변경을 요청했어요

# Why Ensemblr asks, under the title.
control-why-write = 이 워크스페이스에서는 에이전트가 변경하기 전에 승인을 받아요.
# Why Ensemblr asks about a peer, under the title.
control-why-peer = 동료 에이전트는 같은 체크아웃에서 별도로 작업하므로 Ensemblr가 항상 승인을 요청해요.
# Why Ensemblr asks about a frontier model, under the title.
control-why-frontier = 비용이 더 높은 프런티어 모델이에요. 승인하면 Ensemblr를 다시 시작할 때까지 이 워크스페이스의 에이전트가 이 모델을 사용할 수 있어요.
# Why Ensemblr asks about a settings change, under the title.
control-why-settings = 에이전트가 Ensemblr 설정을 변경하려면 항상 승인이 필요해요.

# The line that says which tab asked, when it isn't the one in front. $tab is the tab's title.
control-from-tab = '{ $tab }' 탭에서 요청

# What a merge reaches when its base isn't known. $branch is the branch's name.
control-target-into-base = { $branch } 브랜치를 기준 브랜치에 병합
# What a merge reaches: the branch and the base it merges into.
# Same as English.
control-target-merge = { $branch } → { $base }

# The primary answer on a merge's card; keep it short.
control-approve-merge = 병합
# The primary answer when one setting changes; keep it short.
control-approve-change-setting = 설정 변경
# The primary answer when several settings change; keep it short. $count is more than one.
control-approve-change-settings = 설정 { $count }개 변경

# The permission card's primary answer; keep it short.
control-allow = 허용
# The permission card's secondary answer; keep it short.
control-deny = 거부

# The answer didn't reach the daemon.
control-not-sent = 응답을 보내지 못했어요. 다시 시도해 주세요.

# A setting's new value: its default.
control-value-default = 기본값
# A switch's new value.
control-value-on = 켬
# A switch's new value.
control-value-off = 끔

# What an op does, as the rest of "wants to …": the op isn't in the table.
control-action-unknown = 이 워크스페이스의 항목 변경
# What an agent wants to do, as the rest of "wants to …".
control-action-spawn-chat-tab = 채팅 탭 열기
control-action-start-conversation = 대화 시작
control-action-send-follow-up = 다른 채팅에 후속 메시지 보내기
control-action-message-concierge = Concierge에 메시지 보내기
control-action-close-tab = 채팅 탭 닫기
control-action-start-terminal = 터미널 시작
control-action-stop-terminal = 터미널 중지
control-action-write-terminal = 터미널에 입력
control-action-run-queued = 실행 대기열에서 명령 실행
control-action-cancel-job = 실행 대기열의 작업 취소
control-action-open-tab = 탭 열기
control-action-focus-tab = 채팅 탭으로 이동
control-action-focus-dock-tab = 터미널로 이동
control-action-focus-panel = 패널로 이동
control-action-focus-workspace = 다른 워크스페이스로 전환
control-action-create-workspace = 워크스페이스 생성
control-action-set-workspace-status = 보드에서 이 워크스페이스 이동
control-action-merge-pull-request = 풀 리퀘스트 또는 병합 요청 병합
control-action-set-name = 채팅 이름 변경
control-action-set-branch-name = 브랜치 이름 변경
control-action-set-summary = 채팅 요약 설정
control-action-add-diff-comments = 검토 댓글 추가
control-action-resolve-diff-comments = 검토 댓글 해결
control-action-start-review = 검토 시작
control-action-linear-create-comment = Linear 이슈에 댓글 작성
control-action-linear-create-issue = Linear 이슈 등록
control-action-linear-update-issue = Linear 이슈 업데이트

# A settings section's name, as Settings names it.
control-section-general = 일반
control-section-models = 모델
control-section-providers = 제공업체
# Same as English.
control-section-git = Git
control-section-appearance = 모양
# Same as English.
control-section-concierge = Concierge
control-section-experimental = 실험 기능
