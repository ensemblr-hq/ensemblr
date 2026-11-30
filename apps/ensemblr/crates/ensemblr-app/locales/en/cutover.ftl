## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = Move from Ensemblr 0.2

# Closes the review.
cutover-close = Not now

# Copies the review as a text report.
cutover-copy-report = Copy report

# Button that runs the reviewed plan.
cutover-run = Apply

# Leaves a review with nothing left to run.
cutover-done = Done

# Shown while the old installation is scanned.
cutover-scanning = Checking the existing installation…

# Shown while the plan runs.
cutover-applying = Moving the reviewed items…

# Headline when the plan is ready.
cutover-ready = Ready to move

# Explains the ready plan.
cutover-ready-detail = Review the plan below before you apply it. If anything changes, check the new plan before applying.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Ensemblr 0.2 is still running

# Explains the blocked state.
cutover-blocked-detail = Quit Ensemblr 0.2 and stop its daemon, then check again.

# Headline when there is nothing to move.
cutover-empty = Nothing to move

# Explains the empty state.
cutover-empty-detail = You can still apply this plan to finish the review for this folder.

# Headline when the scan failed.
cutover-failed = Ensemblr couldn't complete the review

# Headline after the plan ran.
cutover-applied = Cutover complete

# Headline when everything was already moved.
cutover-repeated = No new Projects, Workspaces or Sessions were adopted.

# Button that scans again.
cutover-try-again = Check again

# Why a ready plan can't run yet, beside its button.
cutover-only-release = Only a Release build can run cutover.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Waiting for Ensemblr's daemon.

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

cutover-root-title = Confirm your Workspaces folder

cutover-root-detail = Confirm the folder Ensemblr 0.2 uses. If you choose a different folder, 0.2 keeps using its old location.

cutover-environment-root = An environment variable sets this folder.

cutover-before-apply = Apply is the first step that makes changes. Ensemblr leaves the 0.2 database and your Workspace files intact. Quit 0.2 and stop its daemon before continuing.

cutover-linux-settings = On Linux, both versions of Ensemblr use the same settings file.

cutover-confirm-root = Confirm folder

cutover-change-root = Choose another folder

cutover-review-root = Change folder

cutover-root-missing = Ensemblr couldn't find this folder. Restore it before confirming it.

cutover-root-changed = This folder was replaced during Apply. Confirm it again and review a fresh plan.

cutover-evidence = Ensemblr couldn't check part of the 0.2 installation. Confirm the folder to check what can be adopted.

cutover-review-again = Some changes may already be in place. It's safe to check again and review a fresh plan.

cutover-decline = Don't offer this again

cutover-decline-title = Stop offering this review?

cutover-decline-detail = You can still open it from the app menu or command palette with “Move from Ensemblr 0.2…”.

cutover-decline-confirm = Don't offer this again

cutover-cancel = Cancel

cutover-settings = Settings

cutover-settings-shared = Your existing settings already apply.

cutover-settings-run-later = Imported scripts, commands and executable paths can run later. Check their values before applying.

cutover-settings-imported = Settings to import

cutover-settings-kept = Settings already set

cutover-settings-skipped = Settings to skip

cutover-settings-managed = Managed setting. Set it up separately in this version.

cutover-settings-invalid = This version can't use this value.

cutover-settings-conflict = Conflicts with a setting already in use.

cutover-found-summary = { $projects } { $projects ->
        [one] Project
       *[other] Projects
    } · { $workspaces } { $workspaces ->
        [one] Workspace
       *[other] Workspaces
    } · { $sessions } { $sessions ->
        [one] resumable Session
       *[other] resumable Sessions
    }

cutover-outcome-summary = { $adopt } { $tense ->
        [applied] moved
       *[review] will move
    } · { $present } already present · { $skipped } left in 0.2 · { $omitted } not moved{ $unknown ->
        [0] { "" }
        [one] { " · " }{ $unknown } more kind not moved, count unknown
       *[other] { " · " }{ $unknown } more kinds not moved, counts unknown
    }

cutover-settings-imported-done = Settings imported

cutover-settings-skipped-done = Settings skipped
