## Child worktrees' words (phase 21, ADR 0205, 0206, 0208): what the mark in.

# A button's label: throws the child away, keeping a snapshot.
child-worktrees-discard = Abandonner

# A row menu's item: merges the row's worktree back into the root.
child-worktrees-row-merge = Fusionner en retour

# A row menu's item: throws the row's worktree away, after asking.
child-worktrees-row-discard = Abandonner le worktree…

# A row menu's item: a terminal in the row's worktree.
child-worktrees-row-terminal = Ouvrir un terminal ici

# A row menu's item: shows the row's worktree folder.
child-worktrees-row-reveal = Afficher le dossier

# Why a row menu's terminal can't open: the daemon hasn't said where the
# worktree is.
child-worktrees-no-folder = Le dossier de ce worktree n'est pas encore connu

# Why a row menu's Reveal can't run: the folder is on another computer.
child-worktrees-folder-elsewhere = Le dossier de ce worktree est sur un autre ordinateur

# A mark's tooltip, its state line: the child that is cut and idle.
child-worktrees-mark-idle = Rien ne tourne ici et rien n'est en avance sur la racine

# A mark's state line: a Session works in the child.
child-worktrees-mark-working = Un agent travaille ici

# A mark's state line: commits wait to merge, nothing runs.
child-worktrees-mark-ready = Prêt à fusionner

# A mark's state line: the last merge back was refused for conflicts.
child-worktrees-mark-conflicts = La dernière fusion en retour a produit des conflits

# A mark's state line: merged back into the root.
child-worktrees-mark-merged = Fusionné dans la racine

# A mark's state line: discarded.
child-worktrees-mark-discarded = Abandonné

# The confirm before a discard: what happens to the work.
child-worktrees-discard-body = Ses sessions se ferment et son worktree est supprimé. Le travail reste dans git sous forme de ref d'instantané. Les fichiers ignorés par git n'y sont pas et sont supprimés.

# The new chat's dialog: its title.
child-worktrees-new-chat-title = Nouvelle discussion dans un worktree enfant

# The new chat's dialog: its name field's note.
child-worktrees-new-chat-note = Le nom du worktree. Sa branche part du commit actuel de la racine.

# The new chat's dialog: its button.
child-worktrees-new-chat-ok = Créer et discuter

# The merge picker's title.
child-worktrees-merge-title = Fusionner un worktree

# The discard picker's title.
child-worktrees-discard-pick-title = Abandonner un worktree

# The terminal picker's title.
child-worktrees-terminal-pick-title = Ouvrir un terminal dans un worktree

# The reveal picker's title.
child-worktrees-reveal-pick-title = Afficher le dossier d'un worktree

# The pickers' note when the Workspace has no live child.
child-worktrees-no-children = Cet espace de travail n'a aucun worktree enfant.

# The worktree picker's tooltip, on All files and Changes.
child-worktrees-picker-tip = Choisir le worktree dont afficher les fichiers et les modifications

# The worktree picker's entry and label for the root worktree.
child-worktrees-picker-root = Racine

# The confirm before a discard: its title. $name is the Child worktree's name.
child-worktrees-discard-title = Abandonner { $name } ?

# The confirm before a Merge Back: its title. $name is the Child worktree's name.
child-worktrees-merge-confirm-title = Fusionner { $name } en retour ?

# The confirm before a Merge Back: what is deleted and what stays.
child-worktrees-merge-confirm-body = Ensemblr supprime le worktree enfant après la fusion. Les fichiers ignorés par git qui s’y trouvent, comme .env, sont supprimés. L’espace de travail garde .context.

# A mark's drift, one part: commits the child is ahead of the root. Parts are joined with ' · '.
child-worktrees-drift-ahead = { $count } d'avance

# A mark's drift, one part: commits the child is behind the root.
child-worktrees-drift-behind = { $count } de retard

# A mark's drift when the child and the root are level.
child-worktrees-drift-level = À niveau avec la racine

# A mark's uncommitted files. $count is how many.
child-worktrees-uncommitted = { $count ->
    [one] { $count } fichier non commité
   *[other] { $count } fichiers non commités
}

# The line after a refusal's file list when it was cut. $count is how many files the list leaves out.
child-worktrees-more-line = et { $count } de plus

# Why merging back was refused: git is too old.
child-worktrees-refusal-git-too-old = La fusion en retour nécessite git 2.38 ou plus récent, et le git de cet ordinateur est plus ancien.

# Why merging back was refused: the root worktree has no branch checked out.
child-worktrees-refusal-root-detached = Le worktree racine n'est sur aucune branche. Basculez-y sur une branche, puis fusionnez.

# Why merging back was refused: agents still work in the child. $count is how many.
child-worktrees-refusal-child-busy = { $count ->
    [one] Un agent travaille encore dans ce worktree. Arrêtez-le, puis fusionnez.
   *[other] { $count } agents travaillent encore dans ce worktree. Arrêtez-les, puis fusionnez.
}

# Why merging back was refused: the child has uncommitted changes. A file list follows.
child-worktrees-refusal-child-dirty = Ce worktree a des modifications non commitées. Commitez-les ou abandonnez-les, puis fusionnez.

# Why merging back was refused: the child has no new commits.
child-worktrees-refusal-nothing-to-merge = Rien à fusionner : ce worktree n'a aucun commit qui manque à la racine.

# Why merging back was refused: it would conflict. A file list follows.
child-worktrees-refusal-conflicts = La fusion entrerait en conflit, donc rien n'a changé. Ces fichiers diffèrent des deux côtés.

# Why merging back was refused: the root worktree has uncommitted changes. A file list follows.
child-worktrees-refusal-root-dirty = Le worktree racine a des modifications non commitées. Commitez-les ou abandonnez-les, puis fusionnez.

# Why merging back was refused: the child is already merged or discarded.
child-worktrees-refusal-not-live = Ce worktree est déjà fusionné ou abandonné.

# What a cut says when the root's uncommitted files stayed behind. $count is how many.
child-worktrees-cut-without = { $count ->
    [one] Créé depuis le dernier commit. { $count } fichier non commité est resté dans la racine.
   *[other] Créé depuis le dernier commit. { $count } fichiers non commités sont restés dans la racine.
}

# A toast: the worktree couldn't be cut. $message is the daemon's reason.
child-worktrees-failure-cut-refused = Impossible de créer le worktree : { $message }

# A toast: the worktree no longer exists.
child-worktrees-failure-not-found = Ce worktree n'existe plus.
