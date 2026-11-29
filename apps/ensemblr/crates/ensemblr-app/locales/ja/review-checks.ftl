## The Checks tab's words: the pull request and its pill, the sections.

# The repository isn't on GitHub: the Checks tab's first line.
review-checks-not-github = GitHub 上にないため、追跡する PR はありません

# The tab is on its way.
review-checks-loading = GitHub に問い合わせています…

# The title field.
review-checks-title-placeholder = タイトル

# The description field.
review-checks-body-placeholder = 説明

# The buttons.
review-checks-create-pr = PR を作成

# The open pull request, with the editor's words.
review-checks-update-pr = プルリクエストを更新

# Out of draft.
review-checks-mark-ready = レビュー可能にする

# The merge dialog.
review-checks-merge = マージ

# The failing checks, to the agent: the band says they fail beside it.
review-checks-fix = 修正

# The conflicts, to the agent.
review-checks-resolve = 競合を解消

# Ask GitHub now.
review-checks-refresh = 更新

review-checks-edit-pr = タイトルと説明を編集

# The pull request on GitHub, as a tooltip and as a menu row.
review-checks-open-on-github = GitHub で開く

# The pull request's tooltip: its state, then the way to GitHub. $state is the state in words.
review-checks-state-open-on-github = { $state } · GitHub で開く

# The status band's menu of the actions its button doesn't show.
review-checks-more-actions = その他

# The band's button and its menu's row for Update pull request.
review-checks-short-update-pr = PR を更新

# The spinner in the action's place while the Workspace's agents work.
review-checks-agents-working = エージェント作業中：マージは作業の完了を待ちます

# A merged PR's first action (ADR 0156).
review-checks-continue = 続ける

# Continue, in its tooltip.
review-checks-continue-tip = 更新されたベースから新しいブランチを作り、ここで作業を続けます

# The comments, to the chat.
review-checks-add-all = すべてチャットに追加

# Push.
review-checks-push = プッシュ

# Commit and push.
review-checks-commit-push = コミットしてプッシュ

# The deployment preview.
review-checks-preview = プレビュー

# The preview's link.
review-checks-open-preview = プレビューを開く

# The new todo's field.
review-checks-todo-placeholder = ToDo を追加

# A todo's toggle, while it isn't done.
review-checks-todo-done = 完了にする

# A todo's toggle, once it is done.
review-checks-todo-undone = 未完了に戻す

# A todo's remove button.
review-checks-remove-todo = 削除

# An outdated comment's pill.
review-checks-outdated = 古い

# A resolved thread's pill.
review-checks-resolved = 解決済み

# A pull request's pill: draft.
review-checks-pill-draft = ドラフト

# A pull request's pill: open.
review-checks-pill-open = オープン

# A pull request's pill: checking.
review-checks-pill-checking = チェック実行中

# A pull request's pill: failing.
review-checks-pill-failing = チェック失敗

# A pull request's pill: conflicting.
review-checks-pill-conflicting = 競合

# A pull request's pill: ready.
review-checks-pill-ready = マージ可能

# A pull request's pill: merged.
review-checks-pill-merged = マージ済み

# A pull request's pill: closed.
review-checks-pill-closed = クローズ済み

# The band's words over what is left: uncommitted.
review-checks-band-uncommitted = 未コミットの変更

# The band's words over what is left: unpushed.
review-checks-band-unpushed = 未プッシュの変更

# The band's words over what is left: conflicts.
review-checks-band-conflicts = 競合

# A Checks section's heading: checks.
review-checks-section-checks = チェック

# A Checks section's heading: comments.
review-checks-section-comments = コメント

# A Checks section's heading: todos.
review-checks-section-todos = 自分の ToDo

# A Checks section's heading: branch.
review-checks-section-branch = Git のステータス

# A Checks section's heading: conflicts.
review-checks-section-conflicts = 競合

# What an empty Checks section says: checks.
review-checks-empty-checks = このプルリクエストに、GitHub から報告されたチェックはありません。

# What an empty Checks section says: comments.
review-checks-empty-comments = コメントはまだありません。差分の行番号をクリックするとコメントできます。

# What an empty Checks section says: todos.
review-checks-empty-todos = やることはありません。

# What an empty Checks section says: conflicts.
review-checks-empty-conflicts = 競合はありません。

# A check's state in words: pass.
review-checks-state-pass = 成功

# A check's state in words: fail.
review-checks-state-fail = 失敗

# A check's state in words: pending.
review-checks-state-pending = 実行中

# A check's state in words: skipped.
review-checks-state-skipped = スキップ済み

# A check's state in words: cancelled.
review-checks-state-cancelled = キャンセル済み

# The Checks tally, one part: how many checks fail. Parts are joined with ' · '.
review-checks-tally-failing = 失敗 { $count }

# The Checks tally, one part: how many checks are running.
review-checks-tally-running = 実行中 { $count }

# The Checks tally, one part: how many checks passed.
review-checks-tally-passed = 成功 { $count }

# The Checks tally, one part: how many checks were skipped.
review-checks-tally-skipped = スキップ { $count }

# A check row's accessible name. $name is the check, $state its state in words.
review-checks-check-label = { $name }：{ $state }

# The pull request's branches line. $number is the pull request number, $head and $base are branch names.
review-checks-branches = #{ $number } · { $head } → { $base }

# The Checks tab when GitHub couldn't be asked: gh isn't installed. $since says since when, such as '4 min ago'.
review-checks-refresh-failed-unavailable = GitHub に問い合わせできません。GitHub の CLI（gh）がインストールされていないか、起動できません。最初の失敗は{ $since }です。表示内容は古い可能性があります。

# The Checks tab when GitHub couldn't be asked: gh isn't signed in. $since says since when.
review-checks-refresh-failed-not-authenticated = GitHub に問い合わせできません。gh にサインインしていません。下のコマンドを実行してください。最初の失敗は{ $since }です。表示内容は古い可能性があります。

# The Checks tab when GitHub couldn't be asked: rate limited. $since says since when.
review-checks-refresh-failed-rate-limited = GitHub に問い合わせできません。GitHub がリクエストを制限しています。最初の失敗は{ $since }です。表示内容は古い可能性があります。

# The Checks tab when GitHub couldn't be asked: gh failed. $since says since when.
review-checks-refresh-failed-failed = GitHub に問い合わせできません。gh が失敗しました。理由は Ensemblr のログにあります。最初の失敗は{ $since }です。表示内容は古い可能性があります。

# The preview chip's tooltip when the link is Vercel's.
review-checks-open-vercel-preview = Vercel のプレビューを開く

# The preview chip's tooltip when the link is Netlify's.
review-checks-open-netlify-preview = Netlify のプレビューを開く

# A row of the band's overflow menu: create a pull request. Keep it short.
review-checks-menu-create-pr = PR を作成

# A row of the band's overflow menu: create a draft pull request. Keep it short.
review-checks-menu-create-draft-pr = ドラフト PR を作成…

# A row of the band's overflow menu: create the pull request on GitHub's site. Keep it short.
review-checks-menu-create-pr-on-github = GitHub で PR を作成

# The branch facts: nothing is uncommitted.
review-checks-uncommitted-none = 未コミットの変更なし

# The branch facts: how many files are uncommitted.
review-checks-uncommitted = { $count ->
   *[other] 未コミット { $count } ファイル
}

# The merge summary when files conflict. $count is how many.
review-checks-merge-blocked-conflicts = { $count ->
   *[other] 競合する { $count } ファイルのためブロック中
}

# The merge summary when checks fail. $count is how many.
review-checks-merge-blocked-failing = { $count ->
   *[other] 失敗した { $count }件のチェックのためブロック中
}

# The merge summary while checks run. $count is how many.
review-checks-merge-waiting = { $count ->
   *[other] 実行中のチェック{ $count }件の完了待ち
}

# The merge summary when nothing blocks. $count is the commits ahead, $base the base branch.
review-checks-merge-merges = { $count }件のコミットを { $base } にマージ

# One item of the merge summary's second line: open todos. The items are joined with ' · ' and the first letter of the line is capitalised.
review-checks-merge-open-todos = { $count ->
   *[other] 未完了の ToDo { $count }件
}

# One item of the merge summary's second line: unresolved comments.
review-checks-merge-unresolved-comments = { $count ->
   *[other] 未解決のコメント { $count }件
}

# The branch facts: the branch was never pushed.
review-checks-unpushed-never = まだプッシュされていません

# The branch facts: nothing to push. $upstream is the upstream branch.
review-checks-unpushed-up-to-date = { $upstream } と同期済み

# The branch facts: commits not pushed. $count is how many, $upstream the upstream branch.
review-checks-unpushed = { $count ->
   *[other] { $upstream } に未プッシュのコミット { $count }件
}

# The branch against its base. $ahead and $behind are commit counts, $base is the base branch.
review-checks-against = { $base } より { $ahead }件先行、{ $behind }件遅れ

# A conflict's kind after its file: a merge or rebase is in progress.
review-checks-conflict-unmerged = 未マージ

# A conflict's kind after its file: it conflicts with the base branch.
review-checks-conflict-with-base = ベースと競合

# Who wrote a comment: the user.
review-checks-author-you = 自分

# Who wrote a comment: an agent whose Session has no name.
review-checks-author-agent = エージェント

# The Comments heading's count of unresolved threads.
review-checks-unresolved = 未解決 { $count }

# A fold's count row for checks that passed or were skipped.
review-checks-fold-passed = 成功またはスキップ { $count }

# A fold's count row for resolved threads.
review-checks-fold-resolved = { $count ->
   *[other] 解決済みのスレッド { $count }件
}
