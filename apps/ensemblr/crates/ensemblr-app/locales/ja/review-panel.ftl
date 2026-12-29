## The right panel's words: its tabs, All files, Changes and Go to File.

# The source menu's first two items.
review-panel-all-changes = すべての変更

# The uncommitted changes, as the source menu names them.
review-panel-uncommitted = 未コミットの変更

# The source menu's group of commits.
review-panel-commits = コミット

# The uncommitted changes, on the strip's chip that leaves them.
review-panel-uncommitted-short = 未コミット

# The source menu's button.
review-panel-choose-source = 表示する変更を選択

# The chip that goes back to All changes.
review-panel-show-all = すべての変更を表示

# The grouping toggle, while the list is flat.
review-panel-group-by-folder = フォルダごとにグループ化

# The grouping toggle, while the list is by folder.
review-panel-show-as-list = リストで表示

# The Agents tab's toggle, while closed agents are hidden.
review-panel-show-closed-agents = 閉じたエージェントを表示

# The Agents tab's toggle, while closed agents show.
review-panel-hide-closed-agents = 閉じたエージェントを隠す

# The same toggle beside the count of closed agents: hides them.
review-panel-hide = 隠す

# The same toggle beside the count of closed agents: shows them.
review-panel-show = 表示

# How many of the Workspace's agents are closed.
review-panel-closed-agents = { $count ->
    [0] 閉じたエージェントはありません
   *[other] 閉じたエージェント: { $count }
}

# What the banner offers.
review-panel-operation-next = 競合を解消して続行するか、エージェントに依頼してください。

# The list is on its way.
review-panel-loading = 変更を読み込んでいます…

# A large folder: it doesn't open by itself.
review-panel-large = 大きなフォルダです。開くと一覧表示します。

# The worktree's first page is on its way.
review-panel-listing = 一覧化中…

# An open folder that holds nothing.
review-panel-empty-folder = このフォルダーは空です。

# An empty worktree.
review-panel-empty-worktree = このワークツリーは空です。

# Go to File's field.
review-panel-search-placeholder = ファイルへ移動

# All files' tool, which opens Go to File.
review-panel-go-to-file = ファイルへ移動

# Nothing matched.
review-panel-no-match = 一致するファイルはありません。

# The index is still being built.
review-panel-indexing = ワークツリーをまだインデックス中です。まもなく一致する項目が増えるかもしれません。

# The panel with nothing to show: no Workspace.
review-panel-no-workspace = 変更をレビューするワークスペースを選択してください。

# A row's Viewed toggle on a file already viewed: what clicking it does.
review-panel-mark-not-viewed = 未確認に戻す

# A row's Viewed toggle on a file not yet viewed: what clicking it does.
review-panel-mark-viewed = 確認済みにする

# The heading over the conflicted files.
review-panel-group-conflicts = 競合

# The heading over the changed files.
review-panel-group-changes = 変更

# A file's status as one letter, which carries it without colour: added. Keep it to one character.
review-panel-letter-added = 追

# A file's status as one letter: untracked. Keep it to one character.
review-panel-letter-untracked = 未

# A file's status as one letter: modified. Keep it to one character.
review-panel-letter-modified = 変

# A file's status as one letter: deleted. Keep it to one character.
review-panel-letter-deleted = 削

# A file's status as one letter: renamed. Keep it to one character.
review-panel-letter-renamed = 名

# A file's status as one letter: conflicted. Keep it to one character.
# Same as English.
review-panel-letter-conflicted = !

# A file's status in words, the letter's tooltip and accessible name: added.
review-panel-status-added = 追加

# A file's status in words: not tracked by git yet.
review-panel-status-untracked = 未追跡

# A file's status in words: modified.
review-panel-status-modified = 変更

# A file's status in words: deleted.
review-panel-status-deleted = 削除

# A file's status in words: renamed.
review-panel-status-renamed = 名前変更

# A file's status in words: in conflict.
review-panel-status-conflicted = 競合

# A Changes row's accessible name. $name is the file, $status its status in words.
review-panel-file-label = { $name }、{ $status }

# The banner shown when a merge stopped on conflicts.
review-panel-operation-merge = マージが競合のため停止しました。

# The banner shown when a rebase stopped on conflicts.
review-panel-operation-rebase = リベースが競合のため停止しました。

# The banner shown when a cherry-pick stopped on conflicts.
review-panel-operation-cherry-pick = チェリーピックが競合のため停止しました。

# The banner shown when a revert stopped on conflicts.
review-panel-operation-revert = リバートが競合のため停止しました。

# Why the Changes list isn't the whole of what was asked: there is no base branch.
review-panel-degraded-no-base = ベースブランチが不明なため、未コミットの変更を表示しています。

# Why the Changes list isn't the whole of what was asked: the repository couldn't be read.
review-panel-degraded-unreadable = Ensemblr はリポジトリを読み取れませんでした。直前の一覧を表示しています。

# The title of the empty state when the source shown has no changes.
review-panel-no-changes-title = まだ変更なし

# The line under that title.
review-panel-no-changes-line = 編集すると、ここに表示されます。

# The title of the empty state when there are no uncommitted changes.
review-panel-nothing-uncommitted-title = 未コミットの変更なし

# The line under that title.
review-panel-nothing-uncommitted-line = すべてコミット済みです。

# A folder's unlisted rest. $count is how many entries are not shown.
review-panel-more = 他 { $count }件

# What Go to File's keys do. $open and $attach are key chords such as ↵ and ⌘↵.
review-panel-search-hint = { $open } で開く · { $attach } でチャットに添付
