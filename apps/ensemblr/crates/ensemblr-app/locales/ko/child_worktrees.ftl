## Child worktrees' words (phase 21, ADR 0205, 0206, 0208): what the mark in.

# A button's label: throws the child away, keeping a snapshot.
child-worktrees-discard = 폐기

# A row menu's item: merges the row's worktree back into the root.
child-worktrees-row-merge = 루트에 병합

# A row menu's item: throws the row's worktree away, after asking.
child-worktrees-row-discard = 워크트리 폐기…

# A row menu's item: a terminal in the row's worktree.
child-worktrees-row-terminal = 여기서 터미널 열기

# A row menu's item: shows the row's worktree folder.
child-worktrees-row-reveal = 폴더 표시

# Why a row menu's terminal can't open: the daemon hasn't said where the
# worktree is.
child-worktrees-no-folder = 워크트리의 폴더 위치를 아직 알 수 없어요

# Why a row menu's Reveal can't run: the folder is on another computer.
child-worktrees-folder-elsewhere = 이 워크트리의 폴더는 다른 기기에 있어요

# A mark's tooltip, its state line: the child that is cut and idle.
child-worktrees-mark-idle = 실행 중인 작업이 없고 루트보다 앞선 커밋도 없어요

# A mark's state line: a Session works in the child.
child-worktrees-mark-working = 에이전트 작업 중

# A mark's state line: commits wait to merge, nothing runs.
child-worktrees-mark-ready = 병합 가능

# A mark's state line: the last merge back was refused for conflicts.
child-worktrees-mark-conflicts = 마지막 루트 병합 중에 충돌이 발생했어요

# A mark's state line: merged back into the root.
child-worktrees-mark-merged = 루트에 병합됨

# A mark's state line: discarded.
child-worktrees-mark-discarded = 폐기됨

# The confirm before a discard: what happens to the work.
child-worktrees-discard-body = 세션을 닫고 워크트리를 제거해요. 작업 내용은 Git의 스냅샷 참조로 남아요. Git이 무시하는 파일은 여기에 포함되지 않고 삭제돼요.

# The new chat's dialog: its title.
child-worktrees-new-chat-title = 하위 워크트리에서 새 채팅

# The new chat's dialog: its name field's note.
child-worktrees-new-chat-note = 워크트리 이름이에요. 루트의 현재 커밋에서 브랜치를 만들어요.

# The new chat's dialog: its button.
child-worktrees-new-chat-ok = 만들고 채팅

# The merge picker's title.
child-worktrees-merge-title = 워크트리 병합

# The discard picker's title.
child-worktrees-discard-pick-title = 워크트리 폐기

# The terminal picker's title.
child-worktrees-terminal-pick-title = 워크트리에서 터미널 열기

# The reveal picker's title.
child-worktrees-reveal-pick-title = 워크트리 폴더 표시

# The pickers' note when the Workspace has no live child.
child-worktrees-no-children = 이 워크스페이스에 하위 워크트리가 없어요.

# The worktree picker's tooltip, on All files and Changes.
child-worktrees-picker-tip = 파일과 변경 사항을 표시할 워크트리 선택

# The worktree picker's entry and label for the root worktree.
child-worktrees-picker-root = 루트

# The confirm before a discard: its title. $name is the Child worktree's name.
child-worktrees-discard-title = { $name } 워크트리를 폐기할까요?

# The confirm before a Merge Back: its title. $name is the Child worktree's name.
child-worktrees-merge-confirm-title = { $name } 워크트리를 루트에 병합할까요?

# The confirm before a Merge Back: what is deleted and what stays.
child-worktrees-merge-confirm-body = 병합한 뒤 Ensemblr가 하위 워크트리를 제거해요. 그 안에서 Git이 무시하는 파일(.env 등)은 삭제돼요. .context는 워크스페이스에 남아요.

# A mark's drift, one part: commits the child is ahead of the root. Parts are joined with ' · '.
child-worktrees-drift-ahead = 커밋 { $count }개 앞섬

# A mark's drift, one part: commits the child is behind the root.
child-worktrees-drift-behind = 커밋 { $count }개 뒤처짐

# A mark's drift when the child and the root are level.
child-worktrees-drift-level = 루트와 같음

# A mark's uncommitted files. $count is how many.
child-worktrees-uncommitted = 커밋하지 않은 파일 { $count }개

# The line after a refusal's file list when it was cut. $count is how many files the list leaves out.
child-worktrees-more-line = 외 { $count }개

# Why merging back was refused: git is too old.
child-worktrees-refusal-git-too-old = 루트에 병합하려면 Git 2.38 이상이 필요하지만 이 기기에는 더 오래된 버전이 있어요.

# Why merging back was refused: the root worktree has no branch checked out.
child-worktrees-refusal-root-detached = 루트 워크트리에 체크아웃된 브랜치가 없어요. 브랜치를 체크아웃한 다음 병합해 주세요.

# Why merging back was refused: agents still work in the child. $count is how many.
child-worktrees-refusal-child-busy = 아직 이 워크트리에서 에이전트 { $count }개가 작업 중이에요. 중지한 뒤 병합해 주세요.

# Why merging back was refused: the child has uncommitted changes. A file list follows.
child-worktrees-refusal-child-dirty = 이 워크트리에 커밋하지 않은 변경 사항이 있어요. 커밋하거나 폐기한 다음 병합해 주세요.

# Why merging back was refused: the child has no new commits.
child-worktrees-refusal-nothing-to-merge = 이 워크트리에 루트에 없는 커밋이 없어 병합할 내용이 없어요.

# Why merging back was refused: it would conflict. A file list follows.
child-worktrees-refusal-conflicts = 병합하면 충돌이 발생하므로 변경하지 않았어요. 이 파일들이 양쪽에서 변경됐어요.

# Why merging back was refused: the root worktree has uncommitted changes. A file list follows.
child-worktrees-refusal-root-dirty = 루트 워크트리에 커밋하지 않은 변경 사항이 있어요. 커밋하거나 폐기한 다음 병합해 주세요.

# Why merging back was refused: the child is already merged or discarded.
child-worktrees-refusal-not-live = 이 워크트리는 이미 병합됐거나 폐기됐어요.

# What a cut says when the root's uncommitted files stayed behind. $count is how many.
child-worktrees-cut-without = 마지막 커밋에서 워크트리를 만들었어요. 커밋하지 않은 파일 { $count }개는 루트에 남겨 두었어요.

# A toast: the worktree couldn't be cut. $message is the daemon's reason.
child-worktrees-failure-cut-refused = 워크트리를 만들지 못했어요 ({ $message })

# A toast: the worktree no longer exists.
child-worktrees-failure-not-found = 해당 워크트리가 사라졌어요.
