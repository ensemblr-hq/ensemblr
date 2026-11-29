## The words of where a child worktree shows outside the Agents panel.

# The arrow between a child's branch and the root's, in the title band.
# Same as English.
worktree-marks-into = →

# A chat tab's tip line and the title band's tip: the child worktree and its branch.
worktree-marks-works-in = 工作樹 { $name } 位於 { $branch } 分支

# A sub-agent's header line. $name is the Child worktree, $branch its branch, $root the Root worktree's branch it merges into.
worktree-marks-header = 在 { $name } 的 { $branch } 分支作業 · 合併回 { $root }

# The title band chip's tip, on three lines: where the open tab runs and what it merges into.
worktree-marks-chip-tip = 工作樹 { $name }
    { $branch }
    合併回 { $root }

# The first line of the tip on a sidebar row's or Board card's worktree count. $count is how many live Child worktrees.
worktree-marks-count-tip = { $count } 個子工作樹

# One line of that tip: a live child's name and branch.
# Same as English.
worktree-marks-count-child = { $name } · { $branch }

# One line of that tip: a live child's name, branch and how many of its Sessions work.
worktree-marks-count-child-working = { $name } · { $branch } · { $working } 個代理程式作業中

# A timeline card while start_conversation cuts a worktree from the Root worktree's branch.
worktree-marks-cutting-from = 正在從 { $root } 建立工作樹 { $name }

# A timeline card while start_conversation cuts a worktree.
worktree-marks-cutting = 正在建立工作樹 { $name }

# A timeline card: a worktree was cut from the Root worktree's branch.
worktree-marks-cut-from = 已從 { $root } 建立工作樹 { $name }

# A timeline card: a worktree was cut.
worktree-marks-cut = 已建立工作樹 { $name }

# A timeline card: a child was merged back into the Root worktree's branch. $count is the number of files.
worktree-marks-merged-into-files = 已將 { $name } 合併回 { $root }：{ $count } 個檔案

# A timeline card: a child was merged back into the Root worktree's branch.
worktree-marks-merged-into = 已將 { $name } 合併回 { $root }

# A timeline card: a child was merged back. $count is the number of files.
worktree-marks-merged-files = 已合併 { $name }：{ $count } 個檔案

# A timeline card: a child was merged back.
worktree-marks-merged = 已合併 { $name }

# A timeline card while a child merges into the Root worktree's branch.
worktree-marks-merging-into = 正在將 { $name } 合併回 { $root }

# A timeline card while a child merges back.
worktree-marks-merging = 正在合併 { $name }

# A timeline card: a merge was refused. $reason is the reason.
worktree-marks-refused = 無法合併 { $name }：{ $reason }

# A timeline card: a merge was refused, with the files it names in parentheses. $files is a comma-separated list.
worktree-marks-refused-files = 無法合併 { $name }：{ $reason }（{ $files }）

# A timeline card: a child was discarded and a snapshot kept. $snapshot is the snapshot's name.
worktree-marks-discarded-kept = 已捨棄 { $name }，並保留為 { $snapshot }

# A timeline card: a child was discarded.
worktree-marks-discarded = 已捨棄 { $name }

# A timeline card while a child is being discarded.
worktree-marks-discarding = 正在捨棄 { $name }

# The action a Child worktree call attempted. $verb is the operation's verb, $name the worktree.
worktree-marks-attempt = { $verb }工作樹 { $name }
