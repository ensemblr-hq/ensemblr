## The words of where a child worktree shows outside the Agents panel.

# The arrow between a child's branch and the root's, in the title band.
# Same as English.
worktree-marks-into = →

# A chat tab's tip line and the title band's tip: the child worktree and its branch.
worktree-marks-works-in = ワークツリー { $name }（{ $branch }）

# A sub-agent's header line. $name is the Child worktree, $branch its branch, $root the Root worktree's branch it merges into.
worktree-marks-header = { $name }（{ $branch }）で作業中 · { $root } にマージ

# The title band chip's tip, on three lines: where the open tab runs and what it merges into.
worktree-marks-chip-tip = ワークツリー { $name }
    { $branch }
    { $root } にマージ

# The first line of the tip on a sidebar row's or Board card's worktree count. $count is how many live Child worktrees.
worktree-marks-count-tip = { $count ->
   *[other] 子ワークツリー { $count }個
}

# One line of that tip: a live child's name and branch.
worktree-marks-count-child = { $name } · { $branch }

# One line of that tip: a live child's name, branch and how many of its Sessions work.
worktree-marks-count-child-working = { $name } · { $branch } · { $working }件が作業中

# A timeline card while start_conversation cuts a worktree from the Root worktree's branch.
worktree-marks-cutting-from = { $root } からワークツリー { $name } を作成中

# A timeline card while start_conversation cuts a worktree.
worktree-marks-cutting = ワークツリー { $name } を作成中

# A timeline card: a worktree was cut from the Root worktree's branch.
worktree-marks-cut-from = { $root } からワークツリー { $name } を作成しました

# A timeline card: a worktree was cut.
worktree-marks-cut = ワークツリー { $name } を作成しました

# A timeline card: a child was merged back into the Root worktree's branch. $count is the number of files.
worktree-marks-merged-into-files = { $name } を { $root } にマージしました：{ $count ->
   *[other] { $count } ファイル
}

# A timeline card: a child was merged back into the Root worktree's branch.
worktree-marks-merged-into = { $name } を { $root } にマージしました

# A timeline card: a child was merged back. $count is the number of files.
worktree-marks-merged-files = { $name } をマージしました：{ $count ->
   *[other] { $count } ファイル
}

# A timeline card: a child was merged back.
worktree-marks-merged = { $name } をマージしました

# A timeline card while a child merges into the Root worktree's branch.
worktree-marks-merging-into = { $name } を { $root } にマージ中

# A timeline card while a child merges back.
worktree-marks-merging = { $name } をマージ中

# A timeline card: a merge was refused. $reason is the reason.
worktree-marks-refused = { $name } のマージは拒否されました：{ $reason }

# A timeline card: a merge was refused, with the files it names in parentheses. $files is a comma-separated list.
worktree-marks-refused-files = { $name } のマージは拒否されました：{ $reason }（{ $files }）

# A timeline card: a child was discarded and a snapshot kept. $snapshot is the snapshot's name.
worktree-marks-discarded-kept = { $name } を破棄し、{ $snapshot } として保持しました

# A timeline card: a child was discarded.
worktree-marks-discarded = { $name } を破棄しました

# A timeline card while a child is being discarded.
worktree-marks-discarding = { $name } を破棄中

# The action a Child worktree call attempted. $verb is the operation's verb, $name the worktree.
worktree-marks-attempt = ワークツリー { $name } を{ $verb }
