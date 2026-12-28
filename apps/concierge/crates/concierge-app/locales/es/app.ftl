## The app shell: the tray icon, and the notices the app raises when a request fails.

# The tray menu's first item: brings the Main window forward.
app-tray-open = Abrir Concierge
# The tray menu's item that opens the Quick panel.
app-tray-quick-panel = Panel rápido
# The tray menu's item that starts a new Chat.
app-tray-new-chat = Nuevo chat
# The tray menu's item that opens Settings.
app-tray-settings = Configuración…
# The tray menu's last item: the only way to end the app (it keeps running with its windows closed).
app-tray-quit = Salir
# The tray icon's tooltip while Tasks wait for the user to allow something or answer.
app-tray-waiting = { $count ->
    [one] Una tarea necesita tu atención
   *[other] { $count } tareas necesitan tu atención
}

# The error notice or empty-state line when a request has no daemon to go to.
app-cant-reach-concierge-in-the-background = No se pudo conectar con Concierge en segundo plano.

# The notice when a Task is started while another is still being started.
app-concierge-is-already-starting-a-task = Concierge ya está iniciando una tarea.

# The start of a failure notice: starting a new Chat failed. A reason follows it.
app-couldnt-start-a-chat = No se pudo iniciar un chat

# The start of a failure notice: starting a Cowork task failed. A reason follows it.
app-couldnt-start-a-cowork-task = No se pudo iniciar una tarea Cowork

# The start of a failure notice: starting a Task in a Project failed. A reason follows it.
app-couldnt-start-a-task = No se pudo iniciar una tarea

# A failure notice: what failed (a sentence without its full stop, one of the "Couldn't ..." messages), then the reason from the daemon.
app-failed-try-again = { $failure }. Inténtalo de nuevo. ({ $error })

# The start of a failure notice: saving an Automation failed. A reason follows it.
app-couldnt-save-the-automation = No se pudo guardar la automatización

# The start of a failure notice: turning an Automation on failed. A reason follows it.
app-couldnt-enable-the-automation = No se pudo activar la automatización

# The start of a failure notice: turning an Automation off failed. A reason follows it.
app-couldnt-disable-the-automation = No se pudo desactivar la automatización

# The start of a failure notice: renaming an Automation failed. A reason follows it.
app-couldnt-rename-the-automation = No se pudo cambiar el nombre de la automatización

# The start of a failure notice: moving an Automation failed. A reason follows it.
app-couldnt-move-the-automation = No se pudo mover la automatización

# The start of a failure notice: deleting an Automation failed. A reason follows it.
app-couldnt-delete-the-automation = No se pudo eliminar la automatización

# The start of a failure notice: starting a Run of an Automation failed. A reason follows it.
app-couldnt-start-a-run = No se pudo iniciar una ejecución

# The start of a failure notice: making a new secret for an Automation's trigger failed. A reason follows it.
app-couldnt-make-a-new-secret = No se pudo crear un secreto

# The notice when the Task's Project is gone from the daemon, so its folder can't be opened.
app-this-task-isnt-in-a-project-any = Esta tarea ya no está en un proyecto.

# The start of a failure notice: opening a folder in the file manager failed. A reason follows it.
app-couldnt-open-the-file-manager = No se pudo abrir el administrador de archivos

# The start of a failure notice: opening a file failed. A reason follows it.
app-couldnt-open-the-file = No se pudo abrir el archivo

# The start of a failure notice: showing a file in its folder failed. A reason follows it.
app-couldnt-show-the-file-in-its-folder = No se pudo mostrar el archivo en su carpeta

# The notice when a file the user asked to open is gone. `name` is its file name.
app-file-gone = { $name } ya no está en el disco. Puede que se haya movido o eliminado.

# What the picker says about a Share for a Task the daemon doesn't have. `task` is its id.
app-no-such-task = Concierge no encuentra la tarea { $task }. Elige otra.

# The reason shown when Settings can't open the global shortcuts' settings because the shortcut service isn't running. Lowercase: it follows a lead-in.
app-global-shortcuts-not-running = los atajos globales no están activos

# The start of a failure notice: restarting the daemon's service failed. A reason follows it.
app-couldnt-restart-the-service = No se pudo reiniciar el servicio

# The notice when a file chosen as a Skill couldn't be added. `name` is its file name, `reason` why.
app-couldnt-add-skill = No se pudo agregar { $name } a las habilidades. ({ $reason })

# Why a chosen file isn't added as a Skill. Lowercase: it follows a lead-in.
app-skill-too-big = el archivo es demasiado grande para ser una habilidad

# The start of a failure notice: renaming a Task failed. A reason follows it.
app-couldnt-rename-the-task = No se pudo cambiar el nombre de la tarea

# The start of a failure notice: pinning a Task failed. A reason follows it.
app-couldnt-pin-the-task = No se pudo fijar la tarea

# The start of a failure notice: unpinning a Task failed. A reason follows it.
app-couldnt-unpin-the-task = No se pudo dejar de fijar la tarea

# The start of a failure notice: moving a Task failed. A reason follows it.
app-couldnt-move-the-task = No se pudo mover la tarea

# The start of a failure notice: deleting a Task failed. A reason follows it.
app-couldnt-delete-the-task = No se pudo eliminar la tarea

# The start of a failure notice: creating a Project failed. A reason follows it.
app-couldnt-create-the-project = No se pudo crear el proyecto

# The start of a failure notice: renaming a Project failed. A reason follows it.
app-couldnt-rename-the-project = No se pudo cambiar el nombre del proyecto

# The start of a failure notice: deleting a Project failed. A reason follows it.
app-couldnt-delete-the-project = No se pudo eliminar el proyecto

# The start of a failure notice: moving a Project failed. A reason follows it.
app-couldnt-move-the-project = No se pudo mover el proyecto

# The start of a failure notice: attaching a Folder to a Project failed. A reason follows it.
app-couldnt-attach-the-folder = No se pudo adjuntar la carpeta

# The start of a failure notice: detaching a Folder from a Project failed. A reason follows it.
app-couldnt-detach-the-folder = No se pudo quitar la carpeta adjunta

# The start of a failure notice: mapping a Folder to a place on this computer failed. A reason follows it.
app-couldnt-map-the-folder = No se pudo asignar una ruta a la carpeta

# The start of a failure notice: forgetting where a Folder is on this computer failed. A reason follows it.
app-couldnt-forget-where-the-folder-is = No se pudo olvidar la ubicación de la carpeta

# The start of a failure notice: opening a Project's Instructions failed. A reason follows it.
app-couldnt-open-the-instructions = No se pudieron abrir las instrucciones

# The notice when something is asked of Concierge before its setup is finished.
app-concierge-isnt-set-up-yet-finish-on = Concierge aún no está configurado. Completa la pantalla de configuración.

# The start of a failure notice: starting the install of Claude Code failed. A reason follows it.
app-couldnt-start-installing = No se pudo iniciar la instalación

# The start of a failure notice: stopping the install of Claude Code failed. A reason follows it.
app-couldnt-stop-installing = No se pudo detener la instalación

# The start of a failure notice: starting Claude's sign-in failed. A reason follows it.
app-couldnt-start-signing-in = No se pudo comenzar a iniciar sesión

# The start of a failure notice: cancelling Claude's sign-in failed. A reason follows it.
app-couldnt-cancel-signing-in = No se pudo cancelar el inicio de sesión

# The name of the global shortcut that opens or closes the Quick panel, in the desktop's own shortcut settings.
app-open-or-close-the-concierge-quick-panel = Abrir o cerrar el panel rápido de Concierge

# The name of the global shortcut that sends the copied text to Concierge (macOS), in the desktop's shortcut settings.
app-send-copied-text-to-concierge = Enviar el texto copiado a Concierge

# The name of the global shortcut that sends the selected text to Concierge (Linux), in the desktop's shortcut settings.
app-send-selection-to-concierge = Enviar la selección a Concierge

# Why the daemon can't start: the app's code signature was refused. Shown in Settings after a lead-in.
app-bad-signature = macOS rechazó la firma de esta copia. Vuelve a instalar Concierge

# A refusal from macOS's background-service manager. `said` is the system's description, `code` its error code to look up.
app-service-error = { $said } (error de SMAppService { $code })

# Why the daemon can't start from an app without its launch agent. Shown in Settings after a lead-in.
app-missing-part = falta un componente de esta copia de Concierge. Vuelve a instalarla

# Why the daemon doesn't start while the user has its launch agent turned off. `where` names the macOS settings page.
app-agent-turned-off = Concierge no tiene permiso para ejecutarse en segundo plano. Actívalo en { $where }

# Shown when a pasted picture can't be kept (Linux). The two names are environment variables and stay as written.
app-nowhere-for-pictures-linux = No hay dónde guardar la imagen pegada porque ni XDG_CACHE_HOME ni HOME están definidos.

# Shown when a pasted picture can't be kept (macOS). HOME is an environment variable and stays as written.
app-nowhere-for-pictures-macos = No hay dónde guardar la imagen pegada porque HOME no está definido.

# Shown when a picture can't be copied because the desktop has no clipboard Concierge can reach.
app-no-clipboard = No hay un portapapeles donde copiar la imagen. El escritorio no ofrece control de datos de Wayland ni X11.

# What the Automation form says once a save went through.
app-saved = Se guardó.

# What the Automation form says once Run now started a Run on this computer.
app-started-a-run-it-shows-under-runs = Se inició una ejecución. Aparece en «Ejecuciones».

# What the Automation form says once its trigger's secret was replaced.
app-made-a-new-secret-the-old-one = Se creó un secreto. El anterior ya no funciona.

# What the Automation editor says when there is nowhere to write the prompt file.
app-concierge-cant-find-your-cache-directory-so = Concierge no encuentra el directorio de caché, así que no puede abrir el mensaje en tu editor.

# The start of a failure notice: opening an Automation's prompt in the user's editor failed. A reason follows it.
app-couldnt-open-the-prompt-in-your-editor = No se pudo abrir el mensaje en tu editor

# What the Automation editor says once it took in a save from the user's editor.
app-took-in-the-prompt-you-saved-in = Se importó el mensaje que guardaste en tu editor. Selecciona «Guardar» para conservarlo.

app-couldnt-read-the-prompt-you-saved = No se pudo leer el prompt que guardaste en tu editor

# The notice when the composer's @ file search failed. `error` says why.
app-couldnt-look-for-files = No se pudieron buscar archivos. ({ $error })

# The start of a failure notice: sending the user's answer to a Computer use request failed. A reason follows it.
app-couldnt-send-your-answer = No se pudo enviar tu respuesta

# The start of a failure notice: stopping a Computer use session failed. A reason follows it.
app-couldnt-stop-computer-use = No se pudo detener el uso del equipo

# The start of a failure notice: starting a Computer use session failed. A reason follows it.
app-couldnt-start-computer-use = No se pudo iniciar el uso del equipo

# What "Couldn't change ..." names when several Connectors were changed at once. Lowercase: it sits inside a sentence.
app-the-connectors = los conectores

# The notice when saving a Connector's setting failed. `subject` is the Connector's name, or "the Connectors"; `error` says why.
app-couldnt-change-connectors = No se pudo cambiar { $subject }. Inténtalo de nuevo. ({ $error })

# The notice when reading Ensemblr's Projects failed. `what` is the sentence saying it, `error` why.
# Same as English.
app-links-read-failed = { $what }. ({ $error })

# The folder chooser's confirm button (it attaches the chosen Folder).
app-attach = Adjuntar

# What the UI says when the folder chooser can't open on Linux. The portal package names stay as written.
app-no-file-chooser-linux = Concierge no pudo abrir el selector de archivos. Instala un portal de escritorio XDG que incluya uno, como xdg-desktop-portal-gtk o xdg-desktop-portal-kde.

# What the UI says when the folder chooser can't open on macOS.
app-no-file-chooser-macos = Concierge no pudo abrir el selector de archivos.

# What a picture's placeholder says when the daemon couldn't be asked about it.
app-couldnt-ask-for-it-it-shows-once = No se pudo solicitar. Aparecerá cuando Concierge vuelva a estar disponible.

# Why a picture isn't shown: it is outside the Task's Folders.
app-picture-its-outside-this-tasks-folders = Está fuera de las carpetas de esta tarea.

# Why a picture isn't shown: loading pictures from the web is off.
app-picture-pictures-from-the-web-are-off-in = Las imágenes de la web están desactivadas en la configuración.

# Why a picture isn't shown: its web address isn't https.
app-picture-its-address-isnt-secure-so-it-wasnt = No se cargó porque su dirección no es segura.

# Why a picture isn't shown: the Task's Access level can't reach the web.
app-picture-this-tasks-access-level-doesnt-reach-the = El nivel de acceso de esta tarea no permite acceder a la web.

# Why a picture isn't shown: the file doesn't exist.
app-picture-theres-no-such-file = El archivo no existe.

# Why a picture isn't shown: the file is over the size limit.
app-picture-its-larger-than-10-mb = Supera los 10 MB.

# Why a picture isn't shown: the file isn't an image.
app-picture-it-isnt-a-picture = El archivo no es una imagen.

# Why a picture isn't shown: the address didn't answer.
app-picture-couldnt-reach-it = No se pudo acceder.

# Why a picture isn't shown: its address is on the local network, which answers can't reach.
app-picture-local-address = Está en la red de este equipo, a la que las respuestas no tienen acceso.

# What the dialog says when the Accounts pane was busy at its last step.
app-another-request-about-the-accounts-is-running = Hay otra solicitud de cuentas en curso. Inténtalo de nuevo en un momento.

# The notice when deleting a Memory file failed. `name` is the file's name, `error` why.
app-couldnt-delete-memory-file = No se pudo eliminar { $name }. Inténtalo de nuevo. ({ $error })

# The start of a failure notice: changing the Task's model failed. A reason follows it.
app-couldnt-change-the-model = No se pudo cambiar el modelo

# The start of a failure notice: changing the Task's thinking level failed. A reason follows it.
app-couldnt-change-the-thinking-level = No se pudo cambiar el nivel de razonamiento

# The start of a failure notice: changing the Task's agent (Harness) failed. A reason follows it.
app-couldnt-change-the-agent-for-this-task = No se pudo cambiar el agente de esta tarea

# The start of a failure notice: changing which Account a Task syncs to failed. A reason follows it.
app-couldnt-change-where-this-task-syncs = No se pudo cambiar dónde se sincroniza la tarea

# The start of a failure notice: changing the Task's Access level; `access` is the level's name failed. A reason follows it.
app-couldnt-change-access = No se pudo cambiar el nivel de acceso a { $access }

# The start of a failure notice: turning a Grant on for a Task failed. A reason follows it.
app-couldnt-switch-grant-on = No se pudo activar { $grant }

# The start of a failure notice: turning a Grant off for a Task failed. A reason follows it.
app-couldnt-switch-grant-off = No se pudo desactivar { $grant }

# The open panel's button when Open with… asks which app to use.
app-open = Abrir

# What the Share picker says when there is nothing to send.
app-theres-nothing-to-share = No hay nada para compartir.

# What the Share picker says when the shortcut found no selected text and the clipboard is empty.
app-no-text-is-selected-and-the-clipboard = No hay texto seleccionado ni en el portapapeles.

# Notice when the AppImage couldn't install itself as the app started. { $reason } is the system's own error, in English.
app-couldnt-set-up-start-at-login = Concierge no pudo configurarse para abrirse al iniciar sesión. Para volver a intentarlo, ejecuta el AppImage con --install en una terminal. ({ $reason })
