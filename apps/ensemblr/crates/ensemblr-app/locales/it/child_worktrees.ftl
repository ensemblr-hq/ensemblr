## Child worktrees' words (phase 21, ADR 0205, 0206, 0208): what the mark in.

# A button's label: throws the child away, keeping a snapshot.
child-worktrees-discard = Scarta

# A row menu's item: merges the row's worktree back into the root.
child-worktrees-row-merge = Unisci all’origine

# A row menu's item: throws the row's worktree away, after asking.
child-worktrees-row-discard = Scarta worktree…

# A row menu's item: a terminal in the row's worktree.
child-worktrees-row-terminal = Apri terminale qui

# A row menu's item: shows the row's worktree folder.
child-worktrees-row-reveal = Mostra cartella

# Why a row menu's terminal can't open: the daemon hasn't said where the
# worktree is.
child-worktrees-no-folder = La cartella del worktree non è ancora nota

# Why a row menu's Reveal can't run: the folder is on another computer.
child-worktrees-folder-elsewhere = La cartella del worktree è su un altro computer

# A mark's tooltip, its state line: the child that is cut and idle.
child-worktrees-mark-idle = Nessuna attività in corso e nessun commit in più rispetto al worktree principale

# A mark's state line: a Session works in the child.
child-worktrees-mark-working = Un agente è al lavoro qui

# A mark's state line: commits wait to merge, nothing runs.
child-worktrees-mark-ready = Pronto per il merge

# A mark's state line: the last merge back was refused for conflicts.
child-worktrees-mark-conflicts = L’ultima unione al worktree di origine ha causato un conflitto

# A mark's state line: merged back into the root.
child-worktrees-mark-merged = Unito al worktree principale

# A mark's state line: discarded.
child-worktrees-mark-discarded = Scartato

# The confirm before a discard: what happens to the work.
child-worktrees-discard-body = Le sessioni si chiudono e il worktree viene rimosso. Il lavoro resta in Git come riferimento a uno snapshot. I file ignorati da Git non ne fanno parte e vengono eliminati.

# The new chat's dialog: its title.
child-worktrees-new-chat-title = Nuova chat in un worktree figlio

# The new chat's dialog: its name field's note.
child-worktrees-new-chat-note = Il nome del worktree. Il branch parte dal commit attuale del worktree principale.

# The new chat's dialog: its button.
child-worktrees-new-chat-ok = Crea e avvia chat

# The merge picker's title.
child-worktrees-merge-title = Unisci un worktree

# The discard picker's title.
child-worktrees-discard-pick-title = Scarta un worktree

# The terminal picker's title.
child-worktrees-terminal-pick-title = Apri un terminale in un worktree

# The reveal picker's title.
child-worktrees-reveal-pick-title = Mostra la cartella di un worktree

# The pickers' note when the Workspace has no live child.
child-worktrees-no-children = Questo spazio di lavoro non contiene worktree figli.

# The worktree picker's tooltip, on All files and Changes.
child-worktrees-picker-tip = Scegli il worktree di cui mostrare file e modifiche

# The worktree picker's entry and label for the root worktree.
child-worktrees-picker-root = Principale

# The confirm before a discard: its title. $name is the Child worktree's name.
child-worktrees-discard-title = Scartare { $name }?

# The confirm before a Merge Back: its title. $name is the Child worktree's name.
child-worktrees-merge-confirm-title = Unire { $name } all’origine?

# The confirm before a Merge Back: what is deleted and what stays.
child-worktrees-merge-confirm-body = Dopo il merge, Ensemblr rimuove il worktree figlio. I file ignorati da Git al suo interno, come .env, vengono eliminati. Lo spazio di lavoro conserva .context.

# A mark's drift, one part: commits the child is ahead of the root. Parts are joined with ' · '.
child-worktrees-drift-ahead = { $count } avanti

# A mark's drift, one part: commits the child is behind the root.
child-worktrees-drift-behind = { $count } indietro

# A mark's drift when the child and the root are level.
child-worktrees-drift-level = Allineato al worktree principale

# A mark's uncommitted files. $count is how many.
child-worktrees-uncommitted = { $count ->
    [one] { $count } file senza commit
   *[other] { $count } file senza commit
}

# The line after a refusal's file list when it was cut. $count is how many files the list leaves out.
child-worktrees-more-line = e altri { $count }

# Why merging back was refused: git is too old.
child-worktrees-refusal-git-too-old = L’unione al worktree di origine richiede Git 2.38 o successivo. Su questo computer è installata una versione precedente.

# Why merging back was refused: the root worktree has no branch checked out.
child-worktrees-refusal-root-detached = Il worktree principale non è su un branch. Passa a un branch nel worktree principale, poi esegui il merge.

# Why merging back was refused: agents still work in the child. $count is how many.
child-worktrees-refusal-child-busy = { $count ->
    [one] Un agente è ancora al lavoro nel worktree. Fermalo prima del merge.
   *[other] { $count } agenti sono ancora al lavoro nel worktree. Fermali prima del merge.
}

# Why merging back was refused: the child has uncommitted changes. A file list follows.
child-worktrees-refusal-child-dirty = Questo worktree contiene modifiche senza commit. Fai un commit o scartale, poi esegui il merge.

# Why merging back was refused: the child has no new commits.
child-worktrees-refusal-nothing-to-merge = Nulla da unire. I commit del worktree sono tutti già nel worktree principale.

# Why merging back was refused: it would conflict. A file list follows.
child-worktrees-refusal-conflicts = Il merge causerebbe conflitti, quindi non è cambiato nulla. Questi file sono stati modificati da entrambe le parti.

# Why merging back was refused: the root worktree has uncommitted changes. A file list follows.
child-worktrees-refusal-root-dirty = Il worktree principale contiene modifiche senza commit. Fai un commit o scartale, poi esegui il merge.

# Why merging back was refused: the child is already merged or discarded.
child-worktrees-refusal-not-live = Questo worktree è già stato unito o scartato.

# What a cut says when the root's uncommitted files stayed behind. $count is how many.
child-worktrees-cut-without = { $count ->
    [one] Creato dall’ultimo commit. { $count } file senza commit è rimasto nel worktree principale.
   *[other] Creato dall’ultimo commit. { $count } file senza commit sono rimasti nel worktree principale.
}

# A toast: the worktree couldn't be cut. $message is the daemon's reason.
child-worktrees-failure-cut-refused = Impossibile creare il worktree: { $message }

# A toast: the worktree no longer exists.
child-worktrees-failure-not-found = Quel worktree non esiste più.
