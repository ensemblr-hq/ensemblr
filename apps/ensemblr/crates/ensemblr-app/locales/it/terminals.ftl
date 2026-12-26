## Every word the dock and the terminals show (phase 9): the commands'.

# What a terminal's selection is called in the composer's tray.
terminals-selection = Selezione del terminale

terminals-nothing-selected = Seleziona il testo nel terminale per allegarlo.

# The Run menu's submenu, one item a run script.
terminals-run-menu = Esegui

# A script waits at a password prompt.
terminals-waiting-for-password = In attesa della password

# The setup script hasn't run.
terminals-setup-not-run = Non ancora eseguito

# What the Setup pane says before its script has run here.
terminals-setup-not-run-body = Lo script di configurazione non è ancora stato eseguito in questo spazio di lavoro.

# No setup script is set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-setup-script = Nessuno script di configurazione in

# No run scripts are set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-run-scripts = Nessuno script di esecuzione in

# Where a Repository's scripts are set.
# Same as English.
terminals-settings-file = {"."}ensemblr/settings.toml

# The Setup pane's header names its script.
terminals-setup-name = Script di configurazione

# The action an empty Setup or Run pane offers (phase 15's Settings).
terminals-set-up-scripts = Configura gli script

# Runs the setup script.
terminals-run-setup = Esegui script di configurazione

# Stops a script.
terminals-stop = Ferma

# Stops a script and runs it again; starts a fresh Shell in place of one that
# ended.
terminals-restart = Riavvia

# Closes an ended Shell's tab.
terminals-close = Chiudi

# A run script this Machine isn't offered.
terminals-not-available-here = Non disponibile su questa macchina

# Above a Shell that came back after a daemon restart: the history above the
# line is from before the restart.
terminals-restored = Cronologia precedente al riavvio

# What the masked field holds before the user types.
# Same as English.
terminals-password = Password

# Sends the password.
terminals-send = Invia

# The prompt was gone when the answer arrived: nothing was sent.
terminals-prompt-closed = La richiesta si è chiusa prima che arrivasse la risposta.

# The answer never reached Ensemblr's daemon.
terminals-prompt-unsent = Ensemblr non è riuscito a inviare la password.

# The bar's menu of run scripts.
terminals-run-scripts = Script di esecuzione

# The run scripts menu's last item: the Repository's Scripts pane.
terminals-configure = Configura

# The menu item for the new terminal command.
terminals-label-new-terminal = Nuovo terminale

# The menu item for the close terminal command.
terminals-label-close-terminal = Chiudi terminale

# The menu item for the next terminal command.
terminals-label-next-terminal = Terminale successivo

# The menu item for the previous terminal command.
terminals-label-previous-terminal = Terminale precedente

# The menu item for the run or stop default script command.
terminals-label-run-or-stop-default-script = Esegui o ferma lo script predefinito

# The menu item for the restart run script command.
terminals-label-restart-run-script = Riavvia script di esecuzione

# The menu item for the stop run script command.
terminals-label-stop-run-script = Ferma script di esecuzione

# The menu item for the run setup script command.
terminals-label-run-setup-script = Esegui script di configurazione

# The menu item for the attach selection to chat command.
terminals-label-attach-selection-to-chat = Allega la selezione alla chat

# The menu item for the terminal copy command.
terminals-label-terminal-copy = Copia

# The menu item for the terminal paste command.
terminals-label-terminal-paste = Incolla

# Why a terminal command is disabled: no dock.
terminals-reason-no-dock = Disponibile nel dock di uno spazio di lavoro.

# Why a terminal command is disabled: no terminal.
terminals-reason-no-terminal = Disponibile in una scheda del terminale.

# Why a terminal command is disabled: no run scripts.
terminals-reason-no-run-scripts = Questo spazio di lavoro non ha script di esecuzione per questa macchina.

# Why a terminal command is disabled: nothing runs.
terminals-reason-nothing-runs = Nessuno script di esecuzione è attivo.

# Why a terminal command is disabled: no setup script.
terminals-reason-no-setup-script = Questo spazio di lavoro non ha uno script di configurazione.

# Why a terminal command is disabled: setup runs.
terminals-reason-setup-runs = Lo script di configurazione è in esecuzione.

# A toast: the terminal the request named has closed.
terminals-failure-unknown-terminal = Il terminale si è chiuso.

# A toast: a script of that kind already runs in the Workspace.
terminals-failure-conflict = Uno script di questo tipo è già in esecuzione in questo spazio di lavoro.

# A toast: the Workspace has no Setup script.
terminals-failure-no-setup-script = Questo spazio di lavoro non ha uno script di configurazione.

# A toast: the Workspace has no Run scripts.
terminals-failure-no-run-scripts = Questo spazio di lavoro non ha script di esecuzione.

# A toast: no Run script has that name. $script is the script's name as the dock shows it.
terminals-failure-unknown-run-script = Non esiste uno script di esecuzione chiamato { $script }.

# A toast: a Run script isn't offered on this computer. $script is its name as the dock shows it.
terminals-failure-not-available-locally = { $script } non è disponibile su questa macchina.

# A toast: the user typed into a script's output pane.
terminals-failure-read-only = L’output di uno script non accetta input da tastiera. Ferma lo script ed eseguilo di nuovo per cambiare ciò che fa.

# A toast: the terminal's program has ended.
terminals-failure-exited = Il programma del terminale è terminato.

# A toast: the terminal can't take the request right now.
terminals-failure-busy = Il terminale è occupato. Riprova tra poco.

# A toast: a paste was over the limit and none of it was sent. $megabytes is the limit in whole megabytes.
terminals-too-large = Il testo incollato supera { $megabytes } MB, quindi non è stato inviato nulla.

# Why a terminal's process didn't start: no shell was found.
terminals-spawn-shell-missing = Impossibile avviare il terminale: nessuna shell trovata.

# Why a terminal's process didn't start: the system refused a pseudo-terminal.
terminals-spawn-pty-unavailable = Impossibile avviare il terminale: il sistema si è rifiutato di aprirne uno.

# Why a terminal's process didn't start: the program couldn't be launched.
terminals-spawn-exec-failed = Il terminale non è riuscito ad avviare il suo programma.

# A dock tab's name followed by the Child worktree its Shell runs in. $tab is the tab's name, $worktree the worktree's name.
# Same as English.
terminals-tab-in = { $tab } · { $worktree }

# A Shell tab's name from the second one on. $terminal is the word for a terminal, $number the tab number.
# Same as English.
terminals-shell-tab = { $terminal } { $number }

# A terminal's state in a script pane's header and a tab's tooltip: running.
terminals-state-running = In esecuzione

# A terminal's state: the script finished with code 0.
terminals-state-finished = Completato

# A terminal's state: stopped by a signal. $signal is the signal number.
terminals-state-signal = Interrotto dal segnale { $signal }

# A terminal's state: exited with a non-zero code. $code is the exit code.
terminals-state-code = Terminato con codice { $code }

# A terminal's state: ended with no code.
terminals-state-ended = Terminato

# What the Run pane says while its script isn't running. $script is the script's name as the dock shows it.
terminals-not-running = { $script } non è in esecuzione.

# Why a run script can't be picked in the run menu: this computer isn't offered it.
terminals-run-unavailable-here = Non su questa macchina

# Why a run script can't be picked in the run menu: another script runs. $script is the running script.
terminals-run-stop-first = Ferma prima { $script }

# A button that opens the address a run script listens on. $port is the port number.
terminals-open-port = Apri :{ $port }

# The bar's run button while a script runs. $script is the script's name.
terminals-stop-script = Ferma { $script }

# The bar's run button's tooltip: what a click runs. $script is the script's name.
terminals-run-script = Esegui { $script }

# The dock's toggle while the dock is open.
terminals-toggle-hide = Nascondi il dock

# The dock's toggle while the dock is closed.
terminals-toggle-show = Mostra il dock
