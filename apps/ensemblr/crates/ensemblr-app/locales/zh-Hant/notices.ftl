## Daemon notices: what went differently from what was asked, without failing. Each shows in a toast.

# A toast when the base branch wasn't refreshed first. $reason is one of the notices-refresh-skip messages.
notices-base-refresh-skipped = 未先更新基底分支：{ $reason }。
# A toast when a new Workspace started from the local base branch.
notices-forked-from-local-base = 已從本機基底分支開始，該分支領先上游。
# A toast when no base branch is known.
notices-no-base-branch = 目前沒有已知的基底分支，暫時無法比較變更。
# A toast when archiving kept a branch the Workspace adopted.
notices-branch-kept-adopted = 工作區已採用該分支，因此分支會保留。
# A toast when setup didn't run again.
notices-setup-skipped = 設定指令碼所依賴的項目沒有變更，因此未再次執行。
# A toast when the archive script failed. $status is its exit status.
notices-archive-script-failed = 封存指令碼執行失敗，狀態碼為 { $status }。
# A toast when the archive script was cut short without a status.
notices-archive-script-unfinished = 封存指令碼未執行完畢。
# A toast when restoring couldn't put the archived changes back.
notices-archived-changes-not-applied = 分支在封存後已有變動，因此未還原封存的變更。
# A toast when a rename was refused and the Workspace kept its name.
notices-name-kept = 工作區保留原名稱。
# A toast when Continue started a branch from this one. $reason is one of the notices-forked-because messages.
notices-forked-from-head = 新分支從目前分支建立，並保留原本的基底：{ $reason }。

# Why Continue kept the previous base; reads after a colon, lowercase.
notices-forked-because-base-unresolved = 無法擷取基底分支
notices-forked-because-diverged = 分支有已合併的拉取請求或合併請求未包含的提交
notices-forked-because-replay-conflicted = 請求最新提交之後新增的提交與新基底衝突

# Why the base branch wasn't refreshed; reads after a colon, lowercase.
notices-refresh-skip-offline = 你目前離線
notices-refresh-skip-no-upstream = 沒有上游分支
notices-refresh-skip-diverged = 已與上游分支分岔
notices-refresh-skip-dirty = 目前的工作樹有變更
notices-refresh-skip-checked-out = 已在其他位置取出
notices-refresh-skip-fetch-failed = 擷取失敗
