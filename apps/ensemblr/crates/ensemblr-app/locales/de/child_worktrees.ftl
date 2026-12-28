## Child worktrees' words (phase 21, ADR 0205, 0206, 0208): what the mark in.
# A button's label: throws the child away, keeping a snapshot.
child-worktrees-discard = Verwerfen
# A row menu's item: merges the row's worktree back into the root.
child-worktrees-row-merge = Zurückführen
# A row menu's item: throws the row's worktree away, after asking.
child-worktrees-row-discard = Worktree verwerfen…
# A row menu's item: a terminal in the row's worktree.
child-worktrees-row-terminal = Terminal hier öffnen
# A row menu's item: shows the row's worktree folder.
child-worktrees-row-reveal = Ordner anzeigen
# Why a row menu's terminal can't open: the daemon hasn't said where the
# worktree is.
child-worktrees-no-folder = Der Ordner dieses Worktrees ist noch nicht bekannt
# Why a row menu's Reveal can't run: the folder is on another computer.
child-worktrees-folder-elsewhere = Der Ordner dieses Worktrees liegt auf einem anderen Computer
# A mark's tooltip, its state line: the child that is cut and idle.
child-worktrees-mark-idle = Hier läuft nichts und nichts liegt vor dem Haupt-Worktree
# A mark's state line: a Session works in the child.
child-worktrees-mark-working = Hier arbeitet ein Agent
# A mark's state line: commits wait to merge, nothing runs.
child-worktrees-mark-ready = Bereit zum Mergen
# A mark's state line: the last merge back was refused for conflicts.
child-worktrees-mark-conflicts = Das letzte Zurückführen hatte Konflikte
# A mark's state line: merged back into the root.
child-worktrees-mark-merged = In den Haupt-Worktree gemergt
# A mark's state line: discarded.
child-worktrees-mark-discarded = Verworfen
# The confirm before a discard: what happens to the work.
child-worktrees-discard-body = Seine Sitzungen werden geschlossen und sein Worktree wird entfernt. Die Arbeit bleibt als Snapshot-Ref in Git. Von Git ignorierte Dateien sind nicht darin und werden gelöscht.
# The new chat's dialog: its title.
child-worktrees-new-chat-title = Neuer Chat in einem Unter-Worktree
# The new chat's dialog: its name field's note.
child-worktrees-new-chat-note = Der Name des Worktrees. Sein Branch zweigt vom aktuellen Commit des Haupt-Worktrees ab.
# The new chat's dialog: its button.
child-worktrees-new-chat-ok = Abzweigen und chatten
# The merge picker's title.
child-worktrees-merge-title = Worktree mergen
# The discard picker's title.
child-worktrees-discard-pick-title = Worktree verwerfen
# The terminal picker's title.
child-worktrees-terminal-pick-title = Terminal in einem Worktree öffnen
# The reveal picker's title.
child-worktrees-reveal-pick-title = Ordner eines Worktrees anzeigen
# The pickers' note when the Workspace has no live child.
child-worktrees-no-children = Dieser Workspace hat keine Unter-Worktrees.
# The worktree picker's tooltip, on All files and Changes.
child-worktrees-picker-tip = Worktree wählen, dessen Dateien und Änderungen angezeigt werden
# The worktree picker's entry and label for the root worktree.
child-worktrees-picker-root = Haupt
# The confirm before a discard: its title. $name is the Child worktree's name.
child-worktrees-discard-title = { $name } verwerfen?

# The confirm before a Merge Back: its title. $name is the Child worktree's name.
child-worktrees-merge-confirm-title = { $name } zurückführen?

# The confirm before a Merge Back: what is deleted and what stays.
child-worktrees-merge-confirm-body = Ensemblr entfernt nach dem Merge den Child-Worktree. Von Git ignorierte Dateien darin, etwa .env, werden gelöscht. .context bleibt im Workspace erhalten.
# A mark's drift, one part: commits the child is ahead of the root. Parts are joined with ' · '.
child-worktrees-drift-ahead = { $count } voraus
# A mark's drift, one part: commits the child is behind the root.
child-worktrees-drift-behind = { $count } zurück
# A mark's drift when the child and the root are level.
child-worktrees-drift-level = Gleichauf mit dem Haupt-Worktree
# A mark's uncommitted files. $count is how many.
child-worktrees-uncommitted = { $count ->
    [one] { $count } nicht committete Datei
   *[other] { $count } nicht committete Dateien
}
# The line after a refusal's file list when it was cut. $count is how many files the list leaves out.
child-worktrees-more-line = und { $count } weitere
# Why merging back was refused: git is too old.
child-worktrees-refusal-git-too-old = Zurückführen braucht Git 2.38 oder neuer, und das Git auf diesem Computer ist älter.
# Why merging back was refused: the root worktree has no branch checked out.
child-worktrees-refusal-root-detached = Der Haupt-Worktree ist auf keinem Branch. Checken Sie dort einen Branch aus und mergen Sie dann.
# Why merging back was refused: agents still work in the child. $count is how many.
child-worktrees-refusal-child-busy = { $count ->
    [one] In diesem Worktree arbeitet noch ein Agent. Stoppen Sie ihn und mergen Sie dann.
   *[other] In diesem Worktree arbeiten noch { $count } Agenten. Stoppen Sie sie und mergen Sie dann.
}
# Why merging back was refused: the child has uncommitted changes. A file list follows.
child-worktrees-refusal-child-dirty = Dieser Worktree hat nicht committete Änderungen. Committen oder verwerfen Sie sie und mergen Sie dann.
# Why merging back was refused: the child has no new commits.
child-worktrees-refusal-nothing-to-merge = Nichts zu mergen: Dieser Worktree hat keine Commits, die dem Haupt-Worktree fehlen.
# Why merging back was refused: it would conflict. A file list follows.
child-worktrees-refusal-conflicts = Das Mergen würde Konflikte erzeugen, daher blieb alles unverändert. Diese Dateien unterscheiden sich auf beiden Seiten.
# Why merging back was refused: the root worktree has uncommitted changes. A file list follows.
child-worktrees-refusal-root-dirty = Der Haupt-Worktree hat nicht committete Änderungen. Committen oder verwerfen Sie sie und mergen Sie dann.
# Why merging back was refused: the child is already merged or discarded.
child-worktrees-refusal-not-live = Dieser Worktree ist schon gemergt oder verworfen.
# What a cut says when the root's uncommitted files stayed behind. $count is how many.
child-worktrees-cut-without = { $count ->
    [one] Vom letzten Commit abgezweigt. { $count } nicht committete Datei blieb im Haupt-Worktree.
   *[other] Vom letzten Commit abgezweigt. { $count } nicht committete Dateien blieben im Haupt-Worktree.
}
# A toast: the worktree couldn't be cut. $message is the daemon's reason.
child-worktrees-failure-cut-refused = Worktree konnte nicht abgezweigt werden: { $message }
# A toast: the worktree no longer exists.
child-worktrees-failure-not-found = Dieser Worktree existiert nicht mehr.
