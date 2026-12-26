## Every word the dock and the terminals show (phase 9): the commands'.

# What a terminal's selection is called in the composer's tray.
terminals-selection = Sélection du terminal

terminals-nothing-selected = Sélectionnez du texte dans le terminal pour le joindre.

# The Run menu's submenu, one item a run script.
terminals-run-menu = Exécuter

# A script waits at a password prompt.
terminals-waiting-for-password = En attente d'un mot de passe

# The setup script hasn't run.
terminals-setup-not-run = Pas encore exécuté

# What the Setup pane says before its script has run here.
terminals-setup-not-run-body = L'installation ne s'est pas exécutée dans cet espace de travail.

# No setup script is set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-setup-script = Aucun script d'installation dans

# No run scripts are set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-run-scripts = Aucun script d'exécution dans

# Where a Repository's scripts are set.
# Same as English.
terminals-settings-file = {"."}ensemblr/settings.toml

# The Setup pane's header names its script.
terminals-setup-name = Script d'installation

# The action an empty Setup or Run pane offers (phase 15's Settings).
terminals-set-up-scripts = Configurer les scripts

# Runs the setup script.
terminals-run-setup = Exécuter le script d'installation

# Stops a script.
terminals-stop = Arrêter

# Stops a script and runs it again; starts a fresh Shell in place of one that
# ended.
terminals-restart = Redémarrer

# Closes an ended Shell's tab.
terminals-close = Fermer

# A run script this Machine isn't offered.
terminals-not-available-here = Indisponible sur cette machine

# Above a Shell that came back after a daemon restart: the history above the
# line is from before the restart.
terminals-restored = Restauré d'avant le redémarrage

# What the masked field holds before the user types.
terminals-password = Mot de passe

# Sends the password.
terminals-send = Envoyer

# The prompt was gone when the answer arrived: nothing was sent.
terminals-prompt-closed = L'invite s'est fermée avant l'arrivée de la réponse.

# The answer never reached Ensemblr's daemon.
terminals-prompt-unsent = Ensemblr n'a pas pu envoyer le mot de passe.

# The bar's menu of run scripts.
terminals-run-scripts = Scripts d'exécution

# The run scripts menu's last item: the Repository's Scripts pane.
terminals-configure = Configurer

# The menu item for the new terminal command.
terminals-label-new-terminal = Nouveau terminal

# The menu item for the close terminal command.
terminals-label-close-terminal = Fermer le terminal

# The menu item for the next terminal command.
terminals-label-next-terminal = Terminal suivant

# The menu item for the previous terminal command.
terminals-label-previous-terminal = Terminal précédent

# The menu item for the run or stop default script command.
terminals-label-run-or-stop-default-script = Exécuter ou arrêter le script par défaut

# The menu item for the restart run script command.
terminals-label-restart-run-script = Redémarrer le script d'exécution

# The menu item for the stop run script command.
terminals-label-stop-run-script = Arrêter le script d'exécution

# The menu item for the run setup script command.
terminals-label-run-setup-script = Exécuter le script d'installation

# The menu item for the attach selection to chat command.
terminals-label-attach-selection-to-chat = Joindre la sélection à la discussion

# The menu item for the terminal copy command.
terminals-label-terminal-copy = Copier

# The menu item for the terminal paste command.
terminals-label-terminal-paste = Coller

# Why a terminal command is disabled: no dock.
terminals-reason-no-dock = Fonctionne dans le dock d'un espace de travail.

# Why a terminal command is disabled: no terminal.
terminals-reason-no-terminal = Fonctionne dans un onglet de terminal.

# Why a terminal command is disabled: no run scripts.
terminals-reason-no-run-scripts = Cet espace de travail n'a aucun script d'exécution pour cette machine.

# Why a terminal command is disabled: nothing runs.
terminals-reason-nothing-runs = Aucun script d'exécution n'est en cours.

# Why a terminal command is disabled: no setup script.
terminals-reason-no-setup-script = Cet espace de travail n'a aucun script d'installation.

# Why a terminal command is disabled: setup runs.
terminals-reason-setup-runs = L'installation est en cours.

# A toast: the terminal the request named has closed.
terminals-failure-unknown-terminal = Ce terminal est fermé.

# A toast: a script of that kind already runs in the Workspace.
terminals-failure-conflict = Un script de ce type s'exécute déjà dans cet espace de travail.

# A toast: the Workspace has no Setup script.
terminals-failure-no-setup-script = Cet espace de travail n'a aucun script d'installation.

# A toast: the Workspace has no Run scripts.
terminals-failure-no-run-scripts = Cet espace de travail n'a aucun script d'exécution.

# A toast: no Run script has that name. $script is the script's name as the dock shows it.
terminals-failure-unknown-run-script = Aucun script d'exécution ne s'appelle { $script }.

# A toast: a Run script isn't offered on this computer. $script is its name as the dock shows it.
terminals-failure-not-available-locally = { $script } n'est pas disponible sur cette machine.

# A toast: the user typed into a script's output pane.
terminals-failure-read-only = La sortie d'un script n'accepte pas de saisie. Arrêtez le script et relancez-le pour changer ce qu'il fait.

# A toast: the terminal's program has ended.
terminals-failure-exited = Le programme du terminal s'est terminé.

# A toast: the terminal can't take the request right now.
terminals-failure-busy = Le terminal est occupé. Réessayez dans un instant.

# A toast: a paste was over the limit and none of it was sent. $megabytes is the limit in whole megabytes.
terminals-too-large = Ce collage dépasse { $megabytes } Mo : rien n'a été envoyé.

# Why a terminal's process didn't start: no shell was found.
terminals-spawn-shell-missing = Le terminal n'a pas pu démarrer : aucun shell trouvé.

# Why a terminal's process didn't start: the system refused a pseudo-terminal.
terminals-spawn-pty-unavailable = Le terminal n'a pas pu démarrer : le système n'a pas voulu ouvrir de terminal pour lui.

# Why a terminal's process didn't start: the program couldn't be launched.
terminals-spawn-exec-failed = Le terminal n'a pas pu lancer son programme.

# A dock tab's name followed by the Child worktree its Shell runs in. $tab is the tab's name, $worktree the worktree's name.
# Same as English.
terminals-tab-in = { $tab } · { $worktree }

# A Shell tab's name from the second one on. $terminal is the word for a terminal, $number the tab number.
# Same as English.
terminals-shell-tab = { $terminal } { $number }

# A terminal's state in a script pane's header and a tab's tooltip: running.
terminals-state-running = En cours

# A terminal's state: the script finished with code 0.
terminals-state-finished = Terminé

# A terminal's state: stopped by a signal. $signal is the signal number.
terminals-state-signal = Arrêté par le signal { $signal }

# A terminal's state: exited with a non-zero code. $code is the exit code.
terminals-state-code = Terminé avec le code { $code }

# A terminal's state: ended with no code.
terminals-state-ended = Terminé

# What the Run pane says while its script isn't running. $script is the script's name as the dock shows it.
terminals-not-running = { $script } ne tourne pas.

# Why a run script can't be picked in the run menu: this computer isn't offered it.
terminals-run-unavailable-here = Pas sur cette machine

# Why a run script can't be picked in the run menu: another script runs. $script is the running script.
terminals-run-stop-first = Arrêtez d'abord { $script }

# A button that opens the address a run script listens on. $port is the port number.
terminals-open-port = Ouvrir :{ $port }

# The bar's run button while a script runs. $script is the script's name.
terminals-stop-script = Arrêter { $script }

# The bar's run button's tooltip: what a click runs. $script is the script's name.
terminals-run-script = Exécuter { $script }

# The dock's toggle while the dock is open.
terminals-toggle-hide = Masquer le dock

# The dock's toggle while the dock is closed.
terminals-toggle-show = Afficher le dock
