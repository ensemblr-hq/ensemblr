## Builder C's words (phase 11): the attach-and-link button and its menu, the linked row, the offer to link a folder outside the Workspace, the prompt's Restore item, the checkpoint picker, and the restore dialog.

# The attach-and-link button's tooltip.
agent-files-menu = 폴더나 요약을 첨부하거나 디렉터리 연결
# The attach-and-link button's label while no directory is linked.
agent-files-add = 폴더 추가
# The menu's heading over the directories linked lately.
agent-files-recent = 최근 항목
# The menu's heading over the Workspace's saved Session summaries, shown only when there is one to attach.
agent-files-summaries = 요약
# A summary's row: its title and when it was saved.
# Same as English.
agent-files-summary-row = { $title } · { $ago }
# The menu's Recent heading with nothing under it.
agent-files-no-recent = 아직 연결된 디렉터리가 없어요
# The folder picker's accept button for Attach Folder….
agent-files-pick-attach = 첨부
# The folder picker's accept button for Link Directory….
agent-files-pick-link = 연결
# The linked row's label.
agent-files-linked = 연결됨
# The linked row's tooltip: what a link lets the agent do, and what it doesn't hold back (ADR 0109).
agent-files-linked-tooltip = 에이전트가 이 폴더를 읽을 수 있어요. 파일 도구로는 쓸 수 없지만, 권한 모드에서 확인을 요구하지 않으면 셸 명령으로 쓸 수 있어요.
# The linked row while a turn runs and the change waits.
agent-files-pending = 다음 메시지를 보낼 때 적용
# A linked directory's remove button.
agent-files-unlink = 연결 해제
# The offer's button.
agent-files-link-it = 디렉터리 연결
# The offer's dismiss button.
agent-files-dismiss = 닫기
# The offer beside a folder the Workspace doesn't hold.
agent-files-outside = { $path } 경로는 이 워크스페이스 밖에 있어요.
# A prompt's menu item.
agent-files-restore-item = 이 턴 전의 파일로 복원…
# Why a prompt's Restore item is off. Case: turns-running.
agent-files-blocked-turns-running = 이 워크스페이스의 에이전트가 작업을 마칠 때까지 기다려 주세요.
# Why a prompt's Restore item is off. Case: disconnected.
agent-files-blocked-disconnected = Ensemblr가 데몬에 연결되어 있지 않아요.
# Why a prompt's Restore item is off. Case: pruned.
agent-files-blocked-pruned = 이 체크포인트는 사라졌어요. 최신 200개만 보관해요.
# The restore dialog's title once the restore failed.
agent-files-restore-failed = 파일을 복원하지 못했어요
# The picker's title.
agent-files-picker-title = 체크포인트 복원
# The picker's line under its title.
agent-files-picker-note = 턴이 시작될 때마다 워크스페이스의 파일을 저장해요. 시작 전 상태로 되돌릴 턴을 선택해 주세요.
# The picker with nothing to list.
agent-files-picker-empty = 아직 체크포인트가 없어요. 턴이 시작될 때마다 저장돼요.
# A backup's line in the picker: the files as they were before a restore.
agent-files-backup = 복원하기 전의 파일
# A checkpoint whose chat is gone.
agent-files-no-chat = 닫힌 채팅
# How long ago, in the picker's words.
agent-files-ago-just-now = 방금
# How long ago, in the picker's words.
agent-files-ago-minutes = { $minutes }분 전
# How long ago, in the picker's words.
agent-files-ago-hours = { $hours }시간 전
# How long ago, in the picker's words.
agent-files-ago-yesterday = 어제
# How long ago, in the picker's words.
agent-files-ago-days = { $days }일 전
# `files` files.
agent-files-count-files = 파일 { $files }개
# The restore dialog's title.
agent-files-restore-title-some = '{ $prompt }' 이전 상태로 파일을 복원할까요?
# The restore dialog's title. Case: none.
agent-files-restore-title-none = 이 턴 이전 상태로 파일을 복원할까요?
# The dialog's heading over the files.
agent-files-files-change-none = 변경된 파일이 없어요.
# The dialog's heading over the files.
agent-files-files-change = 파일 { $files }개 변경
# The dialog's promise.
agent-files-backup-note = 되돌릴 수 있도록 현재 파일을 먼저 체크포인트에 저장해요.
# The commits since the checkpoint, which stay.
agent-files-commits-since = 이후에 만든 커밋 { $commits }개는 유지돼요. 그 변경 사항은 스테이징되지 않은 상태로 표시돼요.
# What a restore does to one file. Case: remove.
agent-files-undo-remove = 삭제됨
# What a restore does to one file. Case: revert.
agent-files-undo-revert = 되돌림
# What a restore does to one file. Case: bring-back.
agent-files-undo-bring-back = 복구됨
# The checkbox under the files.
agent-files-branch = 여기서 대화도 분기
# Asks the daemon again after a load failed.
agent-files-retry = 다시 시도
# The dialog's Cancel.
agent-files-cancel = 취소
# The dialog's confirm.
agent-files-restore = 파일 복원
# The confirm while the restore runs.
agent-files-restoring = 복원 중…
# The toast once it's done.
agent-files-restored = 파일 { $files }개를 복원했어요. 복원 전 파일은 체크포인트에 있어요.
