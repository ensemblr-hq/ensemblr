## The words of where a child worktree shows outside the Agents panel.

# The arrow between a child's branch and the root's, in the title band.
# Same as English.
worktree-marks-into = →

# A chat tab's tip line and the title band's tip: the child worktree and its branch.
worktree-marks-works-in = Worktree { $name } στον κλάδο { $branch }

# A sub-agent's header line. $name is the Child worktree, $branch its branch, $root the Root worktree's branch it merges into.
worktree-marks-header = Εργάζεται στο worktree { $name } στον κλάδο { $branch } · merge στον κλάδο { $root }

# The title band chip's tip, on three lines: where the open tab runs and what it merges into.
worktree-marks-chip-tip = Worktree { $name }
    { $branch }
    Merge στον κλάδο { $root }

# The first line of the tip on a sidebar row's or Board card's worktree count. $count is how many live Child worktrees.
worktree-marks-count-tip = { $count ->
    [one] { $count } θυγατρικό worktree
   *[other] { $count } θυγατρικά worktree
}

# One line of that tip: a live child's name and branch.
worktree-marks-count-child = { $name } · { $branch }

# One line of that tip: a live child's name, branch and how many of its Sessions work.
worktree-marks-count-child-working = { $name } · { $branch } · { $working } σε εξέλιξη

# A timeline card while start_conversation cuts a worktree from the Root worktree's branch.
worktree-marks-cutting-from = Δημιουργία worktree { $name } από τον κλάδο { $root }

# A timeline card while start_conversation cuts a worktree.
worktree-marks-cutting = Δημιουργία worktree { $name }

# A timeline card: a worktree was cut from the Root worktree's branch.
worktree-marks-cut-from = Δημιουργήθηκε το worktree { $name } από τον κλάδο { $root }

# A timeline card: a worktree was cut.
worktree-marks-cut = Δημιουργήθηκε το worktree { $name }

# A timeline card: a child was merged back into the Root worktree's branch. $count is the number of files.
worktree-marks-merged-into-files = Έγινε merge του { $name } στον κλάδο { $root }: { $count ->
    [one] 1 αρχείο
   *[other] { $count } αρχεία
}

# A timeline card: a child was merged back into the Root worktree's branch.
worktree-marks-merged-into = Έγινε merge του { $name } στον κλάδο { $root }

# A timeline card: a child was merged back. $count is the number of files.
worktree-marks-merged-files = Έγινε merge του { $name }: { $count ->
    [one] 1 αρχείο
   *[other] { $count } αρχεία
}

# A timeline card: a child was merged back.
worktree-marks-merged = Έγινε merge του { $name }

# A timeline card while a child merges into the Root worktree's branch.
worktree-marks-merging-into = Merge του { $name } στον κλάδο { $root }

# A timeline card while a child merges back.
worktree-marks-merging = Merge του { $name }

# A timeline card: a merge was refused. $reason is the reason.
worktree-marks-refused = Το merge του { $name } απορρίφθηκε: { $reason }

# A timeline card: a merge was refused, with the files it names in parentheses. $files is a comma-separated list.
worktree-marks-refused-files = Το merge του { $name } απορρίφθηκε: { $reason } ({ $files })

# A timeline card: a child was discarded and a snapshot kept. $snapshot is the snapshot's name.
worktree-marks-discarded-kept = Απορρίφθηκε το { $name }, κρατήθηκε ως { $snapshot }

# A timeline card: a child was discarded.
worktree-marks-discarded = Απορρίφθηκε το { $name }

# A timeline card while a child is being discarded.
worktree-marks-discarding = Απόρριψη του { $name }

# The action a Child worktree call attempted. $verb is the operation's verb, $name the worktree.
# Same as English.
worktree-marks-attempt = { $verb } worktree { $name }
