## The shell's words: the title band, History, the empty and error states (phase 7, Builder A).

# The product's name, beside its mark when nothing else is named.
shell-product = Ensemblr
# What the breadcrumb calls a view that isn't one Workspace. Case: workspace.
shell-view-workspace = Workspace
# What the breadcrumb calls a view that isn't one Workspace. Case: board.
shell-view-board = Board
# What the breadcrumb calls a view that isn't one Workspace. Case: history.
shell-view-history = History
# What the breadcrumb calls a view that isn't one Workspace. Case: linear.
shell-view-linear = Linear
# What the breadcrumb calls a view that isn't one Workspace. Case: cutover.
shell-view-cutover = Review
# What the breadcrumb calls a view that isn't one Workspace. Case: settings.
shell-view-settings = Settings
# What the breadcrumb calls a view that isn't one Workspace. Case: onboarding.
shell-view-onboarding = Setup
# A disabled command's tooltip: what it is, and why it can't run now.
shell-disabled = { $label }: { $reason }
# The Linux title band's menu button.
shell-main-menu = Menu
# The welcome screen's line under the wordmark, with no Project yet.
shell-welcome-first = Run coding agents side by side, each in its own worktree.
# The line with Projects but no Workspace shown.
shell-welcome-again = Pick a Workspace in the sidebar, or add another Project.
# The failure's action: connect again now.
shell-retry = Retry
# The centre when the daemon can't be reached; the app keeps trying.
shell-unreachable = Can't reach the Ensemblr daemon.
# Unreachable next.
shell-unreachable-next = Ensemblr keeps trying, and waits longer between tries while nothing changes.
# The button that copies the path a refusal shows, and what it says once it has.
shell-copy-path = Copy path
# Path copied.
shell-path-copied = Copied.
# Said once a command is copied.
shell-copied = Copied
# The local history couldn't be opened: what the screen says.
shell-history-unreadable = Ensemblr can't open its local history.
# History unreadable next.
shell-history-unreadable-next = Its database file is damaged or can't be read. Recovery help shows the file: move it aside, then retry, and Ensemblr starts a new, empty history. Your repositories and their worktrees stay as they are.
# Shows the database file in the file manager.
shell-recovery-help = Recovery help
# The disclosure over the log's last lines.
shell-details = Details
# Hide details.
shell-hide-details = Hide details
# The buttons beside Retry when the daemon left a log: open it, and copy what the screen says with the log's end, to paste in a report.
shell-open-log = Open log
# Copy diagnostics.
shell-copy-diagnostics = Copy diagnostics
# Diagnostics copied.
shell-diagnostics-copied = Copied.
# The no-daemon screen as text: what it says, the log's path and end.
shell-diagnostics = Log: { $display }
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-reason = It said: { $why }. Fix that, then retry.
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-forbidden-place-next = Quit Ensemblr, set { $dirs } to a folder of its own or unset it, then open Ensemblr again.
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-places-next = Check that HOME is set and that { $dirs } holds an absolute path, quit Ensemblr and open it again.
# The centre when the daemon speaks another protocol version.
shell-incompatible = The running daemon is from another version of Ensemblr.
# Incompatible next.
shell-incompatible-next = Stop it by running this in a terminal, then retry. Ensemblr starts the daemon that matches it.
# The command that stops it. The app can't ask it to stop: it refuses this version's handshake.
shell-stop-old-daemon = pkill -x ensemblr-daemon
# An archived Workspace's changes when it changed nothing.
shell-no-changes = No changes
# The button that widens History back to every Project.
shell-every-project = Show every Project
# History with nothing archived.
shell-nothing-archived = Nothing archived yet
# Nothing archived line.
shell-nothing-archived-line = An archived Workspace keeps its branch and its work, and comes back from here.
# A History row's open lock, as its tooltip.
shell-lock = Lock against bulk delete
# A History row's closed lock, as its tooltip.
shell-unlock = Unlock
# Why a locked row's box can't be ticked.
shell-locked-no-tick = Locked against bulk delete. Unlock it to select it.
# The box over History's rows, with none ticked.
shell-select-all = Select all
# The same box once some are ticked.
shell-selected = { $count } selected
# The button that deletes the ticked Workspaces, after asking.
shell-delete-selected = Delete { $count }
# Its dialog's title, for more than one; one alone asks as its row's Delete does.
shell-delete-many-title = Delete { $count } Workspaces?
# Its body.
shell-delete-many-body = Their archived work, their worktrees and the branches they made go for good.

# The right panel's tab for the agents; keep it short.
shell-right-panel-tab-agents = Agents
# The right panel's tab for every file in the Workspace; keep it short.
shell-right-panel-tab-all-files = All files
# The right panel's tab for the changes; keep it short.
shell-right-panel-tab-changes = Changes
# The right panel's tab for the pull request's checks; keep it short.
shell-right-panel-tab-checks = Checks
# The dock's tab that runs the setup script; keep it short.
shell-dock-tab-setup = Setup
# The dock's tab that runs the run script; keep it short.
shell-dock-tab-run = Run
# The dock's tab for a terminal; keep it short.
shell-dock-tab-terminal = Terminal

# Why the daemon is down, in the no-daemon screen: it is the generic next step.
shell-down-log-says = Its log says why. Fix that, then retry.
# The no-daemon screen's headline when the daemon stopped as it started.
shell-down-stopped = The Ensemblr daemon stopped as it started.
# What to do when Ensemblr couldn't run the daemon at all.
shell-down-not-run = Ensemblr couldn't run it. Check that it is installed, then retry.
# The no-daemon screen's headline when the daemon refused the folder it was given.
shell-down-forbidden-place = The daemon won't use this folder. It belongs to another Ensemblr channel, to Ensemblr 0.2 or to Concierge.
# The no-daemon screen's headline when something else sits where the daemon's socket goes.
shell-down-socket-occupied = Something that isn't the daemon's socket is where its socket goes.
# What to do when something else sits where the daemon's socket goes.
shell-down-socket-occupied-next = Move or delete it, then retry.
# The no-daemon screen's headline when the daemon couldn't listen on its socket.
shell-down-listen = The daemon couldn't listen on its socket.
# The no-daemon screen's headline when the daemon couldn't prepare one of its folders.
shell-down-directory = The daemon couldn't prepare one of its folders.
# What to do when the daemon couldn't prepare one of its folders.
shell-down-directory-next = Its log names the folder and the error. Fix that, then retry.
# The no-daemon screen's headline when the daemon couldn't start watching files.
shell-down-watch = The daemon couldn't start watching files.
# The no-daemon screen's headline when the daemon couldn't read an environment variable.
shell-down-environment = The daemon couldn't read one of its environment variables.
# What to do when the daemon couldn't read an environment variable.
shell-down-environment-next = Its log names the variable. Fix or unset it, quit Ensemblr and open it again.
# The no-daemon screen's headline when the daemon couldn't work out where to keep its files.
shell-down-places = The daemon couldn't work out where to keep its files.

# A Workspace with no changes against its Base branch, in the title band.
shell-changes-none = No changes yet
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-files = { $files ->
        [one] { $files } file
       *[other] { $files } files
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added = +{ $added } · { $files ->
        [one] { $files } file
       *[other] { $files } files
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-removed = −{ $removed } · { $files ->
        [one] { $files } file
       *[other] { $files } files
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added-removed = +{ $added } −{ $removed } · { $files ->
        [one] { $files } file
       *[other] { $files } files
    }
# History's title line: how many Workspaces are archived.
shell-archived = { $count ->
        [one] { $count } archived Workspace
       *[other] { $count } archived Workspaces
    }
# History's title line narrowed to one Project.
shell-archived-in = { $count ->
        [one] { $count } archived Workspace in { $project }
       *[other] { $count } archived Workspaces in { $project }
    }
