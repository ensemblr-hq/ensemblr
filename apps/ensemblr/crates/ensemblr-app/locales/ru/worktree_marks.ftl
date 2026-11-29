## The words of where a child worktree shows outside the Agents panel.

# The arrow between a child's branch and the root's, in the title band.
# Same as English.
worktree-marks-into = →

# A chat tab's tip line and the title band's tip: the child worktree and its branch.
worktree-marks-works-in = Worktree { $name } в ветке { $branch }

# A sub-agent's header line. $name is the Child worktree, $branch its branch, $root the Root worktree's branch it merges into.
worktree-marks-header = Работает в { $name } в ветке { $branch } · вливается в { $root }

# The title band chip's tip, on three lines: where the open tab runs and what it merges into.
worktree-marks-chip-tip = Worktree { $name }
    { $branch }
    Вливается в { $root }

# The first line of the tip on a sidebar row's or Board card's worktree count. $count is how many live Child worktrees.
worktree-marks-count-tip = { $count ->
    [one] { $count } дочерний worktree
    [few] { $count } дочерних worktree
    [many] { $count } дочерних worktree
   *[other] { $count } дочернего worktree
}

# One line of that tip: a live child's name and branch.
worktree-marks-count-child = { $name } · { $branch }

# One line of that tip: a live child's name, branch and how many of its Sessions work.
worktree-marks-count-child-working = { $name } · { $branch } · работает: { $working }

# A timeline card while start_conversation cuts a worktree from the Root worktree's branch.
worktree-marks-cutting-from = Создаётся worktree { $name } от { $root }

# A timeline card while start_conversation cuts a worktree.
worktree-marks-cutting = Создаётся worktree { $name }

# A timeline card: a worktree was cut from the Root worktree's branch.
worktree-marks-cut-from = Создан worktree { $name } от { $root }

# A timeline card: a worktree was cut.
worktree-marks-cut = Создан worktree { $name }

# A timeline card: a child was merged back into the Root worktree's branch. $count is the number of files.
worktree-marks-merged-into-files = { $name } влит в { $root }: { $count ->
    [one] { $count } файл
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файла
}

# A timeline card: a child was merged back into the Root worktree's branch.
worktree-marks-merged-into = { $name } влит в { $root }

# A timeline card: a child was merged back. $count is the number of files.
worktree-marks-merged-files = { $name } влит обратно: { $count ->
    [one] { $count } файл
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файла
}

# A timeline card: a child was merged back.
worktree-marks-merged = { $name } влит обратно

# A timeline card while a child merges into the Root worktree's branch.
worktree-marks-merging-into = { $name } вливается в { $root }

# A timeline card while a child merges back.
worktree-marks-merging = { $name } вливается обратно

# A timeline card: a merge was refused. $reason is the reason.
worktree-marks-refused = Merge { $name } отклонён: { $reason }

# A timeline card: a merge was refused, with the files it names in parentheses. $files is a comma-separated list.
worktree-marks-refused-files = Merge { $name } отклонён: { $reason } ({ $files })

# A timeline card: a child was discarded and a snapshot kept. $snapshot is the snapshot's name.
worktree-marks-discarded-kept = { $name } отброшен, сохранён как { $snapshot }

# A timeline card: a child was discarded.
worktree-marks-discarded = { $name } отброшен

# A timeline card while a child is being discarded.
worktree-marks-discarding = { $name } отбрасывается

# The action a Child worktree call attempted. $verb is the operation's verb, $name the worktree.
# Same as English.
worktree-marks-attempt = { $verb } worktree { $name }
