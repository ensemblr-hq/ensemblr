## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = Move from Ensemblr 0.2

# Closes the review.
cutover-close = Close

# Copies the review as a text report.
cutover-copy-report = Copy report

# Button that runs the reviewed plan.
cutover-run = Run cutover

# Leaves a review with nothing left to run.
cutover-done = Done

# Shown while the old installation is scanned.
cutover-scanning = Checking the existing installation…

# Shown while the plan runs.
cutover-applying = Moving the reviewed items…

# Headline when the plan is ready.
cutover-ready = Ready to move

# Explains the ready plan.
cutover-ready-detail = Review every item below. Run cutover applies this exact plan. If the source changes, Ensemblr stops before writing.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Quit Ensemblr 0.2 before continuing.

# Explains the blocked state.
cutover-blocked-detail = Ensemblr will check again after the older app and its daemon have stopped.

# Headline when there is nothing to move.
cutover-empty = Nothing to move

# Explains the empty state.
cutover-empty-detail = No Projects, Workspaces or resumable Sessions were found in the Ensemblr 0.2 folders.

# Headline when the scan failed.
cutover-failed = Ensemblr couldn't check the existing installation.

# Headline after the plan ran.
cutover-applied = Cutover complete

# Headline when everything was already moved.
cutover-repeated = Everything was already in place

# Button that scans again.
cutover-try-again = Check again

# Why a ready plan can't run yet, beside its button.
cutover-only-release = Only a Release build can run cutover.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Waiting for Ensemblr's daemon.

# How to go back to Ensemblr 0.2 after cutover.
cutover-rollback = Ensemblr 0.2's files are still where they were. To go back, quit this Ensemblr and reopen 0.2.

# The place items move from; a product name.
cutover-source = Ensemblr 0.2

# The place items move to: this Release build; a channel name.
cutover-destination = Release

# Summary row label.
cutover-projects = Projects

# Summary row label.
cutover-workspaces = Workspaces

# Summary row label.
cutover-sessions = Resumable Sessions

# Summary row label: items left behind.
cutover-skipped = Left in Ensemblr 0.2

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = Not moved

# A row's verdict before a run: the item will be moved.
cutover-adopt = Will move

# A row's verdict once cutover ran.
cutover-adopted = Moved

# A row's verdict: the item is already here.
cutover-already-present = Already present

# The summary's labels, read after their number: "3 will move".
cutover-already-present-count = already present

cutover-skipped-count = left in 0.2

# The summary's two rows: what the scan found, and what happens to it.
cutover-found = Found

cutover-outcome = Outcome

cutover-not-migrated-count = not moved

# The summary's label for moved items, after a run: "3 moved".
cutover-adopt-count-moved = moved

# The summary's label for items that will move, before a run: "3 will move".
cutover-adopt-count-will = will move

# The noun after a number of Projects in the summary; singular.
cutover-project-one = Project

# The noun after a number of Projects in the summary; plural.
cutover-project-other = Projects

# The noun after a number of Workspaces in the summary; singular.
cutover-workspace-one = Workspace

# The noun after a number of Workspaces in the summary; plural.
cutover-workspace-other = Workspaces

# The noun after a number of resumable Sessions in the summary; singular.
cutover-session-one = resumable Session

# The noun after a number of resumable Sessions in the summary; plural.
cutover-session-other = resumable Sessions

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = Moved { $projects } { $projects ->
        [one] Project
       *[other] Projects
    }, { $workspaces } { $workspaces ->
        [one] Workspace
       *[other] Workspaces
    } and { $sessions } { $sessions ->
        [one] resumable Session
       *[other] resumable Sessions
    }.

# A kind of data cutover doesn't move.
cutover-not-migrated-board = Board columns and ordering
cutover-not-migrated-pins = Pinned Workspaces
cutover-not-migrated-chat-tabs = Open Chat tabs and their order
cutover-not-migrated-ui-preferences = Window and interface preferences

# One kind of data not moved, whose count Ensemblr 0.2 never kept; singular. Shown after a number of kinds.
cutover-not-counted-one = more kind not moved, count unknown

# The same, plural.
cutover-not-counted-other = more kinds not moved, counts unknown

# A row's count when Ensemblr 0.2 kept none.
cutover-observed-unknown = Not counted in Ensemblr 0.2

# A row's count in Ensemblr 0.2. { $count } is a number.
cutover-observed-count = { $count } found in Ensemblr 0.2

# Why an item is left in Ensemblr 0.2.
cutover-skip-unsafe-path = Unsafe path
cutover-skip-missing = Path no longer exists
cutover-skip-not-directory = Expected a folder
cutover-skip-not-repository = No supported Git repository
cutover-skip-broken-worktree = Broken Git worktree
cutover-skip-branch-collision = Branch already used by another Workspace
cutover-skip-session-collision = Session already belongs to another Workspace
cutover-skip-malformed-config = Config could not be read safely

# A Harness's name; product names, keep as is.
cutover-harness-claude-code = Claude Code
cutover-harness-codex = Codex
cutover-harness-pi = Pi
cutover-harness-fake = Test agent

# A skipped item 0.2's files don't name.
cutover-unreadable-item = Unreadable item
