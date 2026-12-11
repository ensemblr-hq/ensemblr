## Daemon notices: what went differently from what was asked, without failing. Each shows in a toast.

# A toast when the base branch wasn't refreshed first. $reason is one of the notices-refresh-skip messages.
notices-base-refresh-skipped = ベースブランチを事前に更新しませんでした：{ $reason }。
# A toast when a new Workspace started from the local base branch.
notices-forked-from-local-base = アップストリームより進んでいるローカルのベースブランチから開始しました。
# A toast when no base branch is known.
notices-no-base-branch = ベースブランチが不明なため、まだ変更を比較できません。
# A toast when archiving kept a branch the Workspace adopted.
notices-branch-kept-adopted = ワークスペースが引き継いだブランチなので、ブランチは残ります。
# A toast when setup didn't run again.
notices-setup-skipped = 依存するものが変わっていないため、セットアップは再実行されませんでした。
# A toast when the archive script failed. $status is its exit status.
notices-archive-script-failed = アーカイブスクリプトがステータス { $status } で失敗しました。
# A toast when the archive script was cut short without a status.
notices-archive-script-unfinished = アーカイブスクリプトが完了しませんでした。
# A toast when restoring couldn't put the archived changes back.
notices-archived-changes-not-applied = アーカイブ後にブランチが動いたため、アーカイブした変更は戻されませんでした。
# A toast when a rename was refused and the Workspace kept its name.
notices-name-kept = ワークスペース名は変わりませんでした。
# A toast when Continue started a branch from this one. $reason is one of the notices-forked-because messages.
notices-forked-from-head = 新しいブランチはこのブランチから始まり、以前のベースを維持します：{ $reason }。

# Why Continue kept the previous base; reads after a colon, lowercase.
notices-forked-because-base-unresolved = ベースブランチを取得できませんでした
notices-forked-because-diverged = マージ済みのプルリクエストまたはマージリクエストにないコミットがブランチにあります
notices-forked-because-replay-conflicted = リクエストの先頭より後のコミットが新しいベースと競合しました

# Why the base branch wasn't refreshed; reads after a colon, lowercase.
notices-refresh-skip-offline = オフラインです
notices-refresh-skip-no-upstream = アップストリームがありません
notices-refresh-skip-diverged = アップストリームと分岐しています
notices-refresh-skip-dirty = チェックアウトに変更があります
notices-refresh-skip-checked-out = 別の場所でチェックアウトされています
notices-refresh-skip-fetch-failed = フェッチに失敗しました
