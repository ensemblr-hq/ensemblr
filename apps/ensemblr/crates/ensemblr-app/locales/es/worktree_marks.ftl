## The words of where a child worktree shows outside the Agents panel.

# The arrow between a child's branch and the root's, in the title band.
# Same as English.
worktree-marks-into = →

# A chat tab's tip line and the title band's tip: the child worktree and its branch.
worktree-marks-works-in = Árbol de trabajo { $name } en { $branch }

# A sub-agent's header line. $name is the Child worktree, $branch its branch, $root the Root worktree's branch it merges into.
worktree-marks-header = Trabaja en { $name }, en la rama { $branch } · se fusiona con { $root }

# The title band chip's tip, on three lines: where the open tab runs and what it merges into.
worktree-marks-chip-tip = Árbol de trabajo { $name }
    { $branch }
    Se fusiona con { $root }

# The first line of the tip on a sidebar row's or Board card's worktree count. $count is how many live Child worktrees.
worktree-marks-count-tip = { $count ->
    [one] { $count } árbol de trabajo secundario
   *[other] { $count } árboles de trabajo secundarios
}

# One line of that tip: a live child's name and branch.
# Same as English.
worktree-marks-count-child = { $name } · { $branch }

# One line of that tip: a live child's name, branch and how many of its Sessions work.
worktree-marks-count-child-working = { $name } · { $branch } · { $working } trabajando

# A timeline card while start_conversation cuts a worktree from the Root worktree's branch.
worktree-marks-cutting-from = Creando el árbol de trabajo { $name } a partir de { $root }

# A timeline card while start_conversation cuts a worktree.
worktree-marks-cutting = Creando el árbol de trabajo { $name }

# A timeline card: a worktree was cut from the Root worktree's branch.
worktree-marks-cut-from = Se creó el árbol de trabajo { $name } a partir de { $root }

# A timeline card: a worktree was cut.
worktree-marks-cut = Se creó el árbol de trabajo { $name }

# A timeline card: a child was merged back into the Root worktree's branch. $count is the number of files.
worktree-marks-merged-into-files = Se fusionó { $name } con { $root }: { $count ->
    [one] 1 archivo
   *[other] { $count } archivos
}

# A timeline card: a child was merged back into the Root worktree's branch.
worktree-marks-merged-into = Se fusionó { $name } con { $root }

# A timeline card: a child was merged back. $count is the number of files.
worktree-marks-merged-files = Se fusionó { $name }: { $count ->
    [one] 1 archivo
   *[other] { $count } archivos
}

# A timeline card: a child was merged back.
worktree-marks-merged = Se fusionó { $name }

# A timeline card while a child merges into the Root worktree's branch.
worktree-marks-merging-into = Fusionando { $name } con { $root }

# A timeline card while a child merges back.
worktree-marks-merging = Fusionando { $name }

# A timeline card: a merge was refused. $reason is the reason.
worktree-marks-refused = Se rechazó la fusión de { $name }: { $reason }

# A timeline card: a merge was refused, with the files it names in parentheses. $files is a comma-separated list.
worktree-marks-refused-files = Se rechazó la fusión de { $name }: { $reason } ({ $files })

# A timeline card: a child was discarded and a snapshot kept. $snapshot is the snapshot's name.
worktree-marks-discarded-kept = Se descartó { $name } y se conservó como { $snapshot }

# A timeline card: a child was discarded.
worktree-marks-discarded = Se descartó { $name }

# A timeline card while a child is being discarded.
worktree-marks-discarding = Descartando { $name }

# The action a Child worktree call attempted. $verb is the operation's verb, $name the worktree.
worktree-marks-attempt = { $verb } el árbol de trabajo { $name }
