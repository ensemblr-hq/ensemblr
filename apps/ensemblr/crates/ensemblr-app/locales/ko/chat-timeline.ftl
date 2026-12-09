## The timeline's rows, cards, notices and every failure's sentence and next step.

# A thinking block still being written.
chat-timeline-thinking = 생각 중

# The working row, while the turn writes its answer.
chat-timeline-writing = 작성 중

# The working row, while a call's input is being written.
chat-timeline-preparing = 도구 호출 준비 중

# The working row, while a call of its kind runs.
chat-timeline-running-command = 명령 실행 중

# See [`RUNNING_COMMAND`].
chat-timeline-reading = 읽는 중

# See [`RUNNING_COMMAND`].
chat-timeline-editing = 편집 중

# See [`RUNNING_COMMAND`].
chat-timeline-searching = 검색 중

# See [`RUNNING_COMMAND`].
chat-timeline-on-the-web = 웹 검색 중

# See [`RUNNING_COMMAND`].
chat-timeline-subagent-at-work = 하위 에이전트 작업 중

# The working row, when nothing says more.
chat-timeline-working = 작업 중

# A prompt's menu item and button.
chat-timeline-branch = 여기서 분기

# The right click menu's items.
chat-timeline-copy = 복사

chat-timeline-select-all = 전체 선택

# Under a prompt sent into a running turn.
chat-timeline-steered = 에이전트 작업 중에 보냄

# An open Subagent card with nothing to show yet.
chat-timeline-nothing-yet = 아직 결과가 없어요.

# An open Subagent card that was stopped before it reported.
chat-timeline-stopped-early = 결과를 보고하기 전에 중지됐어요.

# Questions that wait.
chat-timeline-waiting-answer = 답변 대기 중

# A permission request the Harness withdrew.
chat-timeline-withdrawn = 철회됨

# A Question left unanswered.
chat-timeline-no-answer = 답변 없음

# An interrupted turn, as a notice.
chat-timeline-you-stopped = 턴을 중지했어요

# The timeline, to a screen reader.
chat-timeline-timeline = 타임라인

# How the user answered a permission request. Case: ApprovalAnswer::Allow
chat-timeline-answered-allowed = 허용됨

# How the user answered a permission request. Case: ApprovalAnswer::AllowForSession
chat-timeline-answered-allowed-for-this-session = 이 세션에서 허용됨

# How the user answered a permission request. Case: ApprovalAnswer::Deny
chat-timeline-answered-denied = 거부됨

# What a notice says. Case: SessionNotice::Compacted
chat-timeline-notice-context-compacted = 컨텍스트 압축됨

# What a notice says. Case: SessionNotice::SteerQueued
chat-timeline-notice-your-message-waits-in = 진행 중인 턴에서 받지 못해 메시지가 대기열에 남아 있어요

# What a notice says. Case: SessionNotice::PlanSubmitted
chat-timeline-notice-plan-submitted-for-your = 검토할 계획이 제출됐어요

# What a notice says. Case: SessionNotice::CheckpointFailed
chat-timeline-notice-this-turn-has-no = 이 턴의 체크포인트를 기록하지 못했어요

# What a notice says. Case: SessionNotice::CheckpointRestored
chat-timeline-notice-files-restored-to-an = 이전 체크포인트로 파일을 복원했어요

# What a notice says. Case: SessionNotice::LinkedDirectoriesApplied
chat-timeline-notice-linked-directories-updated = 연결된 디렉터리를 업데이트했어요

# What a command's output is headed when the Harness names no command.
chat-timeline-command-output = 명령 출력

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, _, _, true)
chat-timeline-mode-change-switched-to-plan-mode = 계획 모드로 전환 · 자리 비움 끔

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, ..)
chat-timeline-mode-change-switched-to-plan-mode-2 = 계획 모드로 전환

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, true, _)
chat-timeline-mode-change-switched-to-afk-plan = 자리 비움으로 전환 · 계획 모드 끔

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, ..)
chat-timeline-mode-change-switched-to-afk = 자리 비움으로 전환

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, true, _)
chat-timeline-mode-change-plan-mode-off = 계획 모드 끔

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, true)
chat-timeline-mode-change-afk-off = 자리 비움 끔

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, false)
chat-timeline-mode-change-plan-mode-and-afk = 계획 모드 및 자리 비움 끔

# The Session's Harness by name, once its summary came. Case: agent.map_or
chat-timeline-agent-name-the-agent = 에이전트

# The Continue at reset switch's tooltip.
chat-timeline-continue-at-reset-tip = 제한이 해제되고 30초 뒤에 자동으로 '계속'을 보내요. 먼저 메시지를 보내면 자동 전송이 취소돼요.

# A recovery's button. Case: Recovery::Retry
chat-timeline-recovery-retry = 다시 시도

# A recovery's button. Case: Recovery::EditPrompt
chat-timeline-recovery-edit-prompt = 프롬프트 편집

# A recovery's button. Case: Recovery::ChangePermissionMode
chat-timeline-recovery-change-permission-mode = 권한 모드 변경

# A recovery's button. Case: Recovery::SignIn
chat-timeline-recovery-sign-in = 로그인

# A recovery's button. Case: Recovery::SwitchModel
chat-timeline-recovery-switch-model = 모델 전환

# A recovery's button. Case: Recovery::NewSession
chat-timeline-recovery-new-session = 새 세션

# A recovery's button. Case: Recovery::StatusPage
chat-timeline-recovery-open-status-page = 상태 페이지 열기

# A recovery's button. Case: Recovery::OpenDiagnostics
chat-timeline-recovery-open-diagnostics = 진단 열기

# A recovery's button. Case: Recovery::OpenSetup
chat-timeline-recovery-open-setup = 설정 점검 열기

# A recovery's button. Case: Recovery::OpenConnectors
chat-timeline-recovery-open-connectors = 커넥터 열기

# A recovery's button. Case: Recovery::Restart
chat-timeline-recovery-restart = 다시 시작

# A recovery's button. Case: Recovery::TurnOffPlanMode
chat-timeline-recovery-turn-plan-mode-off = 계획 모드 끄기

# A recovery's button. Case: Recovery::TurnOffAfk
chat-timeline-recovery-turn-afk-off = 자리 비움 끄기

# The Continue button's label while a Continue at reset is armed.
chat-timeline-continue-now = 지금 계속

# The empty tab's second line, before the branch it works on.
chat-timeline-works-on = 작업 브랜치

# The empty tab when no Harness can take a message.
chat-timeline-no-agent = 준비된 에이전트가 없어요. 에이전트를 설치하고 로그인해 주세요.

# Why the user is asked. Case: AskReason::ApprovalRequired
chat-timeline-why-this-workspace-asks-before = 이 워크스페이스에서는 도구가 쓰기 전에 승인을 요청해요.

# Why the user is asked. Case: AskReason::OutsideWorkspace
chat-timeline-why-it-would-write-outside = 워크스페이스 밖에 쓰려고 해요.

# Why the user is asked. Case: AskReason::ConnectorAskFirst
chat-timeline-why-you-set-this-connector = 이 커넥터를 '먼저 묻기'로 설정했어요.

# The approval card's buttons.
chat-timeline-allow = 허용

chat-timeline-allow-for-session = 이 세션에서 허용

chat-timeline-deny = 거부

# Under a Question that takes several options.
chat-timeline-pick-several = 여러 항목을 선택할 수 있어요

# The field under the options.
chat-timeline-something-else = 기타…

# Opens the note.
chat-timeline-add-note = 메모 추가

# The question card's buttons.
chat-timeline-decline = 답변 거절

chat-timeline-back = 뒤로

# The last step's tab.
chat-timeline-review = 검토

# After a first Esc.
chat-timeline-esc-again = 답변을 거절하려면 Esc를 다시 눌러 주세요

# The answers didn't reach the agent.
chat-timeline-not-sent = 답변을 보내지 못했어요. 다시 시도해 주세요.

# An approval's answer didn't reach the agent.
chat-timeline-approval-not-sent = 응답을 보내지 못했어요. 다시 선택해 주세요.

# What the button that goes on says. Case: Next::Question
chat-timeline-next-next = 다음

# What the button that goes on says. Case: Next::Review
chat-timeline-next-review = 검토

# What the button that goes on says. Case: Next::SendOne
chat-timeline-next-send-answer = 답변 보내기

# What the button that goes on says. Case: Next::SendAll
chat-timeline-next-send-answers = 답변 보내기

# What Enter does, in a key hint. Case: Next::Question
chat-timeline-enter-hint-next = 다음

# What Enter does, in a key hint. Case: Next::Review
chat-timeline-enter-hint-review = 검토

# What Enter does, in a key hint. Case: Next::SendOne | Next::SendAll
chat-timeline-enter-hint-send = 보내기

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-it-didn-t-say = 제한 해제 시각을 알 수 없어요. 요금제와 결제 상태를 확인해 주세요.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-check-the-plan-and = 요금제와 결제 상태를 확인한 뒤 계속해 주세요.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-change-the-prompt-and = 프롬프트를 바꿔서 다시 보내 주세요.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-sends-the-prompt = 다시 시도하면 프롬프트를 다시 보내요.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-the-provider-says-why = 제공업체가 알려 준 원인은 상세 정보에서 볼 수 있어요. 문제가 해결되면 다시 시도해 주세요.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-in-a-moment = 잠시 후 다시 시도해 주세요.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-switch-to-another-model = 다른 모델로 전환한 뒤 다시 시도해 주세요.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-shorten-the-prompt-or = 프롬프트를 줄이거나 새 세션을 시작해 주세요.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-picks-up-where = '계속'을 누르면 중단된 곳에서 이어서 작업해요. 프롬프트를 편집할 수도 있어요.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-carries-on-or = '계속'을 누르면 이어서 작업하고, '다시 시도'를 누르면 프롬프트를 다시 보내요.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-run-pi-in-a = 터미널에서 pi를 실행하고 /login을 입력한 뒤 다시 시도해 주세요.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-sign-in-then-retry = 로그인한 뒤 다시 시도해 주세요.

# The working row, while an MCP server's tool runs. $server is the server's name.
chat-timeline-using = { $server } 사용 중
# Why a test run failed. $count is how many tests.
chat-timeline-tests-failed = 테스트 { $count }개 실패

# The head of a panel of Questions the user left unanswered. $total is how many.
chat-timeline-questions-left = 답변하지 않은 질문 { $total }개
# The head of a panel of Questions the user answered.
chat-timeline-questions-answered = 질문 { $total }개에 답변했어요
# The head of a panel of Questions with some answered. $answered of $total.
chat-timeline-questions-answered-of = 질문 { $total }개 중 { $answered }개에 답변했어요
# The head of a panel of Questions the user dismissed.
chat-timeline-questions-dismissed = 질문 { $total }개를 넘겼어요
# The head of a panel of Questions the agent withdrew.
chat-timeline-questions-withdrawn = 질문 { $total }개가 철회됐어요

# A notice: compacting the conversation failed.
chat-timeline-compaction-failed = 대화를 압축하지 못했어요
# A notice: a Connector failed to start. $name is the Connector.
chat-timeline-connector-failed = { $name } 커넥터를 시작하지 못했어요
# A notice: a Connector needs a sign-in. $name is the Connector.
chat-timeline-connector-needs-sign-in = { $name } 커넥터에 로그인해야 해요
# A Harness warning's headline by where it came from.
chat-timeline-warning-hook = 훅에서 문제를 보고했어요
chat-timeline-warning-extension = 확장 기능에서 문제를 보고했어요
chat-timeline-warning-config = 설정 경고
chat-timeline-warning-harness = 에이전트 경고
# A Harness warning with a name. $what is the headline, $name what it names.
chat-timeline-warning-named = { $what } ({ $name })

# The one notice for two or more Connectors that failed to start. $count is how many.
chat-timeline-connectors-failed = 커넥터 { $count }개가 시작되지 않았어요
# The one notice for two or more Connectors that need a sign-in. $count is how many.
chat-timeline-connectors-sign-in = 커넥터 { $count }개에 로그인해야 해요
# The one notice for Connectors down for both reasons. $total are down, $sign_in need a sign-in, $failed failed to start.
chat-timeline-connectors-both = 커넥터 { $total }개를 사용할 수 없어요. { $sign_in }개는 로그인이 필요하고 { $failed }개는 시작되지 않았어요.
# One Connector's line in the notice's Details. $name is the Connector.
chat-timeline-connector-line-sign-in = { $name } (로그인 필요)
chat-timeline-connector-line-failed = { $name } (시작 실패)

# A goal notice. $objective is the goal.
chat-timeline-goal-set = 목표 설정됨 · { $objective }
chat-timeline-goal-cleared = 목표 지워짐
chat-timeline-goal-reached = 목표 달성
chat-timeline-goal-paused = 목표 일시 정지됨
chat-timeline-goal-resumed = 목표 재개됨

# What a kind of background work is called, lowercase, inside a sentence.
chat-timeline-kind-subagent = 하위 에이전트
chat-timeline-kind-shell = 셸 명령
chat-timeline-kind-monitor = 모니터
chat-timeline-kind-workflow = 워크플로
chat-timeline-kind-mcp-task = MCP 작업
# A kind of background work the app doesn't know. $name is what the Harness called it.
chat-timeline-kind-other = 작업 ({ $name })
# The line of background work that started, by kind.
chat-timeline-started-subagent = 하위 에이전트 시작됨
chat-timeline-started-shell = 셸 명령 시작됨
chat-timeline-started-monitor = 모니터 시작됨
chat-timeline-started-workflow = 워크플로 시작됨
chat-timeline-started-mcp-task = MCP 작업 시작됨
# The line of background work of an unknown kind that started. $name is what the Harness called it.
chat-timeline-started-other = 작업 시작됨 ({ $name })
# How a background task ended, lowercase, after its kind.
chat-timeline-outcome-completed = 완료
chat-timeline-outcome-stopped = 중지됨
chat-timeline-outcome-failed = 실패
chat-timeline-outcome-replaced = 교체됨
# The line of background work that ended. $kind is its kind and $outcome how it ended, as words.
chat-timeline-background-ended = { $kind } · { $outcome }

# A failed turn's sentence. $agent is the Session's Harness, or "The agent" when unknown.
chat-timeline-failure-rate-limit = { $agent }이(가) 요금제의 요청 한도에 도달했어요.
chat-timeline-failure-billing = 제공업체 계정에서 이 턴의 비용을 결제할 수 없어요.
chat-timeline-failure-refusal = 모델이 응답을 거부했어요.
# $status is the exit status of its process.
chat-timeline-failure-crash-status = { $agent }이(가) 멈췄어요. 프로세스가 종료됐어요(상태 코드 { $status }).
chat-timeline-failure-crash-killed = { $agent }이(가) 멈췄어요. 프로세스가 강제 종료됐어요.
chat-timeline-failure-disconnected = { $agent }에서 제공업체와의 연결이 끊겼어요.
chat-timeline-failure-not-signed-in = { $agent }에 로그인되어 있지 않아요.
chat-timeline-failure-other = 턴을 완료하지 못했어요.
chat-timeline-failure-account-blocked = { $agent }의 제공업체가 이 계정을 차단했어요.
chat-timeline-failure-provider-unavailable = { $agent }의 제공업체를 이용할 수 없어요.
chat-timeline-failure-invalid-request = 제공업체가 요청을 거부했어요.
chat-timeline-failure-model-unavailable = 이 계정에서는 해당 모델을 사용할 수 없어요.
chat-timeline-failure-context-full = 대화가 모델의 컨텍스트 창을 초과했어요.
# The sentence for a turn that hit a limit.
chat-timeline-limit-output = 모델이 이 턴의 출력 한도에 도달했어요.
chat-timeline-limit-turns = { $agent }이(가) 턴 한도에 도달했어요.
chat-timeline-limit-spend = { $agent }이(가) 이 턴의 지출 한도에 도달했어요.
chat-timeline-limit-attempts = { $agent }이(가) 시도 횟수 한도에 도달했어요.
# The sentence for a turn that was cancelled.
chat-timeline-cancelled-harness = { $agent }에서 턴을 취소했어요.
chat-timeline-cancelled-hook = 훅이 턴을 중지했어요.
# The second line of a rate-limit row whose reset has passed. $time is a clock time.
chat-timeline-reset-passed = { $time }에 제한이 풀렸어요.

# A tool call the daemon refused without asking, and why. $tool is the tool.
chat-timeline-refused-read-only = { $tool } 호출이 거부됐어요. 이 워크스페이스는 읽기 전용이에요.
chat-timeline-refused-plan-mode = { $tool } 호출이 거부됐어요. 계획 모드에서는 읽기만 할 수 있어요.
chat-timeline-refused-unvouched = { $tool } 호출이 거부됐어요. Ensemblr가 이 도구를 검증할 수 없어요.
chat-timeline-refused-afk = { $tool } 호출이 거부됐어요. 자리 비움 모드에서는 응답을 기다릴 수 없어요.
chat-timeline-refused-afk-history = { $tool } 호출이 거부됐어요. 자리 비움 모드에서는 병합하거나 기록을 다시 쓸 수 없어요.
chat-timeline-refused-compute-queue = { $tool } 호출이 거부됐어요. 리소스 사용량이 큰 명령은 실행 대기열에서 실행해요.
chat-timeline-refused-harness-launch = { $tool } 호출이 거부됐어요. 에이전트는 다른 에이전트를 Ensemblr 세션으로 시작해요.
chat-timeline-refused-linked-directory = { $tool } 호출이 거부됐어요. 연결된 디렉터리는 읽기 전용이에요.
chat-timeline-refused-other-worktree = { $tool } 호출이 거부됐어요. 하위 워크트리의 에이전트는 자신의 워크트리에만 쓸 수 있어요.
chat-timeline-refused-not-planning = { $tool } 호출이 거부됐어요. 계획 모드가 꺼져 있어요.
chat-timeline-refused-plan-enter = { $tool } 호출이 거부됐어요. 계획 모드는 사용자만 켤 수 있어요.
chat-timeline-refused-descendant = { $tool } 호출이 거부됐어요. 기본 에이전트만 계획을 제출하거나 사용자에게 질문할 수 있어요.
chat-timeline-refused-unreachable = { $tool } 호출이 거부됐어요. Ensemblr가 호출을 확인하지 못했어요.
chat-timeline-refused-connector-off = { $tool } 호출이 거부됐어요. 이 세션에서 해당 커넥터를 껐어요.
chat-timeline-refused-unanswered = { $tool } 호출이 거부됐어요. 제한 시간 안에 응답이 없었어요.

# The rule that refused a tool, as the Details of its row name it.
chat-timeline-rule-read-only = 권한 모드 · 읽기 전용
chat-timeline-rule-plan-mode = 이 세션에서 계획 모드가 켜져 있었어요
chat-timeline-rule-unvouched = Ensemblr가 검증하지 못한 도구
chat-timeline-rule-afk = 이 세션에서 자리 비움 모드가 켜져 있었어요
chat-timeline-rule-afk-history = 자리 비움 모드에서는 병합과 기록 재작성이 차단돼요
chat-timeline-rule-compute-queue = 리소스 사용량이 큰 명령은 실행 대기열을 거쳐요
chat-timeline-rule-harness-launch = 에이전트는 다른 에이전트를 Ensemblr 세션으로 시작해요
chat-timeline-rule-linked-directory = 연결된 디렉터리는 읽기 전용이에요
chat-timeline-rule-other-worktree = 하위 워크트리의 에이전트는 자신의 워크트리에만 쓸 수 있어요
chat-timeline-rule-not-planning = 계획 모드가 꺼져 있어 계획을 제출할 수 없어요
chat-timeline-rule-plan-enter = 계획 모드는 사용자만 켤 수 있어요
chat-timeline-rule-descendant = 기본 에이전트만 계획을 제출하거나 사용자에게 질문할 수 있어요
chat-timeline-rule-unreachable = 데몬이 호출을 확인하지 못했어요
chat-timeline-rule-connector-off = 이 세션에서 도구의 커넥터가 꺼져 있어요
chat-timeline-rule-unanswered = 승인 시간이 초과됐어요
# The Details line naming that rule. $rule is one of the lines above.
chat-timeline-rule = 규칙 · { $rule }

# The empty tab's first line. $agent is the Harness.
chat-timeline-new-chat = { $agent }와(과) 새 채팅
# The approval card's title. $agent is the Harness, or "The agent". $tool is the tool.
chat-timeline-wants-to-use = { $agent }에서 { $tool } 도구 사용을 요청했어요
# Which of the waiting requests or Questions shows, such as "1 of 3"; keep it short.
chat-timeline-position = { $index }/{ $of }
# The question card's title with one Question. $agent is the Harness, or "The agent".
chat-timeline-has-a-question = { $agent }에서 질문했어요
# The note field's placeholder. $agent is the Harness.
chat-timeline-note-for = { $agent }에 보낼 메모…
# The note field's placeholder when no Harness is known.
chat-timeline-note-for-agent = 에이전트에 보낼 메모…
# A Question's step whose header is too long for a tab; keep it short. $number counts from 1.
chat-timeline-step-title = 질문 { $number }
# The review's progress when every question is answered.
chat-timeline-all-answered = 모두 답변함
# The review's progress, such as "2 of 3 answered".
chat-timeline-answered-count = { $of }개 중 { $answered }개 답변함
# The key hint under a Question: the keys that choose, such as "↑↓ 1-4". $max is the highest number key.
# Same as English.
chat-timeline-choose-keys = ↑↓ 1-{ $max }
# The key hint under a Question that takes several options: what the keys do.
chat-timeline-choose-toggle = 선택 전환
# The key hint under a Question that takes one option: what the keys do.
chat-timeline-choose-choose = 선택

# A search call's target. $pattern is what it searched for, $path where.
chat-timeline-grep-in = { $path }에서 { $pattern } 검색
# The last line of a long tool input cut short. $count is how many lines are left out.
chat-timeline-input-more-lines = … { $count }줄 더
# A call row's sentence when it failed without saying why. $verb is the call's verb, such as Read.
chat-timeline-verb-failed = { $verb } 실패
# A background task row's tooltip. $id is the task's id.
chat-timeline-task-tip = 작업 { $id }
# Why a worktree merge was refused, as a clause inside the sentence about the merge.
chat-timeline-worktree-why-conflicts = 루트와 충돌이 발생해요
chat-timeline-worktree-why-child-dirty = 커밋하지 않은 변경 사항이 있어요
chat-timeline-worktree-why-root-dirty = 루트에 커밋하지 않은 변경 사항이 있어요
chat-timeline-worktree-why-child-busy = 워크트리의 세션이 아직 작업 중이에요
chat-timeline-worktree-why-nothing-to-merge = 병합할 변경 사항이 없어요
chat-timeline-worktree-why-git-too-old = Git 버전이 너무 오래됐어요
chat-timeline-worktree-why-not-live = 워크트리가 더 이상 활성 상태가 아니에요
chat-timeline-worktree-why-failed = 실패했어요
chat-timeline-tool-read = 읽기: { $target }
chat-timeline-tool-write = 쓰기: { $target }
chat-timeline-tool-edit = 편집: { $target }
chat-timeline-tool-patch = 패치: { $target }
chat-timeline-tool-bash = Bash: { $target }
chat-timeline-tool-grep = 텍스트 검색: { $target }
chat-timeline-tool-glob = 파일 이름 검색: { $target }
chat-timeline-tool-list = 목록 보기: { $target }
chat-timeline-tool-fetch = 가져오기: { $target }
chat-timeline-tool-search = 웹 검색: { $target }
chat-timeline-tool-subagent = 하위 에이전트: { $target }
chat-timeline-tool-tasks = 작업 목록

# A file's right click menu: a tool line's, or an opened picture's.
chat-timeline-open-in-tab = 탭에서 열기
chat-timeline-open-diff-in-tab = 탭에서 변경 내용 열기
chat-timeline-open-in-image-viewer = 이미지 뷰어에서 열기
chat-timeline-show-in-folder = 폴더에서 보기
