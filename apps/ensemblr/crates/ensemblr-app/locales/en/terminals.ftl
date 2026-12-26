## Every word the dock and the terminals show (phase 9): the commands'.

# What a terminal's selection is called in the composer's tray.
terminals-selection = Terminal selection

terminals-nothing-selected = Select text in the terminal to attach it.

# The Run menu's submenu, one item a run script.
terminals-run-menu = Run

# A script waits at a password prompt.
terminals-waiting-for-password = Waiting for a password

# The setup script hasn't run.
terminals-setup-not-run = Not run yet

# What the Setup pane says before its script has run here.
terminals-setup-not-run-body = Setup hasn't run in this Workspace.

# No setup script is set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-setup-script = No Setup script in

# No run scripts are set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-run-scripts = No Run scripts in

# Where a Repository's scripts are set.
terminals-settings-file = {"."}ensemblr/settings.toml

# The Setup pane's header names its script.
terminals-setup-name = Setup script

# The action an empty Setup or Run pane offers (phase 15's Settings).
terminals-set-up-scripts = Set up scripts

# Runs the setup script.
terminals-run-setup = Run Setup script

# Stops a script.
terminals-stop = Stop

# Stops a script and runs it again; starts a fresh Shell in place of one that
# ended.
terminals-restart = Restart

# Closes an ended Shell's tab.
terminals-close = Close

# A run script this Machine isn't offered.
terminals-not-available-here = Not available on this machine

# Above a Shell that came back after a daemon restart: the history above the
# line is from before the restart.
terminals-restored = Restored from before the restart

# What the masked field holds before the user types.
terminals-password = Password

# Sends the password.
terminals-send = Send

# The prompt was gone when the answer arrived: nothing was sent.
terminals-prompt-closed = The prompt closed before the answer arrived.

# The answer never reached Ensemblr's daemon.
terminals-prompt-unsent = Ensemblr couldn't send the password.

# The bar's menu of run scripts.
terminals-run-scripts = Run scripts

# The run scripts menu's last item: the Repository's Scripts pane.
terminals-configure = Configure

# The menu item for the new terminal command.
terminals-label-new-terminal = New Terminal

# The menu item for the close terminal command.
terminals-label-close-terminal = Close Terminal

# The menu item for the next terminal command.
terminals-label-next-terminal = Next Terminal

# The menu item for the previous terminal command.
terminals-label-previous-terminal = Previous Terminal

# The menu item for the run or stop default script command.
terminals-label-run-or-stop-default-script = Run or Stop Default Script

# The menu item for the restart run script command.
terminals-label-restart-run-script = Restart Run Script

# The menu item for the stop run script command.
terminals-label-stop-run-script = Stop Run Script

# The menu item for the run setup script command.
terminals-label-run-setup-script = Run Setup Script

# The menu item for the attach selection to chat command.
terminals-label-attach-selection-to-chat = Attach Selection to Chat

# The menu item for the terminal copy command.
terminals-label-terminal-copy = Copy

# The menu item for the terminal paste command.
terminals-label-terminal-paste = Paste

# Why a terminal command is disabled: no dock.
terminals-reason-no-dock = Works in a Workspace's Dock.

# Why a terminal command is disabled: no terminal.
terminals-reason-no-terminal = Works in a terminal tab.

# Why a terminal command is disabled: no run scripts.
terminals-reason-no-run-scripts = This Workspace has no Run script for this machine.

# Why a terminal command is disabled: nothing runs.
terminals-reason-nothing-runs = No Run script is running.

# Why a terminal command is disabled: no setup script.
terminals-reason-no-setup-script = This Workspace has no Setup script.

# Why a terminal command is disabled: setup runs.
terminals-reason-setup-runs = Setup is running.

# A toast: the terminal the request named has closed.
terminals-failure-unknown-terminal = That terminal has closed.

# A toast: a script of that kind already runs in the Workspace.
terminals-failure-conflict = A script of that kind is already running in this Workspace.

# A toast: the Workspace has no Setup script.
terminals-failure-no-setup-script = This Workspace has no Setup script.

# A toast: the Workspace has no Run scripts.
terminals-failure-no-run-scripts = This Workspace has no Run scripts.

# A toast: no Run script has that name. $script is the script's name as the dock shows it.
terminals-failure-unknown-run-script = There's no Run script called { $script }.

# A toast: a Run script isn't offered on this computer. $script is its name as the dock shows it.
terminals-failure-not-available-locally = { $script } isn't available on this machine.

# A toast: the user typed into a script's output pane.
terminals-failure-read-only = A script's output takes no typing. Stop the script and run it again to change what it does.

# A toast: the terminal's program has ended.
terminals-failure-exited = The terminal's program has ended.

# A toast: the terminal can't take the request right now.
terminals-failure-busy = The terminal is busy. Try again in a moment.

# A toast: a paste was over the limit and none of it was sent. $megabytes is the limit in whole megabytes.
terminals-too-large = That paste is over { $megabytes } MB, so none of it was sent.

# Why a terminal's process didn't start: no shell was found.
terminals-spawn-shell-missing = The terminal couldn't start: no shell was found.

# Why a terminal's process didn't start: the system refused a pseudo-terminal.
terminals-spawn-pty-unavailable = The terminal couldn't start: the system wouldn't open a terminal for it.

# Why a terminal's process didn't start: the program couldn't be launched.
terminals-spawn-exec-failed = The terminal couldn't start its program.

# A dock tab's name followed by the Child worktree its Shell runs in. $tab is the tab's name, $worktree the worktree's name.
terminals-tab-in = { $tab } · { $worktree }

# A Shell tab's name from the second one on. $terminal is the word for a terminal, $number the tab number.
terminals-shell-tab = { $terminal } { $number }

# A terminal's state in a script pane's header and a tab's tooltip: running.
terminals-state-running = Running

# A terminal's state: the script finished with code 0.
terminals-state-finished = Finished

# A terminal's state: stopped by a signal. $signal is the signal number.
terminals-state-signal = Stopped by signal { $signal }

# A terminal's state: exited with a non-zero code. $code is the exit code.
terminals-state-code = Exited with code { $code }

# A terminal's state: ended with no code.
terminals-state-ended = Ended

# What the Run pane says while its script isn't running. $script is the script's name as the dock shows it.
terminals-not-running = { $script } isn't running.

# Why a run script can't be picked in the run menu: this computer isn't offered it.
terminals-run-unavailable-here = Not on this machine

# Why a run script can't be picked in the run menu: another script runs. $script is the running script.
terminals-run-stop-first = Stop { $script } first

# A button that opens the address a run script listens on. $port is the port number.
terminals-open-port = Open :{ $port }

# The bar's run button while a script runs. $script is the script's name.
terminals-stop-script = Stop { $script }

# The bar's run button's tooltip: what a click runs. $script is the script's name.
terminals-run-script = Run { $script }

# The dock's toggle while the dock is open.
terminals-toggle-hide = Hide the Dock

# The dock's toggle while the dock is closed.
terminals-toggle-show = Show the Dock
