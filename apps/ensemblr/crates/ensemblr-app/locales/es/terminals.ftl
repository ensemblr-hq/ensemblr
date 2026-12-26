## Every word the dock and the terminals show (phase 9): the commands'.

# What a terminal's selection is called in the composer's tray.
terminals-selection = Selección de terminal

terminals-nothing-selected = Selecciona texto en la terminal para adjuntarlo.

# The Run menu's submenu, one item a run script.
terminals-run-menu = Ejecutar

# A script waits at a password prompt.
terminals-waiting-for-password = Esperando una contraseña

# The setup script hasn't run.
terminals-setup-not-run = Aún sin ejecutar

# What the Setup pane says before its script has run here.
terminals-setup-not-run-body = El script de configuración aún no se ha ejecutado en este espacio de trabajo.

# No setup script is set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-setup-script = Sin script de configuración en

# No run scripts are set: this, then [`SETTINGS_FILE`] in the code face.
terminals-no-run-scripts = Sin scripts de ejecución en

# Where a Repository's scripts are set.
# Same as English.
terminals-settings-file = {"."}ensemblr/settings.toml

# The Setup pane's header names its script.
terminals-setup-name = Script de configuración

# The action an empty Setup or Run pane offers (phase 15's Settings).
terminals-set-up-scripts = Configurar scripts

# Runs the setup script.
terminals-run-setup = Ejecutar script de configuración

# Stops a script.
terminals-stop = Detener

# Stops a script and runs it again; starts a fresh Shell in place of one that
# ended.
terminals-restart = Reiniciar

# Closes an ended Shell's tab.
terminals-close = Cerrar

# A run script this Machine isn't offered.
terminals-not-available-here = No disponible en este equipo

# Above a Shell that came back after a daemon restart: the history above the
# line is from before the restart.
terminals-restored = Restaurado del estado anterior al reinicio

# What the masked field holds before the user types.
terminals-password = Contraseña

# Sends the password.
terminals-send = Enviar

# The prompt was gone when the answer arrived: nothing was sent.
terminals-prompt-closed = La solicitud se cerró antes de que llegara la respuesta.

# The answer never reached Ensemblr's daemon.
terminals-prompt-unsent = Ensemblr no pudo enviar la contraseña.

# The bar's menu of run scripts.
terminals-run-scripts = Scripts de ejecución

# The run scripts menu's last item: the Repository's Scripts pane.
terminals-configure = Configurar

# The menu item for the new terminal command.
terminals-label-new-terminal = Nueva terminal

# The menu item for the close terminal command.
terminals-label-close-terminal = Cerrar terminal

# The menu item for the next terminal command.
terminals-label-next-terminal = Siguiente terminal

# The menu item for the previous terminal command.
terminals-label-previous-terminal = Terminal anterior

# The menu item for the run or stop default script command.
terminals-label-run-or-stop-default-script = Ejecutar o detener el script predeterminado

# The menu item for the restart run script command.
terminals-label-restart-run-script = Reiniciar script de ejecución

# The menu item for the stop run script command.
terminals-label-stop-run-script = Detener script de ejecución

# The menu item for the run setup script command.
terminals-label-run-setup-script = Ejecutar script de configuración

# The menu item for the attach selection to chat command.
terminals-label-attach-selection-to-chat = Adjuntar selección al chat

# The menu item for the terminal copy command.
terminals-label-terminal-copy = Copiar

# The menu item for the terminal paste command.
terminals-label-terminal-paste = Pegar

# Why a terminal command is disabled: no dock.
terminals-reason-no-dock = Disponible en el panel inferior de un espacio de trabajo.

# Why a terminal command is disabled: no terminal.
terminals-reason-no-terminal = Disponible en una pestaña de terminal.

# Why a terminal command is disabled: no run scripts.
terminals-reason-no-run-scripts = Este espacio de trabajo no tiene un script de ejecución para este equipo.

# Why a terminal command is disabled: nothing runs.
terminals-reason-nothing-runs = No hay scripts de ejecución en curso.

# Why a terminal command is disabled: no setup script.
terminals-reason-no-setup-script = Este espacio de trabajo no tiene un script de configuración.

# Why a terminal command is disabled: setup runs.
terminals-reason-setup-runs = Se está ejecutando el script de configuración.

# A toast: the terminal the request named has closed.
terminals-failure-unknown-terminal = Esa terminal se cerró.

# A toast: a script of that kind already runs in the Workspace.
terminals-failure-conflict = Ya hay un script de ese tipo en ejecución en este espacio de trabajo.

# A toast: the Workspace has no Setup script.
terminals-failure-no-setup-script = Este espacio de trabajo no tiene un script de configuración.

# A toast: the Workspace has no Run scripts.
terminals-failure-no-run-scripts = Este espacio de trabajo no tiene scripts de ejecución.

# A toast: no Run script has that name. $script is the script's name as the dock shows it.
terminals-failure-unknown-run-script = No hay ningún script de ejecución llamado { $script }.

# A toast: a Run script isn't offered on this computer. $script is its name as the dock shows it.
terminals-failure-not-available-locally = { $script } no está disponible en este equipo.

# A toast: the user typed into a script's output pane.
terminals-failure-read-only = La salida del script es de solo lectura. Detén el script y vuelve a ejecutarlo para cambiar lo que hace.

# A toast: the terminal's program has ended.
terminals-failure-exited = El programa de la terminal terminó.

# A toast: the terminal can't take the request right now.
terminals-failure-busy = La terminal está ocupada. Vuelve a intentarlo en un momento.

# A toast: a paste was over the limit and none of it was sent. $megabytes is the limit in whole megabytes.
terminals-too-large = El texto pegado supera los { $megabytes } MB, así que no se envió nada.

# Why a terminal's process didn't start: no shell was found.
terminals-spawn-shell-missing = La terminal no pudo iniciarse porque no se encontró un shell.

# Why a terminal's process didn't start: the system refused a pseudo-terminal.
terminals-spawn-pty-unavailable = La terminal no pudo iniciarse porque el sistema no pudo abrir una pseudoterminal.

# Why a terminal's process didn't start: the program couldn't be launched.
terminals-spawn-exec-failed = La terminal no pudo iniciar su programa.

# A dock tab's name followed by the Child worktree its Shell runs in. $tab is the tab's name, $worktree the worktree's name.
# Same as English.
terminals-tab-in = { $tab } · { $worktree }

# A Shell tab's name from the second one on. $terminal is the word for a terminal, $number the tab number.
# Same as English.
terminals-shell-tab = { $terminal } { $number }

# A terminal's state in a script pane's header and a tab's tooltip: running.
terminals-state-running = En ejecución

# A terminal's state: the script finished with code 0.
terminals-state-finished = Finalizado

# A terminal's state: stopped by a signal. $signal is the signal number.
terminals-state-signal = Detenido por la señal { $signal }

# A terminal's state: exited with a non-zero code. $code is the exit code.
terminals-state-code = Terminó con el código { $code }

# A terminal's state: ended with no code.
terminals-state-ended = Terminado

# What the Run pane says while its script isn't running. $script is the script's name as the dock shows it.
terminals-not-running = { $script } no está en ejecución.

# Why a run script can't be picked in the run menu: this computer isn't offered it.
terminals-run-unavailable-here = No disponible en este equipo

# Why a run script can't be picked in the run menu: another script runs. $script is the running script.
terminals-run-stop-first = Detén primero { $script }

# A button that opens the address a run script listens on. $port is the port number.
terminals-open-port = Abrir :{ $port }

# The bar's run button while a script runs. $script is the script's name.
terminals-stop-script = Detener { $script }

# The bar's run button's tooltip: what a click runs. $script is the script's name.
terminals-run-script = Ejecutar { $script }

# The dock's toggle while the dock is open.
terminals-toggle-hide = Ocultar panel inferior

# The dock's toggle while the dock is closed.
terminals-toggle-show = Mostrar panel inferior
