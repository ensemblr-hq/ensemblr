## The words of where a child worktree shows outside the Agents panel.

# The arrow between a child's branch and the root's, in the title band.
# Same as English.
worktree-marks-into = →

# A chat tab's tip line and the title band's tip: the child worktree and its branch.
worktree-marks-works-in = Worktree { $name } sur { $branch }

# A sub-agent's header line. $name is the Child worktree, $branch its branch, $root the Root worktree's branch it merges into.
worktree-marks-header = Travaille dans { $name } sur { $branch } · fusionne dans { $root }

# The title band chip's tip, on three lines: where the open tab runs and what it merges into.
# Same as English.
worktree-marks-chip-tip = Worktree { $name }
    { $branch }
    Fusionne dans { $root }

# The first line of the tip on a sidebar row's or Board card's worktree count. $count is how many live Child worktrees.
worktree-marks-count-tip = { $count ->
    [one] { $count } worktree enfant
   *[other] { $count } worktree enfants
}

# One line of that tip: a live child's name and branch.
# Same as English.
worktree-marks-count-child = { $name } · { $branch }

# One line of that tip: a live child's name, branch and how many of its Sessions work.
worktree-marks-count-child-working = { $name } · { $branch } · { $working } au travail

# A timeline card while start_conversation cuts a worktree from the Root worktree's branch.
worktree-marks-cutting-from = Création du worktree { $name } depuis { $root }

# A timeline card while start_conversation cuts a worktree.
worktree-marks-cutting = Création du worktree { $name }

# A timeline card: a worktree was cut from the Root worktree's branch.
worktree-marks-cut-from = Worktree { $name } créé depuis { $root }

# A timeline card: a worktree was cut.
worktree-marks-cut = Worktree { $name } créé

# A timeline card: a child was merged back into the Root worktree's branch. $count is the number of files.
worktree-marks-merged-into-files = { $name } fusionné dans { $root } : { $count ->
    [one] 1 fichier
   *[other] { $count } fichiers
}

# A timeline card: a child was merged back into the Root worktree's branch.
worktree-marks-merged-into = { $name } fusionné dans { $root }

# A timeline card: a child was merged back. $count is the number of files.
worktree-marks-merged-files = { $name } fusionné : { $count ->
    [one] 1 fichier
   *[other] { $count } fichiers
}

# A timeline card: a child was merged back.
worktree-marks-merged = { $name } fusionné

# A timeline card while a child merges into the Root worktree's branch.
worktree-marks-merging-into = Fusion de { $name } dans { $root }

# A timeline card while a child merges back.
worktree-marks-merging = Fusion de { $name }

# A timeline card: a merge was refused. $reason is the reason.
worktree-marks-refused = Fusion de { $name } refusée : { $reason }

# A timeline card: a merge was refused, with the files it names in parentheses. $files is a comma-separated list.
worktree-marks-refused-files = Fusion de { $name } refusée : { $reason } ({ $files })

# A timeline card: a child was discarded and a snapshot kept. $snapshot is the snapshot's name.
worktree-marks-discarded-kept = { $name } abandonné, conservé sous { $snapshot }

# A timeline card: a child was discarded.
worktree-marks-discarded = { $name } abandonné

# A timeline card while a child is being discarded.
worktree-marks-discarding = Abandon de { $name }

# The action a Child worktree call attempted. $verb is the operation's verb, $name the worktree.
worktree-marks-attempt = { $verb } le worktree { $name }
