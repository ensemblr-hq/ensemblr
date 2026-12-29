## The merge and discard dialogs, and what a merge did.

# The summary's labels.
review-dialogs-checks = チェック

# Unresolved comments.
review-dialogs-comments = コメント

# Open todos.
review-dialogs-todos = ToDo

# What follows.
review-dialogs-after = マージ後

# The branches.
review-dialogs-branch = ブランチ

# Deleting a comment.
review-dialogs-delete-comment-title = このコメントを削除しますか？

# What goes with it.
review-dialogs-delete-comment-body = 返信も一緒に削除されます。この操作は取り消せません。

# How.
review-dialogs-method = 方法

# The card's step.
review-dialogs-card-done = カードは「完了」に移動します。

# The override, with its warning.
review-dialogs-override = それでもマージする（GitHub が拒否する場合があります）

# Merge.
review-dialogs-merge = マージ

# While it merges.
review-dialogs-merging = マージ中…

# The discard confirm while the discard runs.
review-dialogs-discarding = 破棄中…

# The summary is on its way. $forge is github, gitlab or other.
review-dialogs-preparing = マージした場合の結果を { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] フォージ
}に問い合わせています…

# The discard dialog's title once it couldn't ask: the daemon is gone.
review-dialogs-discard-failed = 変更を破棄できませんでした

# The discard dialog's button while it asks for the counts; keep it short.
review-dialogs-discard = 破棄

# The merge dialog's title once its summary couldn't be made.
review-dialogs-merge-failed = マージを準備できませんでした

# The same, leading the reason under Merge… in Checks.
review-dialogs-merge-failed-line = マージを準備できませんでした。

# The files changed between the preview and the confirm.
review-dialogs-stale = 開いた後にファイルが変更されました。現在の破棄内容は次のとおりです。

# The merge dialog's title. $number is the pull request's number, $forge is github, gitlab or other.
review-dialogs-merge-title = { $forge ->
    [gitlab] MR !{ $number } をマージ
   *[other] プルリクエスト #{ $number } をマージ
}

# A merge method in the dialog: squash the commits into one.
review-dialogs-method-squash = スカッシュ

# A merge method in the dialog: a merge commit.
review-dialogs-method-merge = マージコミット

# A merge method in the dialog: rebase.
review-dialogs-method-rebase = リベース

# The merge summary's Comments row when no comment is unresolved.
review-dialogs-comments-none = 未解決なし

# The merge summary's Comments row. $count is the number of unresolved comments.
review-dialogs-comments-count = 未解決 { $count }件

# The merge summary's Todos row when every todo is done.
review-dialogs-todos-none = すべて完了

# The merge summary's Todos row. $count is the number of open todos.
review-dialogs-todos-count = 未完了 { $count }件

# Why a pull request can't merge: it is a draft.
review-dialogs-blocker-draft = ドラフトです。先にレビュー可能にしてください。

# Why a pull request can't merge: checks fail. $names is a comma-separated list of check names.
review-dialogs-blocker-checks-failing = 失敗：{ $names }。

# Why a pull request can't merge: checks are still running. $count is how many.
review-dialogs-blocker-checks-pending = { $count ->
   *[other] { $count }件のチェックがまだ実行中です。
}

# Why a pull request can't merge: it conflicts with its base. $forge is github, gitlab or other.
review-dialogs-blocker-conflicts = { $forge ->
    [gitlab] ターゲットと競合しているため、GitLab はマージしません。
    [github] ベースと競合しているため、GitHub はマージしません。
   *[other] ベースと競合しているため、フォージはマージしません。
}

# Why a pull request can't merge: it isn't open.
review-dialogs-blocker-not-open = オープンではありません。

# A line in the merge summary: the issue the pull request closes. $url is the issue's address.
review-dialogs-closes = { $url } をクローズします。

# A line in the merge summary: further issues the merge also closes. $names is a comma-separated list of issue keys.
review-dialogs-closing-closes = { $names } もクローズします。

# A sentence in the post-merge toast: the further issues that were closed. $names is a comma-separated list of issue keys.
review-dialogs-closing-closed = { $names } もクローズしました。

# The merge summary and toast: further issues that were completed or canceled already. $names is a comma-separated list.
review-dialogs-closing-already-done = 完了済み：{ $names }。

# The merge summary and toast: further issues left open because the repository's Issue links don't take them. $names is a comma-separated list.
review-dialogs-closing-out-of-scope = このリポジトリの「{ settings-pane-issues }」の選択外のため、オープンのままです：{ $names }。

# The merge summary and toast: further issues past the limit. $limit is the limit, $names a comma-separated list.
review-dialogs-closing-over-limit = 上限の { $limit } 件を超えるため、オープンのままです：{ $names }。

# The merge summary and toast: keys more than one connected account knows. $names is a comma-separated list.
review-dialogs-closing-ambiguous = 接続中の複数のアカウントにあるため、オープンのままです：{ $names }。

# The merge summary and toast: keys or pages no connected account knows. $names is a comma-separated list.
review-dialogs-closing-not-found = 接続中のアカウントに見つかりません：{ $names }。

# The merge summary: further issues that couldn't be checked before the merge. $names is a comma-separated list, $reason says why.
review-dialogs-closing-unread = 確認できないため、オープンのままです：{ $names }。{ $reason ->
    [not-connected] 一致する接続済みのアカウントが 1 つに定まりません。
    [sign-in] トラッカーのアカウントで再サインインしてください。
    [refused] トラッカーがアクセスを拒否しました。
    [rate-limited] トラッカーがリクエストを制限しています。
    [unreachable] トラッカーに接続できませんでした。
    [rejected] トラッカーが変更を受け付けませんでした。
    [no-done-state] 移動先の完了ステータスがありません。
    [timed-out] 時間切れになりました。
   *[other] 理由は Ensemblr のログにあります。
}

# A sentence in the post-merge toast: further issues that couldn't be closed. $names is a comma-separated list, $reason says why.
review-dialogs-closing-failed = クローズできませんでした：{ $names }。{ $reason ->
    [not-connected] 一致する接続済みのアカウントが 1 つに定まりません。
    [sign-in] トラッカーのアカウントで再サインインしてください。
    [refused] トラッカーがアクセスを拒否しました。
    [rate-limited] トラッカーがリクエストを制限しています。
    [unreachable] トラッカーに接続できませんでした。
    [rejected] トラッカーが変更を受け付けませんでした。
    [no-done-state] 移動先の完了ステータスがありません。
    [timed-out] 時間切れになりました。
   *[other] 理由は Ensemblr のログにあります。
}

# The merge summary and toast: how many further issues past the named ones stay open. $count is the number.
review-dialogs-closing-unnamed = { $count ->
   *[other] ほかに { $count } 件の課題がオープンのままです。
}

# The merge summary on the local base branch: it will be fast-forwarded. $base is the branch name.
review-dialogs-base-fast-forward = ローカルの { $base } を早送りします。

# The merge summary on the local base branch: already up to date. $base is the branch name.
review-dialogs-base-up-to-date = ローカルの { $base } はすでに最新です。

# The merge summary on the local base branch: it has its own commits. $base is the branch name.
review-dialogs-base-diverged = ローカルの { $base } には独自のコミットがあるため、そのままにします。

# The merge summary on the local base branch: checked out in another worktree. $base is the branch name.
review-dialogs-base-checked-out-elsewhere = ローカルの { $base } は別のワークツリーでチェックアウトされているため、そのままにします。

# The merge summary on the local base branch: the setting is off. $base is the branch name.
review-dialogs-base-disabled = ローカルの { $base } はそのままにします（設定）。

# The merge summary on the local base branch: it has no upstream. $base is the branch name.
review-dialogs-base-no-upstream = ローカルの { $base } には追従するアップストリームがありません。

# The merge summary on the local base branch: not known until the merge. $base is the branch name.
review-dialogs-base-unknown = ローカルの { $base } を追従させられるかは、マージ後に表示されます。

# The merge dialog's line, and a toast sentence: the Workspace is archived.
review-dialogs-archive-yes = ワークスペースはアーカイブされます。

# The merge dialog's line: the Workspace stays open.
review-dialogs-archive-no = ワークスペースは開いたままです。

# A toast: the pull request joined the merge queue. $number is its number, $forge is github, gitlab or other: GitLab calls it a merge train.
review-dialogs-merged-queued = { $forge ->
    [gitlab] マージリクエスト !{ $number } がマージトレインに入りました。残りの処理はマージ後に行われます。
   *[other] プルリクエスト #{ $number } がマージキューに入りました。残りの処理はマージ後に行われます。
}

# The first sentence of the toast after a merge. $number is the pull request's number, $forge is github, gitlab or other. Later sentences are appended after a space.
review-dialogs-merged = { $forge ->
    [gitlab] !{ $number } をマージしました。
   *[other] #{ $number } をマージしました。
}

# A sentence in the post-merge toast: the linked issue was closed.
review-dialogs-issue-closed = 関連する課題をクローズしました。

# A sentence in the post-merge toast: the linked issue was already done.
review-dialogs-issue-already-done = 関連する課題はすでに完了していました。

# A sentence in the post-merge toast: the issue stayed open, with no reason on record (an old merge).
review-dialogs-issue-deferred = 関連する課題はオープンのままです。

# A sentence in the post-merge toast: the Linear issue stayed open because its account isn't connected.
review-dialogs-issue-unconnected-linear = 関連する Linear の課題はオープンのままです。対応する Linear アカウントが接続されていません。

# A sentence in the post-merge toast: the Kaneo issue stayed open because no account, or more than one, matches it.
review-dialogs-issue-unconnected-kaneo = 関連する Kaneo の課題はオープンのままです。一致する接続済みの Kaneo アカウントが 1 つに定まりません。

# A sentence in the post-merge toast: the issue couldn't be closed.
review-dialogs-issue-failed = 関連する課題をクローズできませんでした。理由は Ensemblr のログにあります。

# A sentence in the post-merge toast: the local base was fast-forwarded.
review-dialogs-local-base-fast-forwarded = ローカルのベースを早送りしました。

# A sentence in the post-merge toast: the local base has its own commits.
review-dialogs-local-base-diverged = ローカルのベースには独自のコミットがあるため、そのままにしました。

# A sentence in the post-merge toast: the base's checkout has changes.
review-dialogs-local-base-blocked = ローカルのベースを早送りできませんでした。チェックアウトに変更があります。

# A sentence in the post-merge toast: the base is checked out elsewhere.
review-dialogs-local-base-elsewhere = ローカルのベースは別の場所でチェックアウトされているため、そのままにしました。

# A sentence in the post-merge toast: the base couldn't be updated.
review-dialogs-local-base-unavailable = ローカルのベースを更新できませんでした。理由は Ensemblr のログにあります。

# A sentence in the post-merge toast: the base has no upstream.
review-dialogs-local-base-no-upstream = ローカルのベースには追従するアップストリームがありません。

# The discard dialog's title for every uncommitted change.
review-dialogs-discard-title-all = 未コミットの変更をすべて破棄しますか？

# The discard dialog's title for one file. $file is its path.
review-dialogs-discard-title-file = { $file } の変更を破棄しますか？

# The discard dialog's body when there is nothing to discard.
review-dialogs-discard-body-nothing = 破棄するものはありません。

# The discard dialog's body: tracked files go back to the last commit. $count is how many.
review-dialogs-discard-body-tracked = { $count ->
   *[other] { $count }個のファイルを最後のコミットの状態に戻します。この操作は取り消せません。
}

# The discard dialog's body: untracked files are deleted. $count is how many.
review-dialogs-discard-body-untracked = { $count ->
   *[other] Git が追跡していない { $count }個のファイルを削除します。この操作は取り消せません。
}

# The discard dialog's body: tracked files revert, untracked ones are deleted. $tracked and $untracked are the counts.
review-dialogs-discard-body-both = { $tracked }個のファイルを最後のコミットの状態に戻し、Git が追跡していない { $untracked }個のファイルを削除します。この操作は取り消せません。

# The agents that work in the Workspace while a discard is asked. $count is how many.
review-dialogs-running = { $count ->
   *[other] { $count }個のエージェントがこのワークスペースで作業中で、再び書き込む可能性があります。
}

# The discard dialog's confirm button. $count is the number of files.
review-dialogs-discard-button = { $count ->
   *[other] { $count }個のファイルを破棄
}

# The merge dialog's Method row on GitLab: the project's merge method, which no per-merge choice changes. $method is merge-commit, semi-linear (a merge commit, only after a rebase) or fast-forward.
review-dialogs-gitlab-method = { $method ->
    [merge-commit] マージコミット
    [semi-linear] マージコミット（先にリベース）
   *[fast-forward] ファストフォワード
}

# The merge dialog's squash toggle (GitLab): squash the commits into one.
review-dialogs-squash = コミットをスカッシュ

# Beside the squash toggle when the project's settings make it always squash.
review-dialogs-squash-always = このリポジトリでは常にスカッシュされます。

# Beside the squash toggle when the project's settings never allow a squash.
review-dialogs-squash-never = このリポジトリではスカッシュされません。
