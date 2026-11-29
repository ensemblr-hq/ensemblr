## Environments: Settings' pane, the Add dialog, ssh's questions, the version-mismatch screens and the sidebar's section.

# The line under the pane's title.
environments-pane-line = Los equipos en los que trabaja Ensemblr. Cada uno ejecuta su propia copia de Ensemblr.
# The own Environment, on a Mac.
environments-this-machine-mac = Este Mac
# The own Environment, on Linux.
environments-this-machine-other = Este equipo
# The section holding the list.
environments-list-title = Tus equipos
# The pane's add button.
environments-add = Agregar entorno…
# Its tooltip.
environments-add-tip = Conectar con otro equipo por SSH
# What the own Environment's route says.
environments-route-own = En este equipo
# A fact value when nothing is known yet.
environments-unknown = Aún se desconoce
# The row's Reconnect button, an icon: its tooltip.
environments-reconnect = Volver a conectar
# The row's ⋯ button: its tooltip.
environments-more = Más acciones
# The ⋯ menu: show the log.
environments-show-log = Mostrar registro
# Hide it.
environments-hide-log = Ocultar registro
# Edit the entry.
environments-edit = Editar…
# Remove the entry.
environments-remove = Quitar…
# Nothing in the log yet.
environments-log-empty = Nada que mostrar. Ensemblr aún no ha enviado información desde ese equipo.
# The empty list, under the own row.
environments-none-added = Aún no hay otros equipos. Agrega uno para ejecutar agentes allí y trabajar desde aquí.
# What it explains.
environments-remove-body = Ensemblr dejará de conectarse a este equipo. No cambia nada en él: sus espacios de trabajo y sesiones siguen allí, y puedes volver a agregarlo.
# Its button.
environments-remove-ok = Quitar
# The Cancel button.
environments-cancel = Cancelar
# How an Environment stands, as the chip says.
environments-state-ready = Conectado
# Connecting.
environments-state-connecting = Conectando
# Can't be reached.
environments-state-unreachable = No se puede conectar
# Needs an update.
environments-state-update = Requiere una actualización
# Its title.
environments-add-title = Agregar entorno
# Its title while editing.
environments-edit-title = Editar entorno
# What it is.
environments-add-body = Ensemblr usa tu configuración de SSH para iniciar sesión. Puedes usar cualquier host de ~/.ssh/config. Ensemblr debe estar instalado en ese equipo.
# Field label.
# Same as English.
environments-field-host = Host
# Its placeholder.
environments-field-host-placeholder = build-box o build.example.com
# Field label.
environments-field-user = Usuario
# Field label.
environments-field-port = Puerto
# Placeholder.
environments-field-optional = Opcional
# Field label.
environments-field-key = Archivo de clave
# The key file's picker.
environments-key-choose = Elegir
# No key file.
environments-key-none = Usar la clave predeterminada o el agente SSH
# The Advanced disclosure.
environments-advanced = Avanzado
# The remote command.
environments-field-command = Comando remoto
# Its note.
environments-field-command-note = Déjalo vacío para localizar Ensemblr automáticamente en ese equipo.
# The connect button.
environments-connect = Conectar
# While dialing.
environments-connecting = Conectando…
# After a successful connection: the save button.
environments-save = Agregar
# Save after editing.
environments-save-edit = Guardar
# Try again after a failure.
environments-try-again = Reintentar
# The failure's title.
environments-failed = No se pudo conectar
# What a form problem says.
environments-problem-host = Escribe un nombre de host o una dirección.
# A host that ssh would read as an option.
environments-problem-host-dash = El nombre del host no puede empezar por un guion.
# A bad port.
environments-problem-port = El puerto debe ser un número del 1 al 65535.
# A user that ssh would read as an option.
environments-problem-user = El nombre de usuario no puede empezar por un guion.
# Their note.
environments-secret-note = Ensemblr pasa el dato a ssh y solo lo guarda si se lo indicas. Ensemblr no lo envía al otro equipo.
# The remember switch.
environments-remember = Guardar en el llavero
# The field's placeholder.
environments-secret-placeholder = Contraseña
# The passphrase's.
environments-passphrase-placeholder = Frase de contraseña
# Submit.
environments-submit = Continuar
# A new host's title.
environments-host-key-title = ¿Confiar en este equipo?
# What it says above ssh's text.
environments-host-key-body = Es la primera vez que te conectas a este equipo. Comprueba que la huella de la clave sea la esperada.
# Its button.
environments-host-key-ok = Conectar
# Other questions.
environments-other-title = Solicitud de ssh
# Their field.
environments-other-placeholder = Respuesta
# The mismatch screen's title.
environments-mismatch-title = Las versiones no coinciden
# Its action.
environments-mismatch-retry = Volver a comprobar
# The switcher's tooltip; its label is the Environment's name.
environments-switch-tip = Elige el equipo cuya configuración quieres ver
# A greyed switcher entry's tip.
environments-switch-offline = Sin conexión
# The Copy button's tooltip, beside the switcher.
environments-copy-tip = Copiar esta configuración a otro equipo
# The tooltip of a control that picks a file or folder on this computer,
# off while Settings edits another.
environments-pick-elsewhere = Escribe la ruta tal como aparece en ese equipo. El selector solo explora este.
# The Environments section of the sidebar.
environments-section = Entornos
# A greyed row's line.
environments-cant-reach = No se puede conectar
# Its click.
environments-retry-now = Reintentar ahora

## Sentences with names and counts.

# The row's Details disclosure, first part: the version, as in "Version 0.3.0 · 4 addresses · What ssh said". `$version` is the Environment's version.
environments-details-version = Versión { $version }
# The row's Details disclosure, last part: a link to what ssh printed.
environments-details-said = Salida de ssh
# How many network addresses a Machine has, as in "1 address", "4 addresses".
environments-addresses = { $count ->
    [one] { $count } dirección
   *[other] { $count } direcciones
}
# What the Remove dialog asks. `$name` is the Environment's name.
environments-remove-title = ¿Quitar { $name }?
# The Duplicate state's chip. `$of` is the name of the Environment it repeats.
environments-state-duplicate = Mismo entorno que { $of }
# The line after a good connection: what answered. `$machine` is its name, `$version` Ensemblr's version there.
environments-connected-line = Conectado a { $machine }, que ejecuta Ensemblr { $version }.
# A password prompt's title. `$host` is the computer asking.
environments-password-title = Contraseña de { $host }
# A passphrase prompt's title. `$file` is the key file.
environments-passphrase-title = Frase de contraseña de { $file }

## The version-mismatch message, naming the older side.

# The other computer runs the older Ensemblr. `$machine` is its name.
environments-mismatch-environment = { $machine } tiene una versión anterior de Ensemblr. Actualízala en ese equipo.
# This app is the older side. `$machine` is the other computer's name.
environments-mismatch-app = Esta aplicación es anterior a la versión de Ensemblr de { $machine }. Actualiza esta aplicación.
# The other side said nothing about its version. `$machine` is its name.
environments-mismatch-unknown = { $machine } tiene otra versión de Ensemblr. Actualiza la más antigua.

## What a failed dial says, in words; ssh's own text goes under it verbatim.

# The other computer's Ensemblr is older than this app. `$machine` is its name.
environments-dial-no-pipe = La versión de Ensemblr en { $machine } es anterior a esta aplicación. Actualiza Ensemblr en ese equipo.
# The two sides are on different release channels. `$theirs` and `$ours` are channel names.
environments-dial-channel = { $machine } usa el canal { $theirs } de Ensemblr y esta aplicación usa { $ours }. Cada canal solo se conecta a entornos de su mismo canal.
# ssh could not reach the computer. `$machine` is its name.
environments-dial-ssh = ssh no pudo conectarse a { $machine }.
# Ensemblr would not start on the computer. `$machine` is its name.
environments-dial-pipe = Ensemblr no pudo iniciarse en { $machine }.
# Nothing listens on the computer's socket. `$machine` is its name.
environments-dial-socket = No hay respuesta de { $machine }.

## Settings' header and panes.

# In place of a pane while another Environment's settings are on their way. `$machine` is its name.
environments-reading = Leyendo la configuración de { $machine }…
# In place of a pane while that Environment can't be reached. `$machine` is its name.
environments-unreachable = No se pudo conectar con { $machine }. Su configuración aparecerá aquí al conectarse.

## Fallbacks.

# The name of a Machine that has none yet.
environments-another-machine = Otro equipo
# The tooltip of the key file's clear button in the Add dialog.
environments-key-clear-tip = Usar la clave predeterminada
