## The composer: placeholders, the send key hint, the tray, the queue, the popups, the model picker and the context gauge.

# The empty field, in a draft tab and a Session's alike.
# $forge is github, gitlab or other; the field names the Project's own request kind.
chat-composer-placeholder = { $forge ->
    [github] Escribe al agente. @ para archivo o chat, # para adjuntar una incidencia o una pull request, / para comandos, ! para la terminal
    [gitlab] Escribe al agente. @ para archivo o chat, # para adjuntar una incidencia o una solicitud de fusión, / para comandos, ! para la terminal
   *[other] Escribe al agente. @ para archivo o chat, # para adjuntar una incidencia, una pull request o una solicitud de fusión, / para comandos, ! para la terminal
}

# The line in the box while the draft is a `!` shell command.
chat-composer-shell-cue = Se ejecuta en una terminal nueva del panel inferior. El agente sigue su ejecución.

# Send's tooltip while the draft is a `!` shell command.
chat-composer-run-in-dock = Ejecutar en el panel inferior

# Send with a `!` and no command after it.
chat-composer-shell-empty = Escribe un comando después de ! y envíalo.

# The composer's accessible name.
chat-composer-field = Mensaje

# The Send button.
chat-composer-send = Enviar

# The Stop button.
chat-composer-stop = Detener

# Stop's tooltip.
chat-composer-stop-tooltip = Detener el turno

# The attach button's tooltip.
chat-composer-attach = Adjuntar archivos

# A tray item's remove button.
chat-composer-remove = Quitar

# An attachment chip's tooltip while the daemon stores it.
chat-composer-still-attaching = Se abre cuando termine de adjuntarse

# The opened tray's way back to two rows.
chat-composer-fewer-attachments = Mostrar menos

# The tooltip on the problem strip's close button.
chat-composer-dismiss = Descartar

# A token's mark while the daemon stores it.
chat-composer-storing = Adjuntando…

# The `#` popup with neither Linear nor GitHub to ask.
chat-composer-no-tracker = No hay ningún gestor de incidencias conectado

# The `#` popup when no issue or pull request matches.
chat-composer-no-issues = No hay incidencias, pull requests ni solicitudes de fusión que coincidan

# The `#` popup while the daemon looks for issues and pull requests.
chat-composer-listing-issues = Buscando incidencias, pull requests y solicitudes de fusión…

# The `/` popup when what was typed matches none.
chat-composer-no-commands = No hay comandos de barra que coincidan

# The `/` popup when the agent listed none to match.
chat-composer-none-listed = Este agente no ha publicado comandos de barra

# The `/` popup while the daemon looks up the agent's commands.
chat-composer-listing-commands = Buscando comandos de barra…

# The `@` popup with nothing to list.
chat-composer-no-files = No hay archivos que coincidan

# The `@` popup when the search failed.
chat-composer-search-failed = No se pudo buscar en los archivos

# The `@` popup while the index is still being built and nothing matched yet.
chat-composer-indexing-none = Indexando archivos. Aún no hay coincidencias.

# The `@` popup while the index is still being built.
chat-composer-indexing = La indexación sigue en curso. Pueden aparecer más coincidencias.

# The `@` popup past the index's cap.
chat-composer-capped = Solo se ha indexado una parte de este árbol de trabajo

# Why something couldn't go to the daemon.
chat-composer-not-connected = No hay conexión con el servicio en segundo plano, así que no se envió nada.

# Send while an attachment is still on its way.
chat-composer-still-storing = Espera a que se adjunten los archivos antes de enviar.

# A file on this computer that couldn't be read to send to another one.
chat-composer-unreadable = No se pudo leer el archivo para enviarlo.

# A folder dropped on a chat whose Workspace is on another computer.
chat-composer-folder-remote = No puedes adjuntar una carpeta de este equipo a un espacio de trabajo de otro. Adjunta archivos o elige una carpeta en ese equipo.

# A pasted picture that couldn't be kept.
chat-composer-picture-unkept = No se pudo guardar la imagen que pegaste.
# An attachment refused while its Workspace moves to another Environment.
chat-composer-switching = No se puede adjuntar nada mientras el espacio de trabajo cambia de entorno. Inténtalo de nuevo cuando termine.

# Edit on a queued message that has already left the queue.
chat-composer-queued-gone = Este mensaje ya ha salido de la cola. Tu borrador no ha cambiado.

# A message refused because the Workspace blocks follow-ups.
chat-composer-blocked = Hay un turno en curso. Vuelve a enviar el mensaje cuando termine o elige «Enviar ahora».

# Retry or Edit prompt on a turn whose prompt the window no longer holds.
chat-composer-prompt-gone = La instrucción de ese turno no está cargada. Desplázate hacia arriba hasta ella y vuelve a intentarlo.

# The Continue recovery button label.
chat-composer-continue = Continuar

# The strip's word on a queue a stop or a failure held.
chat-composer-parked = En espera porque el turno se detuvo. Elige «Reanudar» para enviarlos en orden.

# Resume.
chat-composer-resume = Reanudar

# A queued message's buttons.
chat-composer-edit-queued = Editar

# Send a queued message at once, out of its turn.
chat-composer-send-queued-now = Enviar ahora

# A queued message's grip.
chat-composer-drag-queued = Arrastra para cambiar el orden

# The model picker's button when the tab runs on the Harness's default.
chat-composer-default-model = Modelo predeterminado

# The model picker's accessible name.
chat-composer-pick-model = Elegir modelo

# The catalogue not there yet.
chat-composer-no-models = Los modelos se cargan cuando responde el servicio en segundo plano

# The gauge's popover title.
chat-composer-context = Ventana de contexto

# The gauge of a window that was never measured.
chat-composer-not-measured = Aún sin medir

# Before an empty chat's suggested summaries of the Workspace's earlier chats.
chat-composer-earlier-chats = Chats anteriores

# An attachment chip's tooltip: what a click on it opens. $name is the attachment.
chat-composer-open-attachment = Abrir { $name }
# A folder chip's tooltip: a click shows it in the file manager.
chat-composer-reveal-attachment = Mostrar { $name } en el gestor de archivos
# A Linear issue chip's tooltip: a click opens it in the Issues view.
chat-composer-open-in-linear = Abrir { $name } en Linear
# A GitHub issue or pull request chip's tooltip.
chat-composer-open-in-browser = Abrir { $name } en el navegador
# A Session chip's tooltip: a click brings its tab to the front.
chat-composer-show-chat = Ir a { $name }
# A terminal chip's tooltip: a click shows it in the Dock.
chat-composer-show-terminal = Mostrar { $name } en el panel inferior
# The tray's count of the cards past its two rows; keep it short.
chat-composer-more-attachments = +{ $count } más
# A `#` row's tag for an issue that is closed. $forge is github, gitlab or other; GitHub and GitLab are product names.
chat-composer-issue-closed-tag = { $forge ->
    [github] Incidencia de GitHub cerrada
    [gitlab] Incidencia de GitLab cerrada
   *[other] Incidencia cerrada
}

# A `#` row's tag for a Linear issue when its organization has no name; Linear is a product name.
# Same as English.
chat-composer-linear = Linear
# A `#` row's tag for a Linear issue: its organization, a dot and its state as its team names it.
# Same as English.
chat-composer-linear-tag = { $organization } · { $state }
# A `#` row's tag for a pull request, which says its state in words as its mark does in shape.
chat-composer-pull-request = { $forge ->
    [gitlab] Solicitud de fusión
   *[other] Pull request
}
chat-composer-pull-request-draft = { $forge ->
    [gitlab] Borrador de solicitud de fusión
   *[other] Borrador de pull request
}
chat-composer-pull-request-merged = { $forge ->
    [gitlab] Solicitud de fusión fusionada
   *[other] Pull request fusionada
}
chat-composer-pull-request-closed = { $forge ->
    [gitlab] Solicitud de fusión cerrada
   *[other] Pull request cerrada
}
# An `@` row's tag for another Session: what it is in its delegation tree, and whether its tab is closed.
# Same as English.
chat-composer-tag-chat = Chat
chat-composer-tag-chat-closed = Chat cerrado
chat-composer-tag-manager = Coordinador
chat-composer-tag-manager-closed = Coordinador cerrado
chat-composer-tag-leaf = Hoja
chat-composer-tag-leaf-closed = Hoja cerrada

# The queue's strip, over its messages. $count is how many.
chat-composer-queued = { $count ->
    [one] { $count } mensaje en cola
   *[other] { $count } mensajes en cola
}
# Why another Harness's model is disabled once a Session has sent. $model is the model.
chat-composer-other-harness = Inicia un chat nuevo para usar { $model }

# A thinking level's name.
chat-composer-level-low = Bajo
chat-composer-level-medium = Medio
chat-composer-level-high = Alto
chat-composer-level-xhigh = Muy alto
chat-composer-level-max = Máximo

# The send key's hint when Enter sends.
chat-composer-send-hint-enter = ↵ enviar · ⇧↵ nueva línea
# The send key's hint when the secondary key sends. $key is the key glyph, ⌘↵ or Ctrl+↵.
chat-composer-send-hint-mod-enter = { $key } enviar · ↵ nueva línea

# Send's tooltip when a plain click starts a turn.
chat-composer-send-does-start = Enviar
# Send's tooltip when a plain click steers the running turn.
chat-composer-send-does-steer = Enviar al turno en curso. Poner en cola con ⌥↵
# Send's tooltip when a plain click queues the message.
chat-composer-send-does-queue = Poner en cola para después del turno. Enviar ahora con ⌘⇧↵
# Send's tooltip when follow-ups wait for the turn.
chat-composer-send-does-refuse = Los mensajes esperan a que termine el turno. Enviar ahora con ⌘⇧↵

# Tokens used of the window's, in the gauge's popover. $used and $window are formatted counts.
chat-composer-tokens = { $used } de { $window }
# The share used, as the gauge's button shows it; keep it short.
# Same as English.
chat-composer-percent = { $percent }%
# The share used, in the gauge's popover.
chat-composer-percent-used = { $percent } % usado
# The gauge's tooltip and accessible name when the window was never measured.
chat-composer-gauge-unmeasured = Ventana de contexto aún sin medir
# The gauge's tooltip and accessible name. $percent is the share used.
chat-composer-gauge = Ventana de contexto al { $percent } %
# A suggested summary's tooltip. $title is its whole title, $ago how old it is.
chat-composer-attach-summary = Adjuntar el resumen de «{ $title }», guardado { $ago }

# Send's tooltip. $does is what a click does, $hint the key hint.
# Same as English.
chat-composer-send-tip = { $does } · { $hint }
# A problem strip's sentence with the Harness's reason after it. $sentence has no final full stop.
# Same as English.
chat-composer-with-reason = { $sentence }: { $reason }
chat-composer-open-in-kaneo = Abrir { $name } en Kaneo
chat-composer-open-in-issues = Abrir { $name } en la vista Incidencias
