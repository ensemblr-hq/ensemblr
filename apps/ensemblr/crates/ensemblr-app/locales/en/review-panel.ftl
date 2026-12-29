## The right panel's words: its tabs, All files, Changes and Go to File.

# The source menu's first two items.
review-panel-all-changes = All changes

# The uncommitted changes, as the source menu names them.
review-panel-uncommitted = Uncommitted changes

# The source menu's group of commits.
review-panel-commits = Commits

# The uncommitted changes, on the strip's chip that leaves them.
review-panel-uncommitted-short = Uncommitted

# The source menu's button.
review-panel-choose-source = Choose changes to show

# The chip that goes back to All changes.
review-panel-show-all = Show all changes

# The grouping toggle, while the list is flat.
review-panel-group-by-folder = Group by folder

# The grouping toggle, while the list is by folder.
review-panel-show-as-list = Show as a list

# The Agents tab's toggle, while closed agents are hidden.
review-panel-show-closed-agents = Show closed agents

# The Agents tab's toggle, while closed agents show.
review-panel-hide-closed-agents = Hide closed agents

# The same toggle beside the count of closed agents: hides them.
review-panel-hide = Hide

# The same toggle beside the count of closed agents: shows them.
review-panel-show = Show

# How many of the Workspace's agents are closed.
review-panel-closed-agents = { $count ->
    [0] No closed agents
    [one] { $count } closed agent
   *[other] { $count } closed agents
}

# What the banner offers.
review-panel-operation-next = Resolve the conflicts to continue it, or ask the agent to.

# The list is on its way.
review-panel-loading = Reading the changes…

# A large folder: it doesn't open by itself.
review-panel-large = Large folder. Open to list it.

# The worktree's first page is on its way.
review-panel-listing = Listing…

# An open folder that holds nothing.
review-panel-empty-folder = This folder is empty.

# An empty worktree.
review-panel-empty-worktree = This worktree is empty.

# Go to File's field.
review-panel-search-placeholder = Go to file

# All files' tool, which opens Go to File.
review-panel-go-to-file = Go to file

# Nothing matched.
review-panel-no-match = No file matches.

# The index is still being built.
review-panel-indexing = Still indexing the worktree; more may match soon.

# The panel with nothing to show: no Workspace.
review-panel-no-workspace = Select a Workspace to review its changes.

# A row's Viewed toggle on a file already viewed: what clicking it does.
review-panel-mark-not-viewed = Mark not viewed

# A row's Viewed toggle on a file not yet viewed: what clicking it does.
review-panel-mark-viewed = Mark viewed

# The heading over the conflicted files.
review-panel-group-conflicts = Conflicts

# The heading over the changed files.
review-panel-group-changes = Changes

# A file's status as one letter, which carries it without colour: added. Keep it to one character.
review-panel-letter-added = A

# A file's status as one letter: untracked. Keep it to one character.
review-panel-letter-untracked = U

# A file's status as one letter: modified. Keep it to one character.
review-panel-letter-modified = M

# A file's status as one letter: deleted. Keep it to one character.
review-panel-letter-deleted = D

# A file's status as one letter: renamed. Keep it to one character.
review-panel-letter-renamed = R

# A file's status as one letter: conflicted. Keep it to one character.
review-panel-letter-conflicted = !

# A file's status in words, the letter's tooltip and accessible name: added.
review-panel-status-added = Added

# A file's status in words: not tracked by git yet.
review-panel-status-untracked = Untracked

# A file's status in words: modified.
review-panel-status-modified = Modified

# A file's status in words: deleted.
review-panel-status-deleted = Deleted

# A file's status in words: renamed.
review-panel-status-renamed = Renamed

# A file's status in words: in conflict.
review-panel-status-conflicted = Conflicted

# A Changes row's accessible name. $name is the file, $status its status in words.
review-panel-file-label = { $name }, { $status }

# The banner shown when a merge stopped on conflicts.
review-panel-operation-merge = A merge stopped on conflicts.

# The banner shown when a rebase stopped on conflicts.
review-panel-operation-rebase = A rebase stopped on conflicts.

# The banner shown when a cherry-pick stopped on conflicts.
review-panel-operation-cherry-pick = A cherry-pick stopped on conflicts.

# The banner shown when a revert stopped on conflicts.
review-panel-operation-revert = A revert stopped on conflicts.

# Why the Changes list isn't the whole of what was asked: there is no base branch.
review-panel-degraded-no-base = No base branch is known, so these are the uncommitted changes.

# Why the Changes list isn't the whole of what was asked: the repository couldn't be read.
review-panel-degraded-unreadable = Ensemblr couldn't read the repository; this is the last list.

# The title of the empty state when the source shown has no changes.
review-panel-no-changes-title = No changes yet

# The line under that title.
review-panel-no-changes-line = Edits show here as they're made.

# The title of the empty state when there are no uncommitted changes.
review-panel-nothing-uncommitted-title = Nothing uncommitted

# The line under that title.
review-panel-nothing-uncommitted-line = Everything is in a commit.

# A folder's unlisted rest. $count is how many entries are not shown.
review-panel-more = { $count } more

# What Go to File's keys do. $open and $attach are key chords such as ↵ and ⌘↵.
review-panel-search-hint = { $open } opens · { $attach } attaches to the chat
