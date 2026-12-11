## Daemon notices: what went differently from what was asked, without failing. Each shows in a toast.

# A toast when the base branch wasn't refreshed first. $reason is one of the notices-refresh-skip messages.
notices-base-refresh-skipped = 기준 브랜치를 먼저 새로고침하지 못했어요. 사유: { $reason }
# A toast when a new Workspace started from the local base branch.
notices-forked-from-local-base = 업스트림보다 앞선 로컬 기준 브랜치에서 시작했어요.
# A toast when no base branch is known.
notices-no-base-branch = 기준 브랜치를 알 수 없어 아직 변경 사항을 비교할 수 없어요.
# A toast when archiving kept a branch the Workspace adopted.
notices-branch-kept-adopted = 워크스페이스가 채택한 브랜치라 그대로 두어요.
# A toast when setup didn't run again.
notices-setup-skipped = 의존하는 항목이 바뀌지 않아 설정 스크립트를 다시 실행하지 않았어요.
# A toast when the archive script failed. $status is its exit status.
notices-archive-script-failed = 보관 스크립트가 실패했어요(상태 코드 { $status }).
# A toast when the archive script was cut short without a status.
notices-archive-script-unfinished = 보관 스크립트가 완료되지 않았어요.
# A toast when restoring couldn't put the archived changes back.
notices-archived-changes-not-applied = 보관 후 브랜치가 바뀌어 보관된 변경 사항을 복원하지 않았어요.
# A toast when a rename was refused and the Workspace kept its name.
notices-name-kept = 워크스페이스 이름을 유지했어요.
# A toast when Continue started a branch from this one. $reason is one of the notices-forked-because messages.
notices-forked-from-head = 새 브랜치를 현재 브랜치에서 시작하고 이전 기준을 유지해요. 사유: { $reason }

# Why Continue kept the previous base; reads after a colon, lowercase.
notices-forked-because-base-unresolved = 기준 브랜치를 가져오지 못함
notices-forked-because-diverged = 병합된 풀 리퀘스트나 병합 요청에 없는 커밋이 브랜치에 있음
notices-forked-because-replay-conflicted = 요청의 HEAD 이후에 만든 커밋이 새 기준과 충돌함

# Why the base branch wasn't refreshed; reads after a colon, lowercase.
notices-refresh-skip-offline = 오프라인 상태
notices-refresh-skip-no-upstream = 업스트림 없음
notices-refresh-skip-diverged = 업스트림과 분기됨
notices-refresh-skip-dirty = 체크아웃에 변경 사항이 있음
notices-refresh-skip-checked-out = 다른 위치에 체크아웃되어 있음
notices-refresh-skip-fetch-failed = 가져오기 실패
