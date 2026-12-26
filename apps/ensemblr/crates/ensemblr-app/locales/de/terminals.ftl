## Every word the dock and the terminals show (phase 9): the commands'.

# What a terminal's selection is called in the composer's tray.
terminals-selection = Terminal-Auswahl

terminals-nothing-selected = Markieren Sie Text im Terminal, um ihn anzuhängen.

# The Run menu's submenu, one item a run script.
terminals-run-menu = Ausführen

# A script waits at a password prompt.
terminals-waiting-for-password = Wartet auf ein Passwort

# The setup script hasn't run.
terminals-setup-not-run = Noch nie ausgeführt

# What the Setup pane says before its script has run here.
terminals-setup-not-run-body = Das Setup lief in diesem Workspace noch nicht.

# No setup script is set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-setup-script = Kein Setup-Skript in

# No run scripts are set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-run-scripts = Keine Run-Skripte in

# Where a Repository's scripts are set.
# Same as English.
terminals-settings-file = {"."}ensemblr/settings.toml

# The Setup pane's header names its script.
terminals-setup-name = Setup-Skript

# The action an empty Setup or Run pane offers (phase 15's Settings).
terminals-set-up-scripts = Skripte einrichten

# Runs the setup script.
terminals-run-setup = Setup-Skript ausführen

# Stops a script.
terminals-stop = Stoppen

# Stops a script and runs it again; starts a fresh Shell in place of one that
# ended.
terminals-restart = Neustart

# Closes an ended Shell's tab.
terminals-close = Schließen

# A run script this Machine isn't offered.
terminals-not-available-here = Auf diesem Rechner nicht verfügbar

# Above a Shell that came back after a daemon restart: the history above the
# line is from before the restart.
terminals-restored = Stand vor dem Neustart wiederhergestellt

# What the masked field holds before the user types.
terminals-password = Passwort

# Sends the password.
terminals-send = Senden

# The prompt was gone when the answer arrived: nothing was sent.
terminals-prompt-closed = Die Abfrage wurde geschlossen, bevor die Antwort ankam.

# The answer never reached Ensemblr's daemon.
terminals-prompt-unsent = Ensemblr konnte das Passwort nicht senden.

# The bar's menu of run scripts.
terminals-run-scripts = Run-Skripte

# The run scripts menu's last item: the Repository's Scripts pane.
terminals-configure = Konfigurieren

# The menu item for the new terminal command.
terminals-label-new-terminal = Neues Terminal

# The menu item for the close terminal command.
terminals-label-close-terminal = Terminal schließen

# The menu item for the next terminal command.
terminals-label-next-terminal = Nächstes Terminal

# The menu item for the previous terminal command.
terminals-label-previous-terminal = Vorheriges Terminal

# The menu item for the run or stop default script command.
terminals-label-run-or-stop-default-script = Standardskript ausführen oder stoppen

# The menu item for the restart run script command.
terminals-label-restart-run-script = Run-Skript neu starten

# The menu item for the stop run script command.
terminals-label-stop-run-script = Run-Skript stoppen

# The menu item for the run setup script command.
terminals-label-run-setup-script = Setup-Skript ausführen

# The menu item for the attach selection to chat command.
terminals-label-attach-selection-to-chat = Auswahl an Chat anhängen

# The menu item for the terminal copy command.
terminals-label-terminal-copy = Kopieren

# The menu item for the terminal paste command.
terminals-label-terminal-paste = Einfügen

# Why a terminal command is disabled: no dock.
terminals-reason-no-dock = Funktioniert im Dock eines Workspace.

# Why a terminal command is disabled: no terminal.
terminals-reason-no-terminal = Funktioniert in einem Terminal-Tab.

# Why a terminal command is disabled: no run scripts.
terminals-reason-no-run-scripts = Dieser Workspace hat kein Run-Skript für diesen Rechner.

# Why a terminal command is disabled: nothing runs.
terminals-reason-nothing-runs = Kein Run-Skript läuft.

# Why a terminal command is disabled: no setup script.
terminals-reason-no-setup-script = Dieser Workspace hat kein Setup-Skript.

# Why a terminal command is disabled: setup runs.
terminals-reason-setup-runs = Das Setup läuft.

# A toast: the terminal the request named has closed.
terminals-failure-unknown-terminal = Dieses Terminal wurde geschlossen.

# A toast: a script of that kind already runs in the Workspace.
terminals-failure-conflict = Ein Skript dieser Art läuft in diesem Workspace bereits.

# A toast: the Workspace has no Setup script.
terminals-failure-no-setup-script = Dieser Workspace hat kein Setup-Skript.

# A toast: the Workspace has no Run scripts.
terminals-failure-no-run-scripts = Dieser Workspace hat keine Run-Skripte.

# A toast: no Run script has that name. $script is the script's name as the dock shows it.
terminals-failure-unknown-run-script = Es gibt kein Run-Skript namens { $script }.

# A toast: a Run script isn't offered on this computer. $script is its name as the dock shows it.
terminals-failure-not-available-locally = { $script } ist auf diesem Rechner nicht verfügbar.

# A toast: the user typed into a script's output pane.
terminals-failure-read-only = Die Ausgabe eines Skripts nimmt keine Eingaben an. Stoppen Sie das Skript und starten Sie es neu, um zu ändern, was es tut.

# A toast: the terminal's program has ended.
terminals-failure-exited = Das Programm des Terminals wurde beendet.

# A toast: the terminal can't take the request right now.
terminals-failure-busy = Das Terminal ist beschäftigt. Versuchen Sie es gleich erneut.

# A toast: a paste was over the limit and none of it was sent. $megabytes is the limit in whole megabytes.
terminals-too-large = Das Einfügen überschreitet { $megabytes } MB, daher wurde nichts gesendet.

# Why a terminal's process didn't start: no shell was found.
terminals-spawn-shell-missing = Das Terminal ließ sich nicht starten: Keine Shell gefunden.

# Why a terminal's process didn't start: the system refused a pseudo-terminal.
terminals-spawn-pty-unavailable = Das Terminal ließ sich nicht starten: Das System öffnete kein Terminal dafür.

# Why a terminal's process didn't start: the program couldn't be launched.
terminals-spawn-exec-failed = Das Terminal konnte sein Programm nicht starten.

# A dock tab's name followed by the Child worktree its Shell runs in. $tab is the tab's name, $worktree the worktree's name.
# Same as English.
terminals-tab-in = { $tab } · { $worktree }

# A Shell tab's name from the second one on. $terminal is the word for a terminal, $number the tab number.
# Same as English.
terminals-shell-tab = { $terminal } { $number }

# A terminal's state in a script pane's header and a tab's tooltip: running.
terminals-state-running = Läuft

# A terminal's state: the script finished with code 0.
terminals-state-finished = Beendet

# A terminal's state: stopped by a signal. $signal is the signal number.
terminals-state-signal = Durch Signal { $signal } gestoppt

# A terminal's state: exited with a non-zero code. $code is the exit code.
terminals-state-code = Mit Code { $code } beendet

# A terminal's state: ended with no code.
terminals-state-ended = Beendet

# What the Run pane says while its script isn't running. $script is the script's name as the dock shows it.
terminals-not-running = { $script } läuft nicht.

# Why a run script can't be picked in the run menu: this computer isn't offered it.
terminals-run-unavailable-here = Nicht auf diesem Rechner

# Why a run script can't be picked in the run menu: another script runs. $script is the running script.
terminals-run-stop-first = Zuerst { $script } stoppen

# A button that opens the address a run script listens on. $port is the port number.
terminals-open-port = :{ $port } öffnen

# The bar's run button while a script runs. $script is the script's name.
terminals-stop-script = { $script } stoppen

# The bar's run button's tooltip: what a click runs. $script is the script's name.
terminals-run-script = { $script } ausführen

# The dock's toggle while the dock is open.
terminals-toggle-hide = Dock ausblenden

# The dock's toggle while the dock is closed.
terminals-toggle-show = Dock einblenden
