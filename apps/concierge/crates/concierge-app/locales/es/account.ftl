## Settings > Accounts: this Machine's Accounts on Sync servers, signing in
## with a mailed code, Recovery keys, the Machines under each Account.

# Settings > Accounts, first screen: what an Account is for, shown while this Machine isn't signed in.
account-signed-out-line = Inicia sesión en un servidor de sincronización para mantener al día los proyectos, las automatizaciones y las tareas de este equipo en tus otros equipos. Si no usas un servidor, todo se queda en este equipo.

# Placeholder of the Sync server's address field.
# Same as English.
account-server-placeholder = https://sync.example.com

# Placeholder of the email field.
account-email-placeholder = tu@example.com

# Placeholder of the sign-in code field (six digits).
# Same as English.
account-code-placeholder = 123456

# Error under the Sync server field when it is empty.
account-server-missing = Escribe la dirección del servidor de sincronización.

# Error under the code field when it isn't six digits.
account-code-invalid = El código tiene seis dígitos.

# Description of the "Sign in" section heading.
account-sign-in-line = El servidor envía un código de seis dígitos a esa dirección. Si la dirección aún no tiene cuenta, se crea una.

# Description under the "Sync server" row label.
account-server-row-line = Dirección del servidor que administras.

# Description under the "Email" row label.
account-email-row-line = Dirección a la que el servidor envía el código.

# Description under the "Code" row label.
account-code-row-line = Los seis dígitos del correo.

# Description of the "Accounts" section heading.
account-accounts-line = Cada cuenta se sincroniza a través de su propio servidor de sincronización. Cada proyecto, tarea, automatización y habilidad se guarda en una de las cuentas o solo en este equipo.

# Description under the Alias row label (ADR 0100).
account-alias-row-line = Aparece aquí en lugar de la dirección de correo.

# Description under the Default Account row label.
account-default-account-line = Cuenta en la que empiezan los chats y las tareas fuera de un proyecto.

# Shown in an Account's card while the server lists no Machines.
account-no-machines = Todavía no hay equipos en la lista.

# Line above the code field. `{ $email }` is the address the code went to; keep the backticks, they mark code.
account-code-sent-line = Enviamos un código a `{ $email }`. Es válido durante diez minutos.

# Line above the code field when signing in makes a new Account. `{ $server }` is the Sync server's address; keep the backticks.
account-new-account-line = Al iniciar sesión se crea una cuenta en `{ $server }`.

# Note on the card of an Account this Machine was signed out of elsewhere.
account-signed-out-elsewhere-line = Otro equipo de la cuenta o el administrador del servidor de sincronización cerró la sesión de este equipo. Sus tareas y proyectos siguen aquí y se volverán a sincronizar cuando inicies sesión.

# Line under the address on the card of an Account this Machine was signed out of. `{ $host }` is the server's host name.
account-card-signed-out = { $host } · Sesión cerrada desde otro equipo

# Line under the address on a card: when this Machine last synced. `{ $when }` is a relative time such as "5 min ago".
account-last-synced = Última sincronización: { $when }

# Line under the address on a card: how many changes the server doesn't have yet.
account-unsent = { $count ->
    [one] { $count } cambio pendiente de envío
   *[other] { $count } cambios pendientes de envío
}

# Line under another Machine's name: when the server last heard from it. `{ $when }` is a relative time.
account-last-seen = Última actividad: { $when }

# Line under another Machine's name when the server never heard from it.
account-not-seen-yet = Sin actividad registrada

# Warning while the Sync server is silent after a failed sign-out.
account-stale-machines = Estos equipos corresponden a la última respuesta del servidor.

# Shown while the Accounts pane has nothing to show because loading failed; the reason follows.
account-waiting-failed = No se pudieron leer las cuentas de este equipo

# Shown while the Accounts pane loads.
account-waiting-loading = Leyendo las cuentas de este equipo…

# Label of the Sync server row.
account-sync-server = Servidor de sincronización

# Label of the email row.
account-email = Correo electrónico

# Button that asks the server to mail a code, while the request runs.
account-sending = Enviando…

# Button that asks the server to mail a code.
account-send-code = Enviar código

# Cancel button of the sign-in steps.
account-cancel = Cancelar

# Heading of the section where the server and email are typed.
account-sign-in = Iniciar sesión

# Label of the sign-in code row.
account-code = Código

# Label of the Recovery key row, in the sign-in step, on a locked Account's card, and on an Account's card.
account-recovery-key = Clave de recuperación

# Sign-in button of the code step, while the request runs.
account-signing-in = Iniciando sesión…

# Sign-in button of the code step.
account-sign-in-button = Iniciar sesión

# Button of the code step that goes back to the server and email.
account-use-another-address = Usar otra dirección

# Heading of the section where the mailed code is typed.
account-enter-code = Introducir el código

# Button that tries a failed sign-out again.
account-try-again = Reintentar

# Button that signs this Machine out of an Account without telling the server; keep it short.
account-sign-out-here-only = Cerrar sesión solo en este equipo

# Title of the notice shown after a sign-out the server didn't hear.
account-still-signed-in = La sesión sigue abierta en este equipo

# Button on an Account's card that signs this Machine out, while it runs.
account-signing-out = Cerrando sesión…

# Button on an Account's card that signs this Machine out; a dialog follows.
account-sign-out-ellipsis = Cerrar sesión…

# Button on an Account's card that shows or hides its Alias, Machines and key; keep it short.
account-details = Detalles

# Button on the card of an Account this Machine was signed out of elsewhere.
account-sign-in-again = Volver a iniciar sesión

# Button that removes an Account from this Machine, while it runs.
account-removing = Quitando…

# Button that removes an Account from this Machine.
account-remove-from-machine = Quitar de este equipo

# Button that removes an Account anyway, losing changes the server never got; a dialog follows.
account-remove-anyway = Quitar de todos modos…

# Title of the notice on a signed-out card.
account-signed-out-elsewhere = Sesión cerrada desde otro equipo

# Title of the notice on a signed-out card that has unsent changes. `{ $unsent }` is the line saying how many changes weren't sent.
account-signed-out-elsewhere-unsent = Sesión cerrada desde otro equipo · { $unsent }

# Button that opens the sign-in steps for another Account.
account-add-account = Agregar una cuenta

# Heading of the section listing the Accounts.
account-accounts = Cuentas

# Label of the Default Account row.
account-default-account = Cuenta predeterminada

# Shown in the Default Account picker while the choice is saved.
account-saving = Guardando…

# Tag on the row of the Machine the app runs on; keep it short.
account-this-machine = Este equipo

# Button that signs another Machine out of the Account.
account-sign-out-machine = Cerrar sesión

# Label of the Alias row on an Account's card.
# Same as English.
account-alias = Alias

# Button that unlocks an Account with its Recovery key, while it runs.
account-unlocking = Desbloqueando…

# Button that unlocks an Account with its Recovery key.
account-unlock = Desbloquear

# Label of the row showing an Account's key fingerprint.
account-key-fingerprint = Huella de la clave

# Button that makes a new Recovery key, while it runs.
account-making-new-key = Creando una clave…

# Button that makes a new Recovery key; a dialog asks first.
account-make-new-key = Crear una clave de recuperación…

# Tooltip of the button that copies the key fingerprint.
account-copy-fingerprint = Copiar la huella

# Button that closes the screen showing a new Recovery key.
account-done = Listo

# Button that copies the Recovery key, after it was copied.
account-copied = Copiado

# Button that copies the Recovery key.
account-copy = Copiar

# Title of the dialog that asks before signing another Machine out. `{ $name }` is the Machine's name.
account-confirm-sign-out-title = ¿Cerrar la sesión de { $name }?

# Body of that dialog. `{ $name }` is the Machine's name.
account-confirm-sign-out-description = { $name } deja de usar la cuenta y necesita un código nuevo para volver a iniciar sesión.

# Confirm button of that dialog.
account-confirm-sign-out-ok = Cerrar sesión

# Body of the dialog that asks before a new Recovery key is made. `{ $email }` is the Account's address; `{ $note }` says that the old key stops working.
account-confirm-new-key-description = Para { $email }. { $note }

# Confirm button of that dialog.
account-confirm-new-key-ok = Crear una clave

# Title of the dialog that asks before removing an Account from this Machine. `{ $email }` is the Account's address.
account-confirm-remove-title = ¿Quitar { $email } de este equipo?

# Body of that dialog.
account-confirm-remove-description = Se quitarán de este equipo sus tareas y proyectos, incluidos los cambios que no llegaron al servidor de sincronización. El servidor conserva lo que ya recibió.

# Confirm button of that dialog.
account-confirm-remove-ok = Quitar

# Title of the dialog that asks before signing out of an Account on this Machine alone.
account-confirm-forget-title = ¿Cerrar sesión solo en este equipo?

# Body of that dialog.
account-confirm-forget-description = Las tareas y los proyectos de esta cuenta se quitarán de este equipo. El servidor de sincronización sigue registrando este equipo porque no se le pudo avisar. Rechazará el próximo intento de inicio de sesión hasta que otro equipo o el administrador del servidor cierre esta sesión.

# Confirm button of that dialog; keep it short.
account-confirm-forget-ok = Cerrar sesión solo en este equipo

# What the move dialog says when it can't count the Account's Skills, so it signs nothing out.
account-placement-unreadable = No se pudieron leer las habilidades de esta cuenta, así que no se puede contar lo que saldrá de este equipo. Cierra este cuadro e inténtalo de nuevo.
