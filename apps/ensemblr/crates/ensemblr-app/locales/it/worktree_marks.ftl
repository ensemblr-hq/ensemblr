## The words of where a child worktree shows outside the Agents panel.

# The arrow between a child's branch and the root's, in the title band.
# Same as English.
worktree-marks-into = →

# A chat tab's tip line and the title band's tip: the child worktree and its branch.
worktree-marks-works-in = Worktree { $name } su { $branch }

# A sub-agent's header line. $name is the Child worktree, $branch its branch, $root the Root worktree's branch it merges into.
worktree-marks-header = Lavora in { $name } sul branch { $branch } · confluisce in { $root }

# The title band chip's tip, on three lines: where the open tab runs and what it merges into.
worktree-marks-chip-tip = Worktree { $name }
    { $branch }
    Confluisce in { $root }

# The first line of the tip on a sidebar row's or Board card's worktree count. $count is how many live Child worktrees.
worktree-marks-count-tip = { $count ->
    [one] { $count } worktree figlio
   *[other] { $count } worktree figli
}

# One line of that tip: a live child's name and branch.
# Same as English.
worktree-marks-count-child = { $name } · { $branch }

# One line of that tip: a live child's name, branch and how many of its Sessions work.
worktree-marks-count-child-working = { $name } · { $branch } · { $working } al lavoro

# A timeline card while start_conversation cuts a worktree from the Root worktree's branch.
worktree-marks-cutting-from = Creazione del worktree { $name } da { $root } in corso

# A timeline card while start_conversation cuts a worktree.
worktree-marks-cutting = Creazione del worktree { $name } in corso

# A timeline card: a worktree was cut from the Root worktree's branch.
worktree-marks-cut-from = Worktree { $name } creato da { $root }

# A timeline card: a worktree was cut.
worktree-marks-cut = Worktree { $name } creato

# A timeline card: a child was merged back into the Root worktree's branch. $count is the number of files.
worktree-marks-merged-into-files = Merge di { $name } in { $root } completato: { $count ->
    [one] 1 file
   *[other] { $count } file
}

# A timeline card: a child was merged back into the Root worktree's branch.
worktree-marks-merged-into = Merge di { $name } in { $root } completato

# A timeline card: a child was merged back. $count is the number of files.
worktree-marks-merged-files = Merge di { $name } completato: { $count ->
    [one] 1 file
   *[other] { $count } file
}

# A timeline card: a child was merged back.
worktree-marks-merged = Merge di { $name } completato

# A timeline card while a child merges into the Root worktree's branch.
worktree-marks-merging-into = Merge di { $name } in { $root } in corso

# A timeline card while a child merges back.
worktree-marks-merging = Merge di { $name } in corso

# A timeline card: a merge was refused. $reason is the reason.
worktree-marks-refused = Merge di { $name } rifiutato: { $reason }

# A timeline card: a merge was refused, with the files it names in parentheses. $files is a comma-separated list.
worktree-marks-refused-files = Merge di { $name } rifiutato: { $reason } ({ $files })

# A timeline card: a child was discarded and a snapshot kept. $snapshot is the snapshot's name.
worktree-marks-discarded-kept = { $name } scartato e conservato come { $snapshot }

# A timeline card: a child was discarded.
worktree-marks-discarded = { $name } scartato

# A timeline card while a child is being discarded.
worktree-marks-discarding = Scarto di { $name } in corso

# The action a Child worktree call attempted. $verb is the operation's verb, $name the worktree.
worktree-marks-attempt = { $verb } il worktree { $name }
