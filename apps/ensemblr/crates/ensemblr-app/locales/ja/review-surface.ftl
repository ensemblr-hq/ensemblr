## The code surface's words: its toolbar, its notices, a gap's buttons.

# The toolbar's toggles.
review-surface-unified = 統合

# Side by side.
review-surface-split = 分割

# Why split is off.
review-surface-split-narrow = 分割表示には 900 px の幅が必要です。ウィンドウを広げるか、パネルを閉じてください。

# The wrap toggle's tooltip: long lines wrap.
review-surface-wrap = 長い行を折り返す

# The hidden characters toggle's tooltip.
review-surface-hidden = 非表示文字を表示

# The whole file toggle's tooltip: the whole file around the changes.
review-surface-whole = ファイル全体を表示

# The file is viewed.
review-surface-viewed = 確認済み

# The menu that holds wrap, hidden characters and whole file on a narrow
# surface.
review-surface-view = 表示

# Its items, in Title Case as menu items are.
review-surface-menu-wrap = 行を折り返す

# Hidden characters, in the View menu.
review-surface-menu-hidden = 非表示文字を表示

# The whole file, in the View menu.
review-surface-menu-whole = ファイル全体を表示

# A Markdown file's source.
review-surface-source = ソース

# A Markdown file's preview.
review-surface-preview = プレビュー

# A file outside the worktree: read-only.
review-surface-outside = ワークスペース外

# A gap's buttons.
review-surface-gap-up = ↑ 20

# From its bottom.
review-surface-gap-down = ↓ 20

# The document is on its way.
review-surface-loading = 開いています…

# Nothing changed in it.
review-surface-no-diff = このファイルに変更はありません。

# A picture whose file couldn't be read from its Machine.
review-surface-picture-unfetched = この画像を読み込めませんでした。

# An empty file.
review-surface-empty-file = このファイルは空です。

# The composer.
review-surface-composer-placeholder = コメントを入力

# Its send button.
review-surface-post = コメント

# Its cancel button.
review-surface-cancel = キャンセル

# While it sends.
review-surface-posting = 投稿中…

# A comment on the whole file.
review-surface-on-file = このファイルについて

# A thread's actions.
review-surface-resolve = 解決

# Open it again.
review-surface-reopen = 再オープン

# Answer it.
review-surface-reply = 返信

# The reply field, empty.
review-surface-reply-placeholder = 返信を入力…

# To the chat.
review-surface-to-chat = チャットに追加

# The file's diff, from a thread.
review-surface-open-diff = 差分を開く

# Gone.
review-surface-delete = 削除

# The row menu's copy items.
review-surface-copy-line = 行をコピー

# The whole hunk.
review-surface-copy-hunk = ハンクをコピー

# A comment on the line.
review-surface-comment-here = 行にコメント

# Its one action.
review-surface-ask-agent = エージェントに解決を依頼

# A dialog that couldn't load: asks again.
review-surface-try-again = 再試行

# A notice: a side is over the display limit. $lines is the side's line count, already formatted with separators.
review-surface-truncated = { $lines }行のうち最初の 20,000 行を表示しています。残りは大きすぎるため表示できません。

# A binary file's line. $old and $new are the sizes before and after, such as 14.2 KB.
review-surface-binary-changed = バイナリファイル：変更前 { $old }、変更後 { $new }。

# A binary file's line when it is new. $size is its size.
review-surface-binary-added = バイナリファイル、{ $size }。

# A binary file's line when it was deleted. $size is its former size.
review-surface-binary-deleted = バイナリファイル、{ $size }、削除済み。

# A binary file's line with no sizes.
review-surface-binary = バイナリファイル。

# A gap's button when one line is hidden.
review-surface-gap-all-one = 非表示の 1 行を表示

# A gap's button for all of its hidden lines. $lines is the count, formatted with separators.
review-surface-gap-all = 非表示の { $lines }行を表示

# The reply dialog's title when the user answers their own comment.
review-surface-reply-to-you = 自分のコメントに返信

# The reply dialog's title. $author is whoever wrote the comment, such as @mkovacs.
review-surface-reply-to = { $author } に返信

# A resolved thread, collapsed. $by is who resolved it.
review-surface-resolved-by = { $by } が解決

# The conflict view's line during a merge or rebase, with the sides next to each other.
review-surface-conflict-in-progress-split = 未マージ：左が自分側、右が相手側です。

# The conflict view's line during a merge or rebase, with one side above the other.
review-surface-conflict-in-progress = 未マージ：自分側、相手側の順に表示しています。

# The conflict view's line for a branch that would conflict with its base, sides next to each other.
review-surface-conflict-against-base-split = マージするとベースと競合します：左がこのブランチ、右がベースです。

# The conflict view's line for a branch that would conflict with its base, one side above the other.
review-surface-conflict-against-base = マージするとベースと競合します：このブランチ、ベースの順に表示しています。

# A thread's action: open it on its forge. $forge is github, gitlab or other.
review-surface-on-forge = { $forge ->
    [github] GitHub で開く
    [gitlab] GitLab で開く
   *[other] フォージで開く
}
