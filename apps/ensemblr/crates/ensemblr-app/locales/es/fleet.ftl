## The Fleet's words: the Settings section, "Add to My Fleet", Remove and what a Fleet route says when it fails.

fleet-section-title = Flota

# The note under the Fleet section's title.
fleet-section-note = Los equipos de tu flota acceden a los entornos de los demás sin iniciar sesión y comparten sus cuentas de Linear, Kaneo e Infisical, sus secretos y los vínculos de incidencias de cada repositorio. Cada equipo conserva su propia clave.

# Heading of the card describing this computer.
fleet-this-title = Este equipo

# Status when this Machine is in no Fleet.
fleet-not-joined = Sin flota

# Explains how to join a Fleet.
fleet-not-joined-body = Para unirte, elige «Agregar a mi flota» en un entorno al que accedas por SSH. Cada equipo obtiene una clave y las direcciones del otro.

# Status when this Machine is in a Fleet.
fleet-in-fleet = En la flota

# This Machine's key fingerprint, with its label. $fingerprint is the fingerprint.
fleet-fingerprint = Huella de la clave: { $fingerprint }

# Heading of the listening choice.
fleet-listen-title = Escucha

# Listening choice: every network interface.
fleet-listen-all = Todas las interfaces

# Listening choice: only chosen addresses.
fleet-listen-chosen = Direcciones seleccionadas

# Listening choice: not listening.
fleet-listen-off = Desactivada

# Explains the "Every interface" choice.
fleet-listen-all-note = Cualquier equipo de la flota puede conectarse desde cualquier red a la que esté conectado este equipo.

# Explains the "Chosen addresses" choice.
fleet-listen-chosen-note = Solo estas direcciones aceptan conexiones de la flota.

# Explains the "Off" choice.
fleet-listen-off-note = Este equipo no acepta conexiones, pero puede conectarse a los demás.

# Warning when "Chosen addresses" has no address ticked.
fleet-listen-none-chosen = Aún no hay direcciones. Elige al menos una para aceptar conexiones.

# Label before the addresses this Machine listens on.
fleet-listening-on = Escuchando en

# The disclosure that holds the port and the hostnames.
fleet-reach-title = Puerto y nombres de host

# Label of the port field.
fleet-port = Puerto

# Error under the port field when the typed port is not a number from 1 to 65535.
fleet-port-problem = El puerto debe ser un número del 1 al 65535.

# The port field while it is empty: the Channel picks one.
fleet-port-placeholder = Por defecto

# Heading of the hostnames list.
fleet-hostnames-title = Nombres de host

# Explains what hostnames are for.
fleet-hostnames-note = Nombres que otros equipos pueden probar cuando cambia una dirección, como un nombre de DNS o de una tailnet.

# Example hostname in the empty hostname field; keep it as a plausible example name.
# Same as English.
fleet-hostname-placeholder = mac-studio.tailnet.ts.net

# Button that adds a typed hostname; keep it short.
fleet-hostname-add = Agregar

# Tooltip of the button that removes a hostname.
fleet-hostname-remove-tip = Quitar este nombre de host

# Shown when no hostname was added.
fleet-hostnames-none = No se agregaron nombres de host.

# Heading of the list of Machines in the Fleet.
fleet-members-title = Miembros

# Shown when the Fleet has no other Machine.
fleet-members-none = Aún no hay otros equipos.

# Badge on the row that is this Machine; keep it short.
fleet-member-you = Este equipo

# A member's status: it answers.
fleet-member-reachable = Accesible

# A member's status: it doesn't answer.
fleet-member-unreachable = Inaccesible

# A member's status while it is being checked.
fleet-member-checking = Comprobando

# Which Machine added a member. $name is that Machine's name.
fleet-added-by = Agregado por { $name }

# A member's ⋯ button: its tooltip.
fleet-more = Más acciones

# Button that adds an Environment's computer to My Fleet.
fleet-add-to-fleet = Agregar a mi flota

# Note shown on a Mac before the first add.
fleet-add-mac-note = La primera vez, macOS pregunta si permites conexiones entrantes. Acéptalas para que los demás equipos puedan conectarse a este.

# Button label while adding; keep it short.
fleet-adding = Agregando

# Tooltip of "Add to My Fleet".
fleet-add-tip = Los dos equipos se unen a la flota y cada uno aprende cómo conectarse al otro.

# Headline when adding failed; a reason may follow.
fleet-add-failed = No se pudo agregar el equipo a la flota.

# Toast after a Machine was removed.
fleet-removed-from-fleet = Se quitó de la flota

# A member's status, and the reason a route fails, when the Fleet no longer admits it.
fleet-not-admitted = Ya no pertenece a esta flota

# Toast when removing failed.
fleet-remove-failed = No se pudo quitar el equipo de la flota. Vuelve a intentarlo.

# Toast when saving a Fleet setting failed.
fleet-save-failed = No se pudieron guardar los cambios. Vuelve a intentarlo.

# Confirm button of the Remove dialog.
fleet-remove-ok = Quitar de la flota

# Menu item that adds to My Fleet.
fleet-menu-add = Agregar a mi flota

# Menu item that opens the Remove dialog.
fleet-menu-remove = Quitar de la flota…

# Menu item that opens the Fleet section of Settings.
fleet-menu-settings = Flota…

# Route line of an entry reached through the Fleet.
fleet-route-fleet = A través de tu flota

# Route line of an entry with both routes. { $ssh } is the SSH route's text.
fleet-route-fleet-or-ssh = A través de tu flota o por { $ssh }

# Remove dialog title. { $name } is the Machine's name.
fleet-remove-title = ¿Quitar { $name } de la flota?

# Remove dialog body. { $name } is the Machine's name.
fleet-remove-body = { $name } no podrá acceder a ningún entorno de aquí hasta que vuelva a unirse.

# Remove dialog, after the body, when the Machine holds something shared. "It" is the Machine.
fleet-remove-forgets = Olvidará lo que comparte tu flota en cuanto se entere.

# Remove dialog, last, when the Machine added others. { $added } is a comma-separated list of names.
fleet-remove-added = Agregó a { $added }. Esos equipos siguen en la flota y cuentan como miembros.

# Why "Add to My Fleet" failed; this computer has no keyring that can keep the key. { $machine } is the Machine's name.
fleet-add-no-keyring-here = { $machine } no tiene un llavero donde guardar su clave de flota. Abre Integraciones en Configuración, elige { $choice } y vuelve a agregar el equipo.

# Why "Add to My Fleet" failed on another computer. { $machine } is its name; keep the command as is.
fleet-add-no-keyring-there = { $machine } no tiene un llavero donde guardar su clave de flota. En { $machine }, ejecuta `ensemblr secrets use-file-store` y vuelve a agregar el equipo.

# The headline of a failed add, then the reason. { $reason } is a sentence.
fleet-add-failed-reason = No se pudo agregar el equipo a la flota. { $reason }

# A Fleet route failed: this Machine is in no Fleet.
fleet-tunnel-not-joined = Este equipo aún no pertenece a ninguna flota.

# A Fleet route failed: no address answered. { $name } is the Machine, { $tried } the addresses tried.
fleet-tunnel-unreachable = No hubo respuesta de { $name } en { $tried }.

# A Fleet route failed: the other side runs another Fleet version. { $name } is the Machine, { $theirs } and { $ours } version numbers.
fleet-tunnel-version-theirs = { $name } necesita una actualización: usa la versión { $theirs } del protocolo de flota y este equipo, la { $ours }.

# Same, when this Machine is the older one.
fleet-tunnel-version-ours = este equipo necesita una actualización: usa la versión { $ours } del protocolo de flota y el otro equipo, la { $theirs }.

# A Fleet route failed: the other Machine took too long. { $name } is the Machine.
fleet-tunnel-timeout = { $name } tardó demasiado en responder.

# Remove dialog, the heading of what to do if the Machine is lost. { $name } is the Machine's name.
fleet-remove-lost = Si se pierde { $name }

# Under that heading. "It" is the Machine; the steps are the rows below.
fleet-remove-lost-line = Conserva sus copias. Estos pasos las inutilizan.

# The step for every Linear account, beside their names.
fleet-remove-lost-linear = Desconecta y vuelve a conectar.

# The step for every Kaneo account.
fleet-remove-lost-kaneo = Sustituye la clave de API o cierra la sesión en Kaneo.

# The step for every Infisical Machine Identity.
fleet-remove-lost-infisical = Sustituye los secretos de cliente en Infisical.

# The shared Secret rows, counted: a row's name, its step under it.
fleet-remove-lost-rows = { $count ->
        [one] { $count } secreto compartido
       *[other] { $count } secretos compartidos
    }

# The step for the { $count } shared Secret rows.
fleet-remove-lost-rows-step = { $count ->
        [one] Sustituye su valor en el origen.
       *[other] Sustituye sus valores en el origen.
    }

fleet-shared-notice = Tu flota ya comparte las cuentas de Linear, Kaneo e Infisical, los secretos y los vínculos de incidencias de cada repositorio. Los secretos que diferían entre equipos se quedan en cada uno, marcados como «Solo en este equipo».
