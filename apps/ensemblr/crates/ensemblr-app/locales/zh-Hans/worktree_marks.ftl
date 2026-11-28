## The words of where a child worktree shows outside the Agents panel.

# The arrow between a child's branch and the root's, in the title band.
# Same as English.
worktree-marks-into = →

# A chat tab's tip line and the title band's tip: the child worktree and its branch.
worktree-marks-works-in = 工作树 { $name }（分支 { $branch }）

# A sub-agent's header line. $name is the Child worktree, $branch its branch, $root the Root worktree's branch it merges into.
worktree-marks-header = 在工作树 { $name }（分支 { $branch }）中工作 · 将合并到 { $root }

# The title band chip's tip, on three lines: where the open tab runs and what it merges into.
worktree-marks-chip-tip = 工作树 { $name }
    { $branch }
    将合并到 { $root }

# The first line of the tip on a sidebar row's or Board card's worktree count. $count is how many live Child worktrees.
worktree-marks-count-tip = { $count } 个子工作树

# One line of that tip: a live child's name and branch.
# Same as English.
worktree-marks-count-child = { $name } · { $branch }

# One line of that tip: a live child's name, branch and how many of its Sessions work.
worktree-marks-count-child-working = { $name } · { $branch } · { $working } 个智能体正在工作

# A timeline card while start_conversation cuts a worktree from the Root worktree's branch.
worktree-marks-cutting-from = 正在从 { $root } 创建工作树 { $name }

# A timeline card while start_conversation cuts a worktree.
worktree-marks-cutting = 正在创建工作树 { $name }

# A timeline card: a worktree was cut from the Root worktree's branch.
worktree-marks-cut-from = 已从 { $root } 创建工作树 { $name }

# A timeline card: a worktree was cut.
worktree-marks-cut = 已创建工作树 { $name }

# A timeline card: a child was merged back into the Root worktree's branch. $count is the number of files.
worktree-marks-merged-into-files = 已将 { $name } 合并到 { $root }，共 { $count } 个文件

# A timeline card: a child was merged back into the Root worktree's branch.
worktree-marks-merged-into = 已将 { $name } 合并到 { $root }

# A timeline card: a child was merged back. $count is the number of files.
worktree-marks-merged-files = 已合并 { $name }，共 { $count } 个文件

# A timeline card: a child was merged back.
worktree-marks-merged = 已合并 { $name }

# A timeline card while a child merges into the Root worktree's branch.
worktree-marks-merging-into = 正在将 { $name } 合并到 { $root }

# A timeline card while a child merges back.
worktree-marks-merging = 正在合并 { $name }

# A timeline card: a merge was refused. $reason is the reason.
worktree-marks-refused = 无法合并 { $name }：{ $reason }

# A timeline card: a merge was refused, with the files it names in parentheses. $files is a comma-separated list.
worktree-marks-refused-files = 无法合并 { $name }：{ $reason }（{ $files }）

# A timeline card: a child was discarded and a snapshot kept. $snapshot is the snapshot's name.
worktree-marks-discarded-kept = 已丢弃 { $name }，保留为 { $snapshot }

# A timeline card: a child was discarded.
worktree-marks-discarded = 已丢弃 { $name }

# A timeline card while a child is being discarded.
worktree-marks-discarding = 正在丢弃 { $name }

# The action a Child worktree call attempted. $verb is the operation's verb, $name the worktree.
worktree-marks-attempt = { $verb } 工作树 { $name }
