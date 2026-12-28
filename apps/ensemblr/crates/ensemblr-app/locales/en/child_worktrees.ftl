## Child worktrees' words (phase 21, ADR 0205, 0206, 0208): what the mark in.

# A button's label: throws the child away, keeping a snapshot.
child-worktrees-discard = Discard

# A row menu's item: merges the row's worktree back into the root.
child-worktrees-row-merge = Merge Back

# A row menu's item: throws the row's worktree away, after asking.
child-worktrees-row-discard = Discard Worktree…

# A row menu's item: a terminal in the row's worktree.
child-worktrees-row-terminal = Open Terminal Here

# A row menu's item: shows the row's worktree folder.
child-worktrees-row-reveal = Reveal Folder

# Why a row menu's terminal can't open: the daemon hasn't said where the
# worktree is.
child-worktrees-no-folder = This worktree's folder isn't known yet

# Why a row menu's Reveal can't run: the folder is on another computer.
child-worktrees-folder-elsewhere = This worktree's folder is on another computer

# A mark's tooltip, its state line: the child that is cut and idle.
child-worktrees-mark-idle = Nothing runs here and nothing is ahead of the root

# A mark's state line: a Session works in the child.
child-worktrees-mark-working = An agent works here

# A mark's state line: commits wait to merge, nothing runs.
child-worktrees-mark-ready = Ready to merge

# A mark's state line: the last merge back was refused for conflicts.
child-worktrees-mark-conflicts = The last merge back conflicted

# A mark's state line: merged back into the root.
child-worktrees-mark-merged = Merged into the root

# A mark's state line: discarded.
child-worktrees-mark-discarded = Discarded

# The confirm before a discard: what happens to the work.
child-worktrees-discard-body = Its Sessions close and its worktree is removed. The work stays in git as a snapshot ref. Files git ignores aren't in it and are deleted.

# The new chat's dialog: its title.
child-worktrees-new-chat-title = New chat in a child worktree

# The new chat's dialog: its name field's note.
child-worktrees-new-chat-note = The name of the worktree. Its branch is cut from the root's current commit.

# The new chat's dialog: its button.
child-worktrees-new-chat-ok = Cut and Chat

# The merge picker's title.
child-worktrees-merge-title = Merge a worktree

# The discard picker's title.
child-worktrees-discard-pick-title = Discard a worktree

# The terminal picker's title.
child-worktrees-terminal-pick-title = Open a terminal in a worktree

# The reveal picker's title.
child-worktrees-reveal-pick-title = Reveal a worktree's folder

# The pickers' note when the Workspace has no live child.
child-worktrees-no-children = This Workspace has no child worktrees.

# The worktree picker's tooltip, on All files and Changes.
child-worktrees-picker-tip = Choose the worktree whose files and changes to show

# The worktree picker's entry and label for the root worktree.
child-worktrees-picker-root = Root

# The confirm before a discard: its title. $name is the Child worktree's name.
child-worktrees-discard-title = Discard { $name }?

# The confirm before a Merge Back: its title. $name is the Child worktree's name.
child-worktrees-merge-confirm-title = Merge { $name } back?

# The confirm before a Merge Back: what is deleted and what stays.
child-worktrees-merge-confirm-body = Ensemblr removes the Child worktree after merging. Any files git ignores there, such as .env, are deleted. The Workspace keeps .context.

# A mark's drift, one part: commits the child is ahead of the root. Parts are joined with ' · '.
child-worktrees-drift-ahead = { $count } ahead

# A mark's drift, one part: commits the child is behind the root.
child-worktrees-drift-behind = { $count } behind

# A mark's drift when the child and the root are level.
child-worktrees-drift-level = Level with the root

# A mark's uncommitted files. $count is how many.
child-worktrees-uncommitted = { $count ->
    [one] { $count } uncommitted file
   *[other] { $count } uncommitted files
}

# The line after a refusal's file list when it was cut. $count is how many files the list leaves out.
child-worktrees-more-line = and { $count } more

# Why merging back was refused: git is too old.
child-worktrees-refusal-git-too-old = Merging back needs git 2.38 or newer, and the git on this computer is older.

# Why merging back was refused: the root worktree has no branch checked out.
child-worktrees-refusal-root-detached = The root worktree isn't on a branch. Check a branch out there, then merge.

# Why merging back was refused: agents still work in the child. $count is how many.
child-worktrees-refusal-child-busy = { $count ->
    [one] An agent still works in this worktree. Stop it, then merge.
   *[other] { $count } agents still work in this worktree. Stop them, then merge.
}

# Why merging back was refused: the child has uncommitted changes. A file list follows.
child-worktrees-refusal-child-dirty = This worktree has uncommitted changes. Commit or discard them, then merge.

# Why merging back was refused: the child has no new commits.
child-worktrees-refusal-nothing-to-merge = Nothing to merge: this worktree has no commits the root lacks.

# Why merging back was refused: it would conflict. A file list follows.
child-worktrees-refusal-conflicts = Merging would conflict, so nothing changed. These files differ on both sides.

# Why merging back was refused: the root worktree has uncommitted changes. A file list follows.
child-worktrees-refusal-root-dirty = The root worktree has uncommitted changes. Commit or discard them, then merge.

# Why merging back was refused: the child is already merged or discarded.
child-worktrees-refusal-not-live = This worktree is already merged or discarded.

# What a cut says when the root's uncommitted files stayed behind. $count is how many.
child-worktrees-cut-without = { $count ->
    [one] Cut from the last commit. { $count } uncommitted file stayed in the root.
   *[other] Cut from the last commit. { $count } uncommitted files stayed in the root.
}

# A toast: the worktree couldn't be cut. $message is the daemon's reason.
child-worktrees-failure-cut-refused = Couldn't cut the worktree: { $message }

# A toast: the worktree no longer exists.
child-worktrees-failure-not-found = That worktree is gone.
