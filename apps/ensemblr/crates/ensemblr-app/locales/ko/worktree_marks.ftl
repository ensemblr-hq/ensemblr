## The words of where a child worktree shows outside the Agents panel.

# The arrow between a child's branch and the root's, in the title band.
# Same as English.
worktree-marks-into = →

# A chat tab's tip line and the title band's tip: the child worktree and its branch.
worktree-marks-works-in = { $branch } 브랜치의 { $name } 워크트리

# A sub-agent's header line. $name is the Child worktree, $branch its branch, $root the Root worktree's branch it merges into.
worktree-marks-header = { $branch } 브랜치의 { $name }에서 작업 · { $root }에 병합

# The title band chip's tip, on three lines: where the open tab runs and what it merges into.
worktree-marks-chip-tip = { $name } 워크트리
    { $branch }
    { $root }에 병합

# The first line of the tip on a sidebar row's or Board card's worktree count. $count is how many live Child worktrees.
worktree-marks-count-tip = 하위 워크트리 { $count }개

# One line of that tip: a live child's name and branch.
# Same as English.
worktree-marks-count-child = { $name } · { $branch }

# One line of that tip: a live child's name, branch and how many of its Sessions work.
worktree-marks-count-child-working = { $name } · { $branch } · { $working }개 작업 중

# A timeline card while start_conversation cuts a worktree from the Root worktree's branch.
worktree-marks-cutting-from = { $root }에서 { $name } 워크트리를 만드는 중

# A timeline card while start_conversation cuts a worktree.
worktree-marks-cutting = { $name } 워크트리를 만드는 중

# A timeline card: a worktree was cut from the Root worktree's branch.
worktree-marks-cut-from = { $root }에서 { $name } 워크트리를 만들었어요

# A timeline card: a worktree was cut.
worktree-marks-cut = { $name } 워크트리를 만들었어요

# A timeline card: a child was merged back into the Root worktree's branch. $count is the number of files.
worktree-marks-merged-into-files = { $name }의 파일 { $count }개를 { $root }에 병합했어요

# A timeline card: a child was merged back into the Root worktree's branch.
worktree-marks-merged-into = { $name } 워크트리를 { $root }에 병합했어요

# A timeline card: a child was merged back. $count is the number of files.
worktree-marks-merged-files = { $name } 워크트리에서 파일 { $count }개를 병합했어요

# A timeline card: a child was merged back.
worktree-marks-merged = { $name } 워크트리를 병합했어요

# A timeline card while a child merges into the Root worktree's branch.
worktree-marks-merging-into = { $name } 워크트리를 { $root }에 병합하는 중

# A timeline card while a child merges back.
worktree-marks-merging = { $name } 워크트리를 병합하는 중

# A timeline card: a merge was refused. $reason is the reason.
worktree-marks-refused = { $name } 워크트리 병합 거부됨: { $reason }

# A timeline card: a merge was refused, with the files it names in parentheses. $files is a comma-separated list.
worktree-marks-refused-files = { $name } 워크트리 병합 거부됨: { $reason } ({ $files })

# A timeline card: a child was discarded and a snapshot kept. $snapshot is the snapshot's name.
worktree-marks-discarded-kept = { $name } 워크트리를 폐기하고 { $snapshot }에 스냅샷을 남겼어요

# A timeline card: a child was discarded.
worktree-marks-discarded = { $name } 워크트리를 폐기했어요

# A timeline card while a child is being discarded.
worktree-marks-discarding = { $name } 워크트리를 폐기하는 중

# The action a Child worktree call attempted. $verb is the operation's verb, $name the worktree.
worktree-marks-attempt = { $name } 워크트리 { $verb }
