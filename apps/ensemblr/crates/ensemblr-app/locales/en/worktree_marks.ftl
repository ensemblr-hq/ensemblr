## The words of where a child worktree shows outside the Agents panel.

# The arrow between a child's branch and the root's, in the title band.
worktree-marks-into = →

# A chat tab's tip line and the title band's tip: the child worktree and its branch.
worktree-marks-works-in = Worktree { $name } on { $branch }

# A sub-agent's header line. $name is the Child worktree, $branch its branch, $root the Root worktree's branch it merges into.
worktree-marks-header = Works in { $name } on { $branch } · merges into { $root }

# The title band chip's tip, on three lines: where the open tab runs and what it merges into.
worktree-marks-chip-tip = Worktree { $name }
    { $branch }
    Merges into { $root }

# The first line of the tip on a sidebar row's or Board card's worktree count. $count is how many live Child worktrees.
worktree-marks-count-tip = { $count ->
    [one] { $count } child worktree
   *[other] { $count } child worktrees
}

# One line of that tip: a live child's name and branch.
worktree-marks-count-child = { $name } · { $branch }

# One line of that tip: a live child's name, branch and how many of its Sessions work.
worktree-marks-count-child-working = { $name } · { $branch } · { $working } working

# A timeline card while start_conversation cuts a worktree from the Root worktree's branch.
worktree-marks-cutting-from = Cutting worktree { $name } from { $root }

# A timeline card while start_conversation cuts a worktree.
worktree-marks-cutting = Cutting worktree { $name }

# A timeline card: a worktree was cut from the Root worktree's branch.
worktree-marks-cut-from = Cut worktree { $name } from { $root }

# A timeline card: a worktree was cut.
worktree-marks-cut = Cut worktree { $name }

# A timeline card: a child was merged back into the Root worktree's branch. $count is the number of files.
worktree-marks-merged-into-files = Merged { $name } into { $root }: { $count ->
    [one] 1 file
   *[other] { $count } files
}

# A timeline card: a child was merged back into the Root worktree's branch.
worktree-marks-merged-into = Merged { $name } into { $root }

# A timeline card: a child was merged back. $count is the number of files.
worktree-marks-merged-files = Merged { $name }: { $count ->
    [one] 1 file
   *[other] { $count } files
}

# A timeline card: a child was merged back.
worktree-marks-merged = Merged { $name }

# A timeline card while a child merges into the Root worktree's branch.
worktree-marks-merging-into = Merging { $name } into { $root }

# A timeline card while a child merges back.
worktree-marks-merging = Merging { $name }

# A timeline card: a merge was refused. $reason is the reason.
worktree-marks-refused = Merge of { $name } refused: { $reason }

# A timeline card: a merge was refused, with the files it names in parentheses. $files is a comma-separated list.
worktree-marks-refused-files = Merge of { $name } refused: { $reason } ({ $files })

# A timeline card: a child was discarded and a snapshot kept. $snapshot is the snapshot's name.
worktree-marks-discarded-kept = Discarded { $name }, kept as { $snapshot }

# A timeline card: a child was discarded.
worktree-marks-discarded = Discarded { $name }

# A timeline card while a child is being discarded.
worktree-marks-discarding = Discarding { $name }

# The action a Child worktree call attempted. $verb is the operation's verb, $name the worktree.
worktree-marks-attempt = { $verb } worktree { $name }
