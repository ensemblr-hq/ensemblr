## Phase 11's words (ADR 0115): the commands' labels and what each `agent` failure code says, the lead's; Builder A's words for the toggles, the review bar, the Plan card and the queue's panel are in `modes`, Builder C's for chips, the linked row, the checkpoint picker and the restore dialog in `files`.

# What a phase 11 command is called in every menu. Case: toggle-plan-mode.
agent-label-toggle-plan-mode = 계획 모드
# What a phase 11 command is called in every menu. Case: toggle-afk-mode.
agent-label-toggle-afk-mode = 자리 비움
# What a phase 11 command is called in every menu. Case: approve-plan.
agent-label-approve-plan = 계획 승인
# What a phase 11 command is called in every menu. Case: refine-plan.
agent-label-refine-plan = 계획 수정
# What a phase 11 command is called in every menu. Case: hand-off-plan.
agent-label-hand-off-plan = 계획 넘기기…
# What a phase 11 command is called in every menu. Case: open-plan.
agent-label-open-plan = 계획 열기
# What a phase 11 command is called in every menu. Case: restore-checkpoint.
agent-label-restore-checkpoint = 체크포인트 복원…
# What a phase 11 command is called in every menu. Case: attach-folder.
agent-label-attach-folder = 폴더 첨부…
# What a phase 11 command is called in every menu. Case: link-directory.
agent-label-link-directory = 디렉터리 연결…
# What a phase 11 command is called in every menu. Case: show-compute-queue.
agent-label-show-compute-queue = 실행 대기열 보기
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-review-pending.
agent-failure-plan-tool-disconnected = Harness가 Ensemblr의 계획 도구에 연결되지 않아 계획 모드를 사용할 수 없습니다. 다시 연결한 후 시도하세요.
agent-failure-plan-review-pending = 검토를 기다리는 계획이 있어요. 먼저 승인하거나 수정하거나 다른 채팅으로 넘겨 주세요.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: not-planning.
agent-failure-not-planning = 이 채팅은 계획 모드가 아니에요.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: no-pending-plan.
agent-failure-no-pending-plan = 검토를 기다리는 계획이 없어요.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-plan-too-long = 계획은 { $limit }자까지 작성할 수 있어요.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-write-failed.
agent-failure-plan-write-failed = 계획을 저장하지 못했어요. 마지막 버전은 그대로 있어요.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-not-found.
agent-failure-checkpoint-not-found = 이 체크포인트는 정리됐거나 생성된 적이 없어요.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-turns-running = 이 워크스페이스에서 에이전트 { $running }개가 작업 중이에요. 완료될 때까지 기다리거나 중지해 주세요.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-failed.
agent-failure-checkpoint-failed = 체크포인트를 읽거나 복원하지 못했어요.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-linked-directory-not-absolute = 전체 경로가 아니어서 { $path } 경로를 연결할 수 없어요.
# A directory the user tried to link: nothing exists at the path.
agent-failure-linked-directory-missing = 해당 위치에 아무것도 없어 { $path } 경로를 연결할 수 없어요.
# A directory the user tried to link: the path is a file.
agent-failure-linked-directory-not-directory = 폴더가 아니어서 { $path } 경로를 연결할 수 없어요.
# A directory the user tried to link: the path is the filesystem root.
agent-failure-linked-directory-root = 디스크 전체를 가리키는 { $path } 경로는 연결할 수 없어요.
# A directory the user tried to link: it is inside the Workspace the agent already reads.
agent-failure-linked-directory-inside-workspace = 에이전트가 이미 읽을 수 있는 워크스페이스 안의 { $path } 경로는 따로 연결할 수 없어요.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-too-many-linked-directories = 채팅당 디렉터리를 { $limit }개까지 연결할 수 있어요.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: unknown-job.
agent-failure-unknown-job = 해당 작업은 이미 대기열에서 빠졌어요.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-connector-locked = 이 세션에서는 { $server } 설정을 바꿀 수 없어요.
