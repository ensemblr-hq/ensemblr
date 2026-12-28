## Words for moving a Workspace to another Environment (phase 19, part C4): the dialog, the progress on a row or card, History's moved-away row, the banner of a Move that waits, and what each refusal says.

# The menu's and palette's label.
moving-move-to = 다른 기기로 이동…
# The dialog's title.
moving-title = { $workspace } 이동
# What a Move does, under the title.
moving-body = 파일, 푸시하지 않은 커밋, 세션이 함께 이동해요. 이동이 완료되면 이 기기의 사본을 보관해요.
# Above the list of Environments.
moving-move-target = 이동할 기기
# A greyed row's second line.
moving-unreachable = 지금 연결할 수 없음
# While the check runs.
moving-checking = { $machine } 및 이 기기에서 이동할 수 있는 항목을 확인하는 중…
# The check itself failed.
moving-check-failed = 이 워크스페이스를 확인할 수 없어요.
# What stays behind.
moving-stays = 열려 있는 터미널은 닫혀요. Git이 무시하는 파일은 이동하지 않고 이 컴퓨터에서 삭제돼요. 다만 .context는 함께 이동하고, ‘복사할 파일’에 해당하는 파일은 이 컴퓨터의 보관본에 남아요.
# The confirm button.
moving-confirm = { $machine }(으)로 이동
# The confirm button before a target is checked.
moving-confirm-plain = 이동
# Over a list of what is running.
moving-busy-title = 다음 작업이 끝날 때까지 기다리세요.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-turn = { $session }에서 턴이 진행 중이에요.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-queued = { $session }에 대기 중인 메시지가 { $count }개 있어요.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-run-script = { $name } 스크립트가 실행 중이에요.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it. Case: setup.
moving-busy-setup = 설정 스크립트가 실행 중이에요.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-job = { $label } 항목이 실행 대기열에서 기다리고 있어요.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-signed-in = { $machine }에서 { $name }에 로그인해야 그곳에서 세션을 계속할 수 있어요.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-installed = { $machine }에 { $name }을(를) 설치해야 그곳에서 세션을 계속할 수 있어요.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-no-models = { $machine }의 { $name }에 사용할 수 있는 모델이 없어 그곳에서 세션을 계속할 수 없어요.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-unsupported = { $machine }에서 { $name }이(가) 실행되지 않아 그곳에서 세션을 계속할 수 없어요.
# How much moves.
moving-size = 약 { $size } 크기의 데이터가 이동해요.
# The Move is over what one carries, and what is largest.
# Same as English.
moving-too-large-part = { $name } ({ $size })
# The Move is over what one carries, and what is largest.
moving-too-large = 워크스페이스 크기({ $size })가 이동 한도({ $limit })를 초과해요.
# The Move is over what one carries, and what is largest.
moving-too-large-parts = 워크스페이스 크기({ $size })가 이동 한도({ $limit })를 초과해요. 큰 항목({ $parts })을 정리한 뒤 다시 시도하세요.
# The Project has no remote.
moving-no-remote = 이 프로젝트에 원격 저장소가 없어 { $machine }에 복제할 수 없어요.
# A Move's step, on a row or card, after "Moving to {machine}".
moving-checking-step = 확인 중
# Cloning the Project there.
moving-cloning-step = 프로젝트 복제 중
# Writing the package.
moving-packing-step = 압축 중
# Unpacking on the target.
moving-unpacking-step = 압축 해제 중
# The commit point.
moving-finishing-step = 이 기기에서 보관 중
# The last step.
moving-committing-step = 활성화 중
# Sending, with a percentage.
moving-sending-step = 전송 중 { $percent }%
# A row's and card's progress line.
moving-moving-to = { $machine }(으)로 이동 중 · { $step }
# A sidebar row's shorter line: the step is in its tooltip.
moving-moving-short = { $machine }(으)로 이동 중…
# The Cancel icon's tooltip.
moving-cancel-tip = 이동 취소
# History's line on the copy a Move left.
moving-moved-to = { $machine }(으)로 이동 완료
# What Restore asks of a moved-away copy.
moving-restore-ask = 이제 { $workspace }은(는) { $machine }에 있어요. 이 사본도 복원할까요?
# The question's confirm button.
moving-restore-anyway = 이 사본 복원
# A Move that archived here and waits for the target.
moving-waiting = { $machine }에서 이동을 완료하기를 기다리는 중
# The banner's button.
moving-retry = 다시 시도
# History's short line for a Move that waits on its target; the machine is in its tip.
moving-waiting-short = 이동 대기 중
# A finished arrival's toast.
moving-finished = { $workspace }의 { $machine } 이동 완료
# A Move that came through.
moving-moved = { $workspace } 워크스페이스를 { $machine }(으)로 이동했어요.
# A Move the user cancelled.
moving-cancelled = { $workspace } 이동을 중단했어요. 워크스페이스는 이 기기에 그대로 있어요.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-moving = { $workspace }은(는) 이미 이동 중이에요.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-not-live = { $workspace }이(가) 활성 상태가 아니어서 이동할 수 없어요.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-same-environment = { $workspace }은(는) 이미 { $machine }에 있어요.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-disk-full = { $machine }의 여유 공간({ $free })이 이동에 필요한 공간({ $needed })보다 부족해요.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-already-here = { $workspace }은(는) 이미 { $machine }에서 활성 상태예요.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-diverged = { $machine }의 { $branch }에 이 워크스페이스에 없는 커밋이 있어 이동하지 않았어요.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-checked-out = { $machine }의 { $display }에 { $branch } 브랜치가 체크아웃되어 있어 이동하지 않았어요.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-base-missing = { $machine }에서 워크스페이스에 필요한 커밋을 가져오지 못해 이동하지 않았어요. { $machine }에서 프로젝트의 원격 저장소에 연결할 수 있는지, 커밋이 그 저장소에 남아 있는지 확인한 뒤 다시 시도하세요.
# What a refusal says, for the dialog's alert and the failure toast. Case: expired.
moving-refused-expired = 이동 시간이 초과되어 중단했어요. 이동한 항목은 없어요.
# What a refusal says, for the dialog's alert and the failure toast. Case: hash-mismatch.
moving-refused-hash-mismatch = 이동 중에 파일이 바뀌어 이동하지 않았어요. 다시 시도하세요.
# What a refusal says, for the dialog's alert and the failure toast. Case: out-of-order-unknown-committed.
moving-refused-out-of-order-unknown-committed = 두 기기의 이동 상태가 일치하지 않아 이동하지 않았어요. 다시 시도하세요.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-names-collide = { $machine }에서 { $first } 파일과 { $second } 파일을 구분할 수 없어 이동하지 않았어요. 둘 중 하나의 이름을 바꾼 뒤 다시 시도하세요.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-has-child-worktrees = { $workspace }에 하위 워크트리가 있어요. 루트에 병합하거나 폐기한 뒤 이동하세요.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-failed = 이동 실패({ $reason }). 이동한 항목은 없어요.

# What a busy Workspace names when the Session has no name: used in the lines that say where a turn runs or messages wait.
moving-busy-a-session = 세션

# What a Move's check says for a destination whose name isn't known yet, inside a sentence.
moving-the-target = 대상 기기
