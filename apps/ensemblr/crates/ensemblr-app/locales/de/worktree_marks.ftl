## The words of where a child worktree shows outside the Agents panel.

# The arrow between a child's branch and the root's, in the title band.
# Same as English.
worktree-marks-into = →

# A chat tab's tip line and the title band's tip: the child worktree and its branch.
worktree-marks-works-in = Worktree { $name } auf { $branch }

# A sub-agent's header line. $name is the Child worktree, $branch its branch, $root the Root worktree's branch it merges into.
worktree-marks-header = Arbeitet in { $name } auf { $branch } · wird in { $root } gemergt

# The title band chip's tip, on three lines: where the open tab runs and what it merges into.
worktree-marks-chip-tip = Worktree { $name }
    { $branch }
    Wird in { $root } gemergt

# The first line of the tip on a sidebar row's or Board card's worktree count. $count is how many live Child worktrees.
worktree-marks-count-tip = { $count ->
    [one] { $count } Unter-Worktree
   *[other] { $count } Unter-Worktrees
}

# One line of that tip: a live child's name and branch.
# Same as English.
worktree-marks-count-child = { $name } · { $branch }

# One line of that tip: a live child's name, branch and how many of its Sessions work.
worktree-marks-count-child-working = { $name } · { $branch } · { $working } aktiv

# A timeline card while start_conversation cuts a worktree from the Root worktree's branch.
worktree-marks-cutting-from = Worktree { $name } wird von { $root } abgezweigt

# A timeline card while start_conversation cuts a worktree.
worktree-marks-cutting = Worktree { $name } wird abgezweigt

# A timeline card: a worktree was cut from the Root worktree's branch.
worktree-marks-cut-from = Worktree { $name } von { $root } abgezweigt

# A timeline card: a worktree was cut.
worktree-marks-cut = Worktree { $name } abgezweigt

# A timeline card: a child was merged back into the Root worktree's branch. $count is the number of files.
worktree-marks-merged-into-files = { $name } in { $root } gemergt: { $count ->
    [one] 1 Datei
   *[other] { $count } Dateien
}

# A timeline card: a child was merged back into the Root worktree's branch.
worktree-marks-merged-into = { $name } in { $root } gemergt

# A timeline card: a child was merged back. $count is the number of files.
worktree-marks-merged-files = { $name } gemergt: { $count ->
    [one] 1 Datei
   *[other] { $count } Dateien
}

# A timeline card: a child was merged back.
worktree-marks-merged = { $name } gemergt

# A timeline card while a child merges into the Root worktree's branch.
worktree-marks-merging-into = { $name } wird in { $root } gemergt

# A timeline card while a child merges back.
worktree-marks-merging = { $name } wird gemergt

# A timeline card: a merge was refused. $reason is the reason.
worktree-marks-refused = Merge von { $name } abgelehnt: { $reason }

# A timeline card: a merge was refused, with the files it names in parentheses. $files is a comma-separated list.
worktree-marks-refused-files = Merge von { $name } abgelehnt: { $reason } ({ $files })

# A timeline card: a child was discarded and a snapshot kept. $snapshot is the snapshot's name.
worktree-marks-discarded-kept = { $name } verworfen, gesichert als { $snapshot }

# A timeline card: a child was discarded.
worktree-marks-discarded = { $name } verworfen

# A timeline card while a child is being discarded.
worktree-marks-discarding = { $name } wird verworfen

# The action a Child worktree call attempted. $verb is the operation's verb, $name the worktree.
worktree-marks-attempt = { $verb } Worktree { $name }
