## Daemon notices: what went differently from what was asked, without failing. Each shows in a toast.

# A toast when the base branch wasn't refreshed first. $reason is one of the notices-refresh-skip messages.
notices-base-refresh-skipped = 未先刷新基准分支：{ $reason }。
# A toast when a new Workspace started from the local base branch.
notices-forked-from-local-base = 已从本地基准分支开始，该分支领先于上游分支。
# A toast when no base branch is known.
notices-no-base-branch = 基准分支未知，暂时无法比较变更。
# A toast when archiving kept a branch the Workspace adopted.
notices-branch-kept-adopted = 工作区已接管并保留此分支。
# A toast when setup didn't run again.
notices-setup-skipped = 初始化脚本的依赖项未发生变化，因此未重新运行。
# A toast when the archive script failed. $status is its exit status.
notices-archive-script-failed = 归档脚本执行失败，状态码为 { $status }。
# A toast when the archive script was cut short without a status.
notices-archive-script-unfinished = 归档脚本未执行完毕。
# A toast when restoring couldn't put the archived changes back.
notices-archived-changes-not-applied = 分支在归档后发生变化，归档的变更未恢复。
# A toast when a rename was refused and the Workspace kept its name.
notices-name-kept = 工作区保留了原名称。
# A toast when Continue started a branch from this one. $reason is one of the notices-forked-because messages.
notices-forked-from-head = 新分支从当前分支创建，并沿用原基准：{ $reason }。

# Why Continue kept the previous base; reads after a colon, lowercase.
notices-forked-because-base-unresolved = 无法获取基准分支
notices-forked-because-diverged = 此分支包含已合并的拉取请求或合并请求中没有的提交
notices-forked-because-replay-conflicted = 请求最新提交之后的提交与新基准分支冲突

# Why the base branch wasn't refreshed; reads after a colon, lowercase.
notices-refresh-skip-offline = 当前离线
notices-refresh-skip-no-upstream = 没有上游分支
notices-refresh-skip-diverged = 已与上游分支分叉
notices-refresh-skip-dirty = 检出的工作树中有变更
notices-refresh-skip-checked-out = 已在其他工作树中检出
notices-refresh-skip-fetch-failed = 获取失败
