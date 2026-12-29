## The right panel's words: its tabs, All files, Changes and Go to File.

# The source menu's first two items.
review-panel-all-changes = 모든 변경 사항

# The uncommitted changes, as the source menu names them.
review-panel-uncommitted = 커밋하지 않은 변경 사항

# The source menu's group of commits.
review-panel-commits = 커밋

# The uncommitted changes, on the strip's chip that leaves them.
review-panel-uncommitted-short = 커밋되지 않음

# The source menu's button.
review-panel-choose-source = 표시할 변경 사항 선택

# The chip that goes back to All changes.
review-panel-show-all = 모든 변경 사항 표시

# The grouping toggle, while the list is flat.
review-panel-group-by-folder = 폴더별로 묶기

# The grouping toggle, while the list is by folder.
review-panel-show-as-list = 목록으로 표시

# The Agents tab's toggle, while closed agents are hidden.
review-panel-show-closed-agents = 닫힌 에이전트 표시

# The Agents tab's toggle, while closed agents show.
review-panel-hide-closed-agents = 닫힌 에이전트 숨기기

# The same toggle beside the count of closed agents: hides them.
review-panel-hide = 숨기기

# The same toggle beside the count of closed agents: shows them.
review-panel-show = 표시

# How many of the Workspace's agents are closed.
review-panel-closed-agents = { $count ->
    [0] 닫힌 에이전트 없음
   *[other] 닫힌 에이전트 { $count }개
}

# What the banner offers.
review-panel-operation-next = 계속하려면 충돌을 해결하거나 에이전트에게 요청하세요.

# The list is on its way.
review-panel-loading = 변경 사항을 읽는 중…

# A large folder: it doesn't open by itself.
review-panel-large = 큰 폴더예요. 열면 목록을 가져와요.

# The worktree's first page is on its way.
review-panel-listing = 목록을 가져오는 중…

# An open folder that holds nothing.
review-panel-empty-folder = 이 폴더는 비어 있어요.

# An empty worktree.
review-panel-empty-worktree = 이 워크트리는 비어 있어요.

# Go to File's field.
review-panel-search-placeholder = 파일로 이동

# All files' tool, which opens Go to File.
review-panel-go-to-file = 파일로 이동

# Nothing matched.
review-panel-no-match = 일치하는 파일이 없어요.

# The index is still being built.
review-panel-indexing = 워크트리를 색인하는 중이에요. 일치하는 파일이 더 나올 수 있어요.

# The panel with nothing to show: no Workspace.
review-panel-no-workspace = 변경 사항을 검토할 워크스페이스를 선택하세요.

# A row's Viewed toggle on a file already viewed: what clicking it does.
review-panel-mark-not-viewed = 미확인으로 표시

# A row's Viewed toggle on a file not yet viewed: what clicking it does.
review-panel-mark-viewed = 확인함으로 표시

# The heading over the conflicted files.
review-panel-group-conflicts = 충돌

# The heading over the changed files.
review-panel-group-changes = 변경 사항

# A file's status as one letter, which carries it without colour: added. Keep it to one character.
# Same as English.
review-panel-letter-added = A

# A file's status as one letter: untracked. Keep it to one character.
# Same as English.
review-panel-letter-untracked = U

# A file's status as one letter: modified. Keep it to one character.
# Same as English.
review-panel-letter-modified = M

# A file's status as one letter: deleted. Keep it to one character.
# Same as English.
review-panel-letter-deleted = D

# A file's status as one letter: renamed. Keep it to one character.
# Same as English.
review-panel-letter-renamed = R

# A file's status as one letter: conflicted. Keep it to one character.
# Same as English.
review-panel-letter-conflicted = !

# A file's status in words, the letter's tooltip and accessible name: added.
review-panel-status-added = 추가됨

# A file's status in words: not tracked by git yet.
review-panel-status-untracked = 추적되지 않음

# A file's status in words: modified.
review-panel-status-modified = 수정됨

# A file's status in words: deleted.
review-panel-status-deleted = 삭제됨

# A file's status in words: renamed.
review-panel-status-renamed = 이름 변경됨

# A file's status in words: in conflict.
review-panel-status-conflicted = 충돌함

# A Changes row's accessible name. $name is the file, $status its status in words.
# Same as English.
review-panel-file-label = { $name }, { $status }

# The banner shown when a merge stopped on conflicts.
review-panel-operation-merge = 충돌로 병합이 중단됐어요.

# The banner shown when a rebase stopped on conflicts.
review-panel-operation-rebase = 충돌로 리베이스가 중단됐어요.

# The banner shown when a cherry-pick stopped on conflicts.
review-panel-operation-cherry-pick = 충돌로 체리픽이 중단됐어요.

# The banner shown when a revert stopped on conflicts.
review-panel-operation-revert = 충돌로 되돌리기가 중단됐어요.

# Why the Changes list isn't the whole of what was asked: there is no base branch.
review-panel-degraded-no-base = 기준 브랜치를 알 수 없어 커밋하지 않은 변경 사항을 표시해요.

# Why the Changes list isn't the whole of what was asked: the repository couldn't be read.
review-panel-degraded-unreadable = Ensemblr가 저장소를 읽지 못해 이전 목록을 표시해요.

# The title of the empty state when the source shown has no changes.
review-panel-no-changes-title = 아직 변경 사항 없음

# The line under that title.
review-panel-no-changes-line = 변경 사항이 생기면 여기에 표시돼요.

# The title of the empty state when there are no uncommitted changes.
review-panel-nothing-uncommitted-title = 커밋하지 않은 변경 사항 없음

# The line under that title.
review-panel-nothing-uncommitted-line = 모든 변경 사항이 커밋에 포함되어 있어요.

# A folder's unlisted rest. $count is how many entries are not shown.
review-panel-more = 외 { $count }개

# What Go to File's keys do. $open and $attach are key chords such as ↵ and ⌘↵.
review-panel-search-hint = { $open } 열기 · { $attach } 채팅에 첨부
