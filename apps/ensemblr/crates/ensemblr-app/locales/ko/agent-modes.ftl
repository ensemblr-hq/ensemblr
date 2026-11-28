## Builder A's words (phase 11): the Plan and AFK toggles and their tooltips, the review bar, the Plan card, and the compute queue's panel.

# The Plan Mode toggle.
agent-modes-plan = 계획 모드
# The AFK toggle.
agent-modes-afk = 자리 비움
# What Plan Mode does, in the toggle's tooltip (Ensemblr 0.2 ADR 0060: name the behaviour).
agent-modes-plan-does = 파일을 읽고 계획을 세워요. 승인할 때까지 쓰기 작업을 하지 않아요.
# What AFK does.
agent-modes-afk-does = 확인 없이 작업하고 풀 리퀘스트를 열어요. 병합은 하지 않아요.
# The review bar while a plan waits.
agent-modes-plan-ready-titled = 계획 검토 대기 · { $title }
# Why the draft can't be sent while a plan waits, and what happens to it.
agent-modes-locked = 결정할 때까지 메시지를 보낼 수 없어요. 작성한 내용은 승인할 때 함께 보내요.
# The review bar while the user refines the plan.
agent-modes-refining = 계획 수정 중. 바꿀 내용을 보내 주세요
# Opens the plan.
agent-modes-open-plan = 계획 열기
# Open plan's tooltip.
agent-modes-open-plan-does = 전체 계획 보기
# Approves the plan.
agent-modes-approve = 승인
# Approve's tooltip.
agent-modes-approve-does = 계획 모드가 꺼지고 에이전트가 계획을 실행해요
# Asks for changes.
agent-modes-refine = 수정 요청
# Refine's tooltip.
agent-modes-refine-does = 바꿀 내용을 작성하면 에이전트가 전체 계획을 수정해요
# Hands the plan to a new chat.
agent-modes-hand-off = 넘기기
# Hand off's tooltip.
agent-modes-hand-off-does = 이 워크스페이스의 새 채팅에서 계획을 실행해요
# Hand off on this chat's model.
agent-modes-same-model = 같은 모델
# The Plan card's revision.
agent-modes-revision = 수정본 { $revision }
# Under a cut plan.
agent-modes-show-more = 더 보기
# Under an opened plan.
agent-modes-show-less = 접기
# The timeline's line for a decision on the plan. Case: approved.
agent-modes-decided-approved = 계획을 승인했어요
# The timeline's line for a decision on the plan. Case: refining.
agent-modes-decided-refining = 계획 수정을 요청했어요
# The timeline's line for a decision on the plan. Case: handed-off.
agent-modes-decided-handed-off = 계획을 새 채팅으로 넘겼어요
# The timeline's line for a decision on the plan. Case: dismissed.
agent-modes-decided-dismissed = 계획 모드를 꺼서 계획을 보류했어요
# The compute queue's panel.
agent-modes-queue = 실행 대기열
# The panel's count badge, as the screen reader says it.
agent-modes-jobs = 작업 { $count }개
# A job that waits for a slot.
agent-modes-queued = 대기 순서 { $position }번
# Runs a queued job now, past the slots.
agent-modes-start-now = 지금 시작
# Cancels a job.
agent-modes-cancel = 취소
# Opens a job's log.
agent-modes-open-log = 로그 열기
# A job's Workspace, `place`, on the Machine `machine` whose queue it is in, while the app has several Environments.
# Same as English.
agent-modes-on-machine = { $place } · { $machine }
# Show Compute Queue with nothing in it.
agent-modes-queue-empty = 실행 대기열이 비어 있어요.
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-workspace = 워크스페이스의 { $path } 경로에 있어요.
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-place = { $place }의 { $path } 경로에 있어요.

# A mode toggle's tooltip while the mode is on: its name, then what it does.
agent-modes-toggle-tip-on = { $name } 켬. { $does }
# A mode toggle's tooltip while the mode is off: its name, then what it does.
agent-modes-toggle-tip-off = { $name } 끔. { $does }

# The review bar while a plan waits and has no title.
agent-modes-plan-ready-untitled = 계획 검토 대기

# A job that runs, with the time it has run as hours:minutes:seconds or minutes:seconds.
agent-modes-running = 실행 중 { $time }
