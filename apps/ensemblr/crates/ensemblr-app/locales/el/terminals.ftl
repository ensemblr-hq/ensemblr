## Every word the dock and the terminals show (phase 9): the commands'.

# What a terminal's selection is called in the composer's tray.
terminals-selection = Επιλογή τερματικού

terminals-nothing-selected = Επιλέξτε κείμενο στο τερματικό για να το επισυνάψετε.

# The Run menu's submenu, one item a run script.
terminals-run-menu = Εκτέλεση

# A script waits at a password prompt.
terminals-waiting-for-password = Αναμονή για κωδικό πρόσβασης

# The setup script hasn't run.
terminals-setup-not-run = Δεν έχει εκτελεστεί ακόμη

# What the Setup pane says before its script has run here.
terminals-setup-not-run-body = Η εγκατάσταση δεν έχει εκτελεστεί σε αυτόν τον χώρο εργασίας.

# No setup script is set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-setup-script = Δεν υπάρχει σενάριο εγκατάστασης στο

# No run scripts are set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-run-scripts = Δεν υπάρχουν σενάρια εκτέλεσης στο

# Where a Repository's scripts are set.
# Same as English.
terminals-settings-file = {"."}ensemblr/settings.toml

# The Setup pane's header names its script.
terminals-setup-name = Σενάριο εγκατάστασης

# The action an empty Setup or Run pane offers (phase 15's Settings).
terminals-set-up-scripts = Ρύθμιση σεναρίων

# Runs the setup script.
terminals-run-setup = Εκτέλεση σεναρίου εγκατάστασης

# Stops a script.
terminals-stop = Διακοπή

# Stops a script and runs it again; starts a fresh Shell in place of one that
# ended.
terminals-restart = Επανεκκίνηση

# Closes an ended Shell's tab.
terminals-close = Κλείσιμο

# A run script this Machine isn't offered.
terminals-not-available-here = Δεν είναι διαθέσιμο σε αυτό το μηχάνημα

# Above a Shell that came back after a daemon restart: the history above the
# line is from before the restart.
terminals-restored = Επαναφέρθηκε από πριν την επανεκκίνηση

# What the masked field holds before the user types.
terminals-password = Κωδικός πρόσβασης

# Sends the password.
terminals-send = Αποστολή

# The prompt was gone when the answer arrived: nothing was sent.
terminals-prompt-closed = Το ερώτημα έκλεισε πριν φτάσει η απάντηση.

# The answer never reached Ensemblr's daemon.
terminals-prompt-unsent = Το Ensemblr δεν μπόρεσε να στείλει τον κωδικό πρόσβασης.

# The bar's menu of run scripts.
terminals-run-scripts = Σενάρια εκτέλεσης

# The run scripts menu's last item: the Repository's Scripts pane.
terminals-configure = Ρύθμιση

# The menu item for the new terminal command.
terminals-label-new-terminal = Νέο τερματικό

# The menu item for the close terminal command.
terminals-label-close-terminal = Κλείσιμο τερματικού

# The menu item for the next terminal command.
terminals-label-next-terminal = Επόμενο τερματικό

# The menu item for the previous terminal command.
terminals-label-previous-terminal = Προηγούμενο τερματικό

# The menu item for the run or stop default script command.
terminals-label-run-or-stop-default-script = Εκτέλεση ή διακοπή προεπιλεγμένου σεναρίου

# The menu item for the restart run script command.
terminals-label-restart-run-script = Επανεκκίνηση σεναρίου εκτέλεσης

# The menu item for the stop run script command.
terminals-label-stop-run-script = Διακοπή σεναρίου εκτέλεσης

# The menu item for the run setup script command.
terminals-label-run-setup-script = Εκτέλεση σεναρίου εγκατάστασης

# The menu item for the attach selection to chat command.
terminals-label-attach-selection-to-chat = Επισύναψη επιλογής στη συνομιλία

# The menu item for the terminal copy command.
terminals-label-terminal-copy = Αντιγραφή

# The menu item for the terminal paste command.
terminals-label-terminal-paste = Επικόλληση

# Why a terminal command is disabled: no dock.
terminals-reason-no-dock = Λειτουργεί στο Dock ενός χώρου εργασίας.

# Why a terminal command is disabled: no terminal.
terminals-reason-no-terminal = Λειτουργεί σε καρτέλα τερματικού.

# Why a terminal command is disabled: no run scripts.
terminals-reason-no-run-scripts = Αυτός ο χώρος εργασίας δεν έχει σενάριο εκτέλεσης για αυτό το μηχάνημα.

# Why a terminal command is disabled: nothing runs.
terminals-reason-nothing-runs = Κανένα σενάριο εκτέλεσης δεν εκτελείται.

# Why a terminal command is disabled: no setup script.
terminals-reason-no-setup-script = Αυτός ο χώρος εργασίας δεν έχει σενάριο εγκατάστασης.

# Why a terminal command is disabled: setup runs.
terminals-reason-setup-runs = Η εγκατάσταση εκτελείται.

# A toast: the terminal the request named has closed.
terminals-failure-unknown-terminal = Αυτό το τερματικό έχει κλείσει.

# A toast: a script of that kind already runs in the Workspace.
terminals-failure-conflict = Ένα σενάριο αυτού του είδους εκτελείται ήδη σε αυτόν τον χώρο εργασίας.

# A toast: the Workspace has no Setup script.
terminals-failure-no-setup-script = Αυτός ο χώρος εργασίας δεν έχει σενάριο εγκατάστασης.

# A toast: the Workspace has no Run scripts.
terminals-failure-no-run-scripts = Αυτός ο χώρος εργασίας δεν έχει σενάρια εκτέλεσης.

# A toast: no Run script has that name. $script is the script's name as the dock shows it.
terminals-failure-unknown-run-script = Δεν υπάρχει σενάριο εκτέλεσης με όνομα { $script }.

# A toast: a Run script isn't offered on this computer. $script is its name as the dock shows it.
terminals-failure-not-available-locally = Το { $script } δεν είναι διαθέσιμο σε αυτό το μηχάνημα.

# A toast: the user typed into a script's output pane.
terminals-failure-read-only = Η έξοδος ενός σεναρίου δεν δέχεται πληκτρολόγηση. Σταματήστε το σενάριο και εκτελέστε το ξανά για να αλλάξετε τι κάνει.

# A toast: the terminal's program has ended.
terminals-failure-exited = Το πρόγραμμα του τερματικού έχει τερματίσει.

# A toast: the terminal can't take the request right now.
terminals-failure-busy = Το τερματικό είναι απασχολημένο. Δοκιμάστε ξανά σε λίγο.

# A toast: a paste was over the limit and none of it was sent. $megabytes is the limit in whole megabytes.
terminals-too-large = Αυτή η επικόλληση ξεπερνά τα { $megabytes } MB, οπότε δεν στάλθηκε τίποτα.

# Why a terminal's process didn't start: no shell was found.
terminals-spawn-shell-missing = Το τερματικό δεν μπόρεσε να ξεκινήσει: δεν βρέθηκε shell.

# Why a terminal's process didn't start: the system refused a pseudo-terminal.
terminals-spawn-pty-unavailable = Το τερματικό δεν μπόρεσε να ξεκινήσει: το σύστημα δεν άνοιξε ψευδοτερματικό για αυτό.

# Why a terminal's process didn't start: the program couldn't be launched.
terminals-spawn-exec-failed = Το τερματικό δεν μπόρεσε να ξεκινήσει το πρόγραμμά του.

# A dock tab's name followed by the Child worktree its Shell runs in. $tab is the tab's name, $worktree the worktree's name.
terminals-tab-in = { $tab } · { $worktree }

# A Shell tab's name from the second one on. $terminal is the word for a terminal, $number the tab number.
terminals-shell-tab = { $terminal } { $number }

# A terminal's state in a script pane's header and a tab's tooltip: running.
terminals-state-running = Σε εκτέλεση

# A terminal's state: the script finished with code 0.
terminals-state-finished = Ολοκληρώθηκε

# A terminal's state: stopped by a signal. $signal is the signal number.
terminals-state-signal = Διακόπηκε από το σήμα { $signal }

# A terminal's state: exited with a non-zero code. $code is the exit code.
terminals-state-code = Τερμάτισε με κωδικό { $code }

# A terminal's state: ended with no code.
terminals-state-ended = Τερματίστηκε

# What the Run pane says while its script isn't running. $script is the script's name as the dock shows it.
terminals-not-running = Το { $script } δεν εκτελείται.

# Why a run script can't be picked in the run menu: this computer isn't offered it.
terminals-run-unavailable-here = Όχι σε αυτό το μηχάνημα

# Why a run script can't be picked in the run menu: another script runs. $script is the running script.
terminals-run-stop-first = Σταματήστε πρώτα το { $script }

# A button that opens the address a run script listens on. $port is the port number.
terminals-open-port = Άνοιγμα :{ $port }

# The bar's run button while a script runs. $script is the script's name.
terminals-stop-script = Διακοπή του { $script }

# The bar's run button's tooltip: what a click runs. $script is the script's name.
terminals-run-script = Εκτέλεση του { $script }

# The dock's toggle while the dock is open.
terminals-toggle-hide = Απόκρυψη του Dock

# The dock's toggle while the dock is closed.
terminals-toggle-show = Εμφάνιση του Dock
