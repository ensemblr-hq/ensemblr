## Child worktrees' words (phase 21, ADR 0205, 0206, 0208): what the mark in.

# A button's label: throws the child away, keeping a snapshot.
child-worktrees-discard = 破棄

# A row menu's item: merges the row's worktree back into the root.
child-worktrees-row-merge = マージバック

# A row menu's item: throws the row's worktree away, after asking.
child-worktrees-row-discard = ワークツリーを破棄…

# A row menu's item: a terminal in the row's worktree.
child-worktrees-row-terminal = ここでターミナルを開く

# A row menu's item: shows the row's worktree folder.
child-worktrees-row-reveal = フォルダを表示

# Why a row menu's terminal can't open: the daemon hasn't said where the
# worktree is.
child-worktrees-no-folder = このワークツリーのフォルダはまだ不明です

# Why a row menu's Reveal can't run: the folder is on another computer.
child-worktrees-folder-elsewhere = このワークツリーのフォルダは別のコンピューターにあります

# A mark's tooltip, its state line: the child that is cut and idle.
child-worktrees-mark-idle = ここでは何も実行されておらず、ルートより先行するものもありません

# A mark's state line: a Session works in the child.
child-worktrees-mark-working = エージェントがここで作業中です

# A mark's state line: commits wait to merge, nothing runs.
child-worktrees-mark-ready = マージ可能です

# A mark's state line: the last merge back was refused for conflicts.
child-worktrees-mark-conflicts = 前回のマージバックで競合しました

# A mark's state line: merged back into the root.
child-worktrees-mark-merged = ルートにマージ済み

# A mark's state line: discarded.
child-worktrees-mark-discarded = 破棄済み

# The confirm before a discard: what happens to the work.
child-worktrees-discard-body = セッションは閉じられ、ワークツリーは削除されます。作業内容はスナップショット参照として git に残ります。git が無視するファイルはそこに含まれず、削除されます。

# The new chat's dialog: its title.
child-worktrees-new-chat-title = 子ワークツリーで新規チャット
# The new chat's dialog: its name field's note.
child-worktrees-new-chat-note = ワークツリーの名前です。ブランチはルートの現在のコミットから作られます。
# The new chat's dialog: its button.
child-worktrees-new-chat-ok = 作成してチャット
# The merge picker's title.
child-worktrees-merge-title = ワークツリーをマージ
# The discard picker's title.
child-worktrees-discard-pick-title = ワークツリーを破棄
# The terminal picker's title.
child-worktrees-terminal-pick-title = ワークツリーでターミナルを開く
# The reveal picker's title.
child-worktrees-reveal-pick-title = ワークツリーのフォルダを表示
# The pickers' note when the Workspace has no live child.
child-worktrees-no-children = このワークスペースに子ワークツリーはありません。
# The worktree picker's tooltip, on All files and Changes.
child-worktrees-picker-tip = ファイルと変更を表示するワークツリーを選択
# The worktree picker's entry and label for the root worktree.
child-worktrees-picker-root = ルート
# The confirm before a discard: its title. $name is the Child worktree's name.
child-worktrees-discard-title = { $name } を破棄しますか？

# The confirm before a Merge Back: its title. $name is the Child worktree's name.
child-worktrees-merge-confirm-title = { $name } をマージバックしますか？

# The confirm before a Merge Back: what is deleted and what stays.
child-worktrees-merge-confirm-body = マージ後、Ensemblr は子ワークツリーを削除します。そこにある git が無視するファイル（.env など）は削除されます。.context はワークスペースに残ります。
# A mark's drift, one part: commits the child is ahead of the root. Parts are joined with ' · '.
child-worktrees-drift-ahead = { $count }件先行
# A mark's drift, one part: commits the child is behind the root.
child-worktrees-drift-behind = { $count }件遅れ
# A mark's drift when the child and the root are level.
child-worktrees-drift-level = ルートと同じ
# A mark's uncommitted files. $count is how many.
child-worktrees-uncommitted = { $count ->
   *[other] 未コミットのファイル { $count }個
}
# The line after a refusal's file list when it was cut. $count is how many files the list leaves out.
child-worktrees-more-line = ほか { $count }個
# Why merging back was refused: git is too old.
child-worktrees-refusal-git-too-old = マージバックには git 2.38 以降が必要ですが、このコンピューターの git は古いバージョンです。
# Why merging back was refused: the root worktree has no branch checked out.
child-worktrees-refusal-root-detached = ルートワークツリーがブランチ上にありません。そこでブランチをチェックアウトしてから、マージしてください。
# Why merging back was refused: agents still work in the child. $count is how many.
child-worktrees-refusal-child-busy = { $count ->
   *[other] このワークツリーで作業中のエージェントが { $count }個あります。停止してから、マージしてください。
}
# Why merging back was refused: the child has uncommitted changes. A file list follows.
child-worktrees-refusal-child-dirty = このワークツリーに未コミットの変更があります。コミットするか破棄してから、マージしてください。
# Why merging back was refused: the child has no new commits.
child-worktrees-refusal-nothing-to-merge = マージするものがありません。このワークツリーには、ルートにないコミットがありません。
# Why merging back was refused: it would conflict. A file list follows.
child-worktrees-refusal-conflicts = マージすると競合するため、何も変更していません。次のファイルは両方で異なっています。
# Why merging back was refused: the root worktree has uncommitted changes. A file list follows.
child-worktrees-refusal-root-dirty = ルートワークツリーに未コミットの変更があります。コミットするか破棄してから、マージしてください。
# Why merging back was refused: the child is already merged or discarded.
child-worktrees-refusal-not-live = このワークツリーはすでにマージまたは破棄されています。
# What a cut says when the root's uncommitted files stayed behind. $count is how many.
child-worktrees-cut-without = { $count ->
   *[other] 最後のコミットから作成しました。未コミットのファイル { $count }個はルートに残っています。
}
# A toast: the worktree couldn't be cut. $message is the daemon's reason.
child-worktrees-failure-cut-refused = ワークツリーを作成できませんでした：{ $message }
# A toast: the worktree no longer exists.
child-worktrees-failure-not-found = そのワークツリーはありません。
