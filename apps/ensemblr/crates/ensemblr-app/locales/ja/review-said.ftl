## What a review action says once it is done, in a quiet toast; a refusal.

# The Session was busy and the Workspace holds follow-ups back.
review-said-refused-while-busy = エージェントは作業中です。このワークスペースでは、ターンが終わるまでフォローアップを保留します。

# Nothing was unresolved to attach.
review-said-nothing-to-attach = 添付できる未解決のスレッドはありません。

# Nothing conflicts, so there was nothing to resolve.
review-said-nothing-conflicts = 競合はありません。

# A toast: the branch was pushed and its upstream set.
review-said-pushed-with-upstream = ブランチをプッシュし、アップストリームを設定しました。

# A toast: the branch was pushed.
review-said-pushed = ブランチをプッシュしました。

# A toast: the agent was asked to commit and push.
review-said-asked-commit-and-push = エージェントにコミットとプッシュを依頼しました。

# A toast: the agent was asked to open a draft pull request. $forge is github, gitlab or other.
review-said-asked-create-draft-pr = { $forge ->
    [gitlab] エージェントにドラフトのマージリクエストの作成を依頼しました。
   *[other] エージェントにドラフトのプルリクエストの作成を依頼しました。
}

# A toast: the agent was asked to open the pull request. $forge is github, gitlab or other.
review-said-asked-create-pr = { $forge ->
    [gitlab] エージェントにマージリクエストの作成を依頼しました。
   *[other] エージェントにプルリクエストの作成を依頼しました。
}

# A toast: the agent was asked to update the pull request. $forge is github, gitlab or other.
review-said-asked-update-pr = { $forge ->
    [gitlab] エージェントにマージリクエストの更新を依頼しました。
   *[other] エージェントにプルリクエストの更新を依頼しました。
}

# A toast: the agent was asked to resolve the conflicts.
review-said-asked-resolve-conflicts = エージェントに競合の解消を依頼しました。

# A toast: the agent was asked to fix the failing checks.
review-said-asked-fix-errors = エージェントに失敗したチェックの修正を依頼しました。

# A toast: a review of the changes was started.
review-said-asked-review = 変更のレビューを開始しました。

# A toast: Add all to chat took ten threads. $of is how many were unresolved.
review-said-capped = 未解決の { $of }件のうち、最初の 10 件を添付しました。

# A toast: a discard found nothing to discard.
review-said-discarded-nothing = 破棄するものはありませんでした。

# A toast: tracked files were reverted. $count is how many.
review-said-discarded-reverted = { $count ->
   *[other] { $count }個のファイルを元に戻しました。
}

# A toast: untracked files were deleted. $count is how many.
review-said-discarded-deleted = { $count ->
   *[other] { $count }個のファイルを削除しました。
}

# A toast: some files were reverted and others deleted. $tracked and $untracked are the counts.
review-said-discarded-both = { $tracked }個のファイルを元に戻し、{ $untracked }個のファイルを削除しました。
