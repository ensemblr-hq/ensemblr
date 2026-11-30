## Review of what Ensemblr can add from Ensemblr 0.2.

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
cutover-applying = Adding…

# Headline when the plan is ready.
cutover-ready = Ready to add

# Explains the ready plan.
cutover-ready-detail = Review the plan below before you apply it. If anything changes, check the new plan before applying.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Ensemblr 0.2 is still running

# Explains the blocked state.
cutover-blocked-detail = Quit Ensemblr 0.2, then check again.

# Headline when there is nothing to add.
cutover-empty = Nothing to add

# Explains the empty state.
cutover-empty-detail = You can still apply this plan to finish the review for this folder.

# Headline when the scan failed.
cutover-failed = Ensemblr couldn't complete the review

# Headline after the plan ran.
cutover-applied = Review complete

# Headline when no new records were added.
cutover-repeated = No new Projects, Workspaces or Sessions were adopted.

# Button that scans again.
cutover-try-again = Check again

# Why a ready plan can't run yet, beside its button.
cutover-only-release = Only an installed copy of Ensemblr can do this.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Waiting for Ensemblr's daemon.

# Summary row label.
cutover-projects = Projects

# Summary row label.
cutover-workspaces = Workspaces

# Summary row label.
cutover-sessions = Resumable Sessions

# Summary row label: items left behind.
cutover-skipped = Left in Ensemblr 0.2

# Summary row label: kinds of data that are not carried over.
cutover-not-migrated = Not carried over

# A row's verdict before a run: the item will be added.
cutover-adopt = Will be added

# A row's verdict once cutover ran.
cutover-adopted = Added

# A row's verdict: the item is already here.
cutover-already-present = Already present

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = Added { $projects } { $projects ->
        [one] Project
       *[other] Projects
    }, { $workspaces } { $workspaces ->
        [one] Workspace
       *[other] Workspaces
    } and { $sessions } { $sessions ->
        [one] resumable Session
       *[other] resumable Sessions
    }.

# A kind of data the review doesn't carry over.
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

# Heading for confirming the suggested root folder.
cutover-root-title = Confirm the root folder

# Why the folder needs confirmation.
cutover-root-detail = Confirm the folder Ensemblr 0.2 uses. If you choose a different folder, 0.2 keeps using its old location.

# Explains why the folder picker is unavailable.
cutover-environment-root = An environment variable sets this folder.

# What Apply changes and what to close before continuing.
cutover-before-apply = Apply is the first step that makes changes. Ensemblr leaves the 0.2 database and your Workspace files intact. Quit Ensemblr 0.2 before continuing.

# Explains which root Ensemblr uses after Apply.
cutover-root-after-apply = After Apply, Ensemblr uses this folder as its root, even if there’s nothing to import.

# Recovery when an environment variable fixes a refused root.
cutover-fixed-root-recovery = Ensemblr can’t use this root folder. Change the environment variable that sets it, then restart Ensemblr and its daemon.

# Confirms the proposed folder and checks it.
cutover-confirm-root = Confirm folder

# Opens the folder picker.
cutover-change-root = Choose another folder

# Returns to the root selection step.
cutover-review-root = Change folder

# The proposed folder does not exist.
cutover-root-missing = Ensemblr couldn't find this folder. Restore it before confirming it.

# The confirmed folder was replaced during Apply.
cutover-root-changed = This folder was replaced during Apply.

# Some evidence about the old installation could not be read.
cutover-evidence = Ensemblr couldn't check part of the 0.2 installation. Confirm the folder to check what can be adopted.

# Recovery when some of the requested changes may already be in place.
cutover-review-again = Some changes may already be in place. It's safe to check again and review a fresh plan.
cutover-root-interrupted = Some changes may already be in place. Confirm the folder and review a fresh plan. Quit Ensemblr 0.2 before continuing. Its database and your Workspace files stay intact.

# Opens the confirmation for turning off future offers.
cutover-decline = Don't offer this again

# Heading of the permanent decline confirmation.
cutover-decline-title = Stop offering this review?

# Explains how to open the review manually after declining.
cutover-decline-detail = You can still open it from the app menu or command palette with “Move from Ensemblr 0.2…”.

# Turns off future offers.
cutover-decline-confirm = Don't offer this again

# Closes the permanent decline confirmation.
cutover-cancel = Cancel

# Heading of the settings section.
cutover-settings = Settings

# The same settings file is already in use.
cutover-settings-shared = Both versions use the same settings file. Your existing settings already apply.
cutover-settings-source = Settings file in Ensemblr 0.2
cutover-settings-destination = Settings file in this version

# Explains why imported executable settings need review.
cutover-settings-run-later = Imported scripts, commands and executable paths can run later. Check their values before applying.

# Heading for settings that will be imported.
cutover-settings-imported = Settings to import

# Heading for settings already set in the destination.
cutover-settings-kept = Settings already set

# Heading for settings the plan will skip.
cutover-settings-skipped = Settings to skip

# A managed setting needs separate setup.
cutover-settings-managed = Managed setting. Set it up separately in this version.

# This version cannot use the value.
cutover-settings-invalid = This version can't use this value.

# An existing setting conflicts with the proposed value.
cutover-settings-conflict = Conflicts with a setting already in use.

# Counts of Projects, Workspaces and resumable Sessions found.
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

# Counts by outcome before or after Apply.
cutover-outcome-summary = { $adopt } { $tense ->
        [applied] added
       *[review] will be added
    } · { $present } already present · { $skipped } left in 0.2 · { $omitted } not carried over{ $unknown ->
        [0] { "" }
        [one] { " · " }{ $unknown } more kind not carried over, count unknown
       *[other] { " · " }{ $unknown } more kinds not carried over, counts unknown
    }

# Heading for settings imported by Apply.
cutover-settings-imported-done = Settings imported

# Heading for settings skipped by Apply.
cutover-settings-skipped-done = Settings skipped
