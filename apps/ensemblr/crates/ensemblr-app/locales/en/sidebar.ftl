## The sidebar's words: the nav, the rows' accessible names, the footer's health phrases, and the dialogs its rows open (phase 7, Builder B).

# The raised button at the top, and its menu's other two ways to add a Project (Open project… is [`OPEN_PROJECT`]).
sidebar-new-project = New Project
# Open repository: clones from GitHub, GitLab or any git address.
sidebar-open-hosted-project = Open Repository…
# Quick start.
sidebar-quick-start = Quick Start…
# The search button's tooltip.
sidebar-search = Search Projects and Workspaces
# The filter field's placeholder.
sidebar-filter-placeholder = Filter Projects and Workspaces
# The nav's rows.
sidebar-board = Board
# History.
sidebar-history = History
# The Issues view, while a tracker account is connected or a Project has a GitHub or GitLab repository.
sidebar-issues = Issues
# Needs you.
sidebar-needs-you = Needs you
# The pinned group's header.
sidebar-pinned = Pinned
# The Projects' header, below the pinned group.
sidebar-projects = Projects
# A Project header's + button's tooltip, naming the Project it adds to.
sidebar-new-in = New Workspace in { $project }
# A row's menu button.
sidebar-row-menu = More
# The empty sidebar.
sidebar-no-projects = No Projects yet.
# Its action.
sidebar-open-project = Open Project
# New project's menu item that opens a folder.
sidebar-open-project-item = Open Project…
# The folder picker's button.
sidebar-open-project-prompt = Open
# A filter that matches nothing.
sidebar-no-matches = No Projects or Workspaces match.
# The footer's help button.
sidebar-shortcuts = Keyboard shortcuts
# The rename dialog.
sidebar-rename-title = Rename Workspace
# Its button.
sidebar-rename = Rename
# Its note: what follows the name.
sidebar-rename-note = A branch this Workspace made follows the new name.
# The archive dialog's title.
sidebar-archive-title = Archive { $name }?
# Its body.
sidebar-archive-body = Its worktree is removed; History keeps its work to restore. Files git ignores are deleted, except .context and those that Files to copy covers.
# Its button.
sidebar-archive = Archive
# The delete dialog's title.
sidebar-delete-title = Delete { $name }?
# Its body.
sidebar-delete-body = Its archived work, its worktree and the branch it made go for good.
# Its button.
sidebar-delete = Delete
# A Harness's name. Case: claude-code.
sidebar-harness-claude-code = Claude Code
# A Harness's name. Case: codex.
sidebar-harness-codex = Codex
# A Harness's name. Case: pi.
sidebar-harness-pi = Pi
# Muse Code's name.
sidebar-harness-muse = Muse Code
# A Harness's name. Case: fake.
sidebar-harness-fake = The test agent
# What a mark says to a screen reader and in its tooltip. Case: idle.
sidebar-mark-name-idle = Idle
# What a mark says to a screen reader and in its tooltip. Case: working.
sidebar-mark-name-working = Working
# What a mark says to a screen reader and in its tooltip. Case: needs-approval.
sidebar-mark-name-needs-approval = Needs you: approval
# What a mark says to a screen reader and in its tooltip. Case: needs-answer.
sidebar-mark-name-needs-answer = Needs you: a question
# What a mark says to a screen reader and in its tooltip. Case: needs-password.
sidebar-mark-name-needs-password = Needs you: a password
# What a mark says to a screen reader and in its tooltip. Case: needs-review.
sidebar-mark-name-needs-review = Needs you: a plan to review
# What a mark says to a screen reader and in its tooltip. Case: needs-notification.
sidebar-mark-name-needs-notification = Needs you: an agent left a message
# What a mark says to a screen reader and in its tooltip. Case: finished.
sidebar-mark-name-finished = Finished, unread
# A Workspace mark's tooltip for a failed Session: its `session`'s name ahead of what `said` says.
sidebar-session-failed = { $session }: { $said }
# Where a Workspace's branch and pull request stand, in words. $forge is `github`, `gitlab` or `other`: a merge request on GitLab, a pull request elsewhere. $number is its number.
sidebar-git-name-number = { $forge ->
    [gitlab] Merge request !{ $number }
   *[other] Pull request #{ $number }
}
# What a Workspace's pull request is called before its number is known. $forge is `github`, `gitlab` or `other`.
sidebar-git-name-pull-request = { $forge ->
    [gitlab] Merge request
   *[other] Pull request
}
# Where a Workspace's branch and pull request stand, in words. Case: branch. $forge is `github`, `gitlab` or `other`.
sidebar-git-name-branch = { $forge ->
    [gitlab] No merge request yet
   *[other] No pull request yet
}
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-draft = { $pr } · draft
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-open = { $pr } open
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-checking = { $pr } open · checks running
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-failing = { $pr } open · checks failing
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-conflicting = { $pr } open · conflicts with its base
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-ready = { $pr } open · ready to merge
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-merged = { $pr } merged
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-closed = { $pr } closed
# Where a Workspace's branch and pull request stand, in words. Case: done.
sidebar-git-name-done = Archived
# The footer's phrase and each popover line's. Case: ready.
sidebar-health-ready = Ready
# The footer's phrase and each popover line's. Case: checking.
sidebar-health-checking = Checking agents
# The footer's phrase and each popover line's. Case: connecting.
sidebar-health-connecting = Connecting
# The footer's phrase and each popover line's. Case: unreachable.
sidebar-health-unreachable = Daemon not running
# The footer's phrase and each popover line's. Case: incompatible.
sidebar-health-incompatible = Daemon needs a restart
# The footer's phrase and each popover line's. Case: no-agent.
sidebar-health-no-agent = No agent installed
# The footer's phrase and each popover line's.
sidebar-health-setup = { $setup } needs fixing
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-installed = { $harness } not installed
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-executable = { $harness } can't run
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-version-unreadable = { $harness } gave no version
# The footer's phrase: the Harness is older than Ensemblr can run. harness: its name.
sidebar-health-harness-too-old = { $harness } is too old
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-signed-in = { $harness } not signed in
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-no-models = { $harness } offers no model
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-timed-out = { $harness } didn't answer
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-models-unreadable = { $harness } models unreadable
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-installed = Not installed
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-executable = Can't run
# A popover line's state for a Harness with a problem.
sidebar-line-state-version-unreadable = Gave no version
# A Harness's state beside its name: older than Ensemblr can run.
sidebar-line-state-too-old = Too old
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-signed-in = Not signed in
# A popover line's state for a Harness with a problem.
sidebar-line-state-no-models = Offers no model
# A popover line's state for a Harness with a problem.
sidebar-line-state-timed-out = Didn't answer
# A popover line's state for a Harness with a problem.
sidebar-line-state-models-unreadable = Models unreadable
# What a popover line is about. Case: daemon.
sidebar-line-daemon = Daemon
# A popover line's state, after its subject. Case: ready.
sidebar-line-state-ready = Ready
# A popover line's state, after its subject. Case: checking.
sidebar-line-state-checking = Checking
# A popover line's state, after its subject. Case: connecting.
sidebar-line-state-connecting = Connecting
# A popover line's state, after its subject. Case: unreachable.
sidebar-line-state-unreachable = Not running
# A popover line's state, after its subject. Case: incompatible.
sidebar-line-state-incompatible = Another version
# A popover line's state, after its subject. Case: no-agent.
sidebar-line-state-no-agent = None installed
# A popover line's state, after its subject. Case: setup.
sidebar-line-state-setup = Needs fixing
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script-port = { $script } runs on :{ $port }
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script = { $script } runs
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-shell = { $command } runs in { $shell }
