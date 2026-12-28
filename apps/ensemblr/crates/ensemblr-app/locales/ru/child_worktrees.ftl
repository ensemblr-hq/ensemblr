## Child worktrees' words (phase 21, ADR 0205, 0206, 0208): what the mark in.

# A button's label: throws the child away, keeping a snapshot.
child-worktrees-discard = Удалить

# A row menu's item: merges the row's worktree back into the root.
child-worktrees-row-merge = Влить обратно

# A row menu's item: throws the row's worktree away, after asking.
child-worktrees-row-discard = Удалить worktree…

# A row menu's item: a terminal in the row's worktree.
child-worktrees-row-terminal = Открыть здесь терминал

# A row menu's item: shows the row's worktree folder.
child-worktrees-row-reveal = Показать папку

# Why a row menu's terminal can't open: the daemon hasn't said where the
# worktree is.
child-worktrees-no-folder = Папка этого worktree пока неизвестна

# Why a row menu's Reveal can't run: the folder is on another computer.
child-worktrees-folder-elsewhere = Папка этого worktree находится на другом компьютере

# A mark's tooltip, its state line: the child that is cut and idle.
child-worktrees-mark-idle = Здесь ничего не выполняется, и опережения корня нет

# A mark's state line: a Session works in the child.
child-worktrees-mark-working = Здесь работает агент

# A mark's state line: commits wait to merge, nothing runs.
child-worktrees-mark-ready = Готов к merge

# A mark's state line: the last merge back was refused for conflicts.
child-worktrees-mark-conflicts = Последний merge обратно закончился конфликтом

# A mark's state line: merged back into the root.
child-worktrees-mark-merged = Влит в корневой

# A mark's state line: discarded.
child-worktrees-mark-discarded = Удалён

# The confirm before a discard: what happens to the work.
child-worktrees-discard-body = Его сессии закроются, а worktree будет удалён. Работа останется в git как ссылка-снимок. Файлы, которые git игнорирует, в неё не входят и будут удалены.

# The new chat's dialog: its title.
child-worktrees-new-chat-title = Новый чат в дочернем worktree

# The new chat's dialog: its name field's note.
child-worktrees-new-chat-note = Название worktree. Его ветка создаётся от текущего коммита корневого worktree.

# The new chat's dialog: its button.
child-worktrees-new-chat-ok = Создать и открыть чат

# The merge picker's title.
child-worktrees-merge-title = Влить worktree

# The discard picker's title.
child-worktrees-discard-pick-title = Удалить worktree

# The terminal picker's title.
child-worktrees-terminal-pick-title = Открыть терминал в worktree

# The reveal picker's title.
child-worktrees-reveal-pick-title = Показать папку worktree

# The pickers' note when the Workspace has no live child.
child-worktrees-no-children = В этом рабочем пространстве нет дочерних worktree.

# The worktree picker's tooltip, on All files and Changes.
child-worktrees-picker-tip = Выберите worktree, чьи файлы и изменения показывать

# The worktree picker's entry and label for the root worktree.
child-worktrees-picker-root = Корневой

# The confirm before a discard: its title. $name is the Child worktree's name.
child-worktrees-discard-title = Удалить { $name }?

# The confirm before a Merge Back: its title. $name is the Child worktree's name.
child-worktrees-merge-confirm-title = Влить { $name } обратно?

# The confirm before a Merge Back: what is deleted and what stays.
child-worktrees-merge-confirm-body = После слияния Ensemblr удалит дочерний worktree. Файлы, которые git в нём игнорирует, например .env, будут удалены. .context останется в рабочем пространстве.

# A mark's drift, one part: commits the child is ahead of the root. Parts are joined with ' · '.
child-worktrees-drift-ahead = впереди на { $count }

# A mark's drift, one part: commits the child is behind the root.
child-worktrees-drift-behind = позади на { $count }

# A mark's drift when the child and the root are level.
child-worktrees-drift-level = Наравне с корневым

# A mark's uncommitted files. $count is how many.
child-worktrees-uncommitted = { $count ->
    [one] { $count } файл без коммита
    [few] { $count } файла без коммита
    [many] { $count } файлов без коммита
   *[other] { $count } файла без коммита
}

# The line after a refusal's file list when it was cut. $count is how many files the list leaves out.
child-worktrees-more-line = и ещё { $count }

# Why merging back was refused: git is too old.
child-worktrees-refusal-git-too-old = Для merge обратно нужен git 2.38 или новее, а git на этом компьютере старее.

# Why merging back was refused: the root worktree has no branch checked out.
child-worktrees-refusal-root-detached = Корневой worktree не на ветке. Переключитесь там на ветку и повторите merge.

# Why merging back was refused: agents still work in the child. $count is how many.
child-worktrees-refusal-child-busy = { $count ->
    [one] В этом worktree ещё работает { $count } агент. Остановите всех работающих агентов и повторите merge.
    [few] В этом worktree ещё работают { $count } агента. Остановите их и повторите merge.
    [many] В этом worktree ещё работают { $count } агентов. Остановите их и повторите merge.
   *[other] В этом worktree ещё работают { $count } агента. Остановите их и повторите merge.
}

# Why merging back was refused: the child has uncommitted changes. A file list follows.
child-worktrees-refusal-child-dirty = В этом worktree есть изменения без коммита. Сделайте коммит или отмените их и повторите merge.

# Why merging back was refused: the child has no new commits.
child-worktrees-refusal-nothing-to-merge = Нечего вливать: в этом worktree нет коммитов, которых нет в корневом.

# Why merging back was refused: it would conflict. A file list follows.
child-worktrees-refusal-conflicts = Merge вызвал бы конфликт, поэтому ничего не изменилось. Эти файлы отличаются с обеих сторон.

# Why merging back was refused: the root worktree has uncommitted changes. A file list follows.
child-worktrees-refusal-root-dirty = В корневом worktree есть изменения без коммита. Сделайте коммит или отмените их и повторите merge.

# Why merging back was refused: the child is already merged or discarded.
child-worktrees-refusal-not-live = Этот worktree уже влит или удалён.

# What a cut says when the root's uncommitted files stayed behind. $count is how many.
child-worktrees-cut-without = { $count ->
    [one] Создан из последнего коммита. { $count } файл без коммита остался в корневом worktree.
    [few] Создан из последнего коммита. { $count } файла без коммита остались в корневом worktree.
    [many] Создан из последнего коммита. { $count } файлов без коммита остались в корневом worktree.
   *[other] Создан из последнего коммита. { $count } файла без коммита остались в корневом worktree.
}

# A toast: the worktree couldn't be cut. $message is the daemon's reason.
child-worktrees-failure-cut-refused = Не удалось создать worktree: { $message }

# A toast: the worktree no longer exists.
child-worktrees-failure-not-found = Этого worktree больше нет.
