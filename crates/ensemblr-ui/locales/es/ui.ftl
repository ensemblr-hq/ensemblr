## The timeline: durations, counts, the work line, an answer's actions, picture placeholders and shell lines.

# A call that waits for the user's answer, beside its diamond. Keep it short.
ui-timeline-waiting-for-you = En espera de tu respuesta

# How long a call took, under a second: less than a tenth of a second. "s" is seconds. Keep it short.
ui-timeline-duration-under-a-tenth = <0,1 s

# How long a call took under ten seconds, one decimal: "0.4s". $secs is whole seconds, $tenth one digit. Keep it short.
ui-timeline-duration-tenths = { $secs },{ $tenth } s

# How long a call took under a minute: "12s". Keep it short.
ui-timeline-duration-seconds = { $secs } s

# How long a call took under an hour: "2m 11s" (minutes, seconds). Keep it short.
ui-timeline-duration-minutes = { $minutes } min { $secs } s

# How long a call took an hour or more: "1h 2m" (hours, minutes). Keep it short.
ui-timeline-duration-hours = { $hours } h { $minutes } min

# A turn's running clock under a minute: "12s". Keep it short.
ui-timeline-elapsed-seconds = { $secs } s

# A turn's running clock under an hour: "3m 05s". $secs is padded to two digits. Keep it short.
ui-timeline-elapsed-minutes = { $minutes } min { $secs } s

# A turn's running clock of an hour or more: "1h 02m". $minutes is padded to two digits. Keep it short.
ui-timeline-elapsed-hours = { $hours } h { $minutes } min

# A count of tool calls in a work line: "4 tool calls".
ui-timeline-tool-calls = { $count ->
    [one] { $count } llamada a una herramienta
   *[other] { $count } llamadas a herramientas
}

# A count of a sub-agent's steps: "14 steps".
ui-timeline-steps = { $count ->
    [one] { $count } paso
   *[other] { $count } pasos
}

# A diff summary's head over the changed files: "3 files changed".
ui-timeline-files-changed = { $count ->
    [one] { $count } archivo modificado
   *[other] { $count } archivos modificados
}

# The control under a folded file grid. With exactly two files it says both.
ui-timeline-show-all-files = { $count ->
    [2] Mostrar ambos archivos
   *[other] Mostrar los { $count } archivos
}

# The chip that ends a folded diff summary's row, for the files left out: "9 more". No "+", which would read as an added-lines count. Keep it short.
ui-timeline-more-files = { $count } más

# The control under a file grid shown whole, which folds it again. Keep it short.
ui-timeline-show-fewer = Mostrar menos

# The tooltip of a file grid's controls once it shows whole.
ui-timeline-fold-files = Contraer a la primera fila

# A settled turn's work line: "Worked for 9s · 4 tool calls". $time is a stopwatch time, $calls the tool-call count.
ui-timeline-worked = Tiempo de trabajo: { $time } · { $calls }

# What failed on the way, after the work line's headline: "1 failed". Keep it short.
ui-timeline-failed = { $count } con errores

# What an image read's placeholder says while its picture is found.
ui-timeline-loading = Cargando…

# A picture's size in pixels: "1920 × 1080".
# Same as English.
ui-timeline-pixels = { $width } × { $height }

# A thinking block's line once it is done and its length isn't known.
ui-timeline-thought = Razonamiento

# A thinking block's line once it is done: "Thought for 12s". $time is a duration.
ui-timeline-thought-for = Razonó durante { $time }

# A sub-agent card's facts: "14 steps · 2m 11s". $steps is the step count, $time a stopwatch time.
# Same as English.
ui-timeline-sub-agent-facts = { $steps } · { $time }

# The tooltip of the Stop button on a running Subagent's row, which stops that one alone.
ui-timeline-stop-sub-agent = Detener este subagente

# The button on the line of a shell command that holds the turn: the command goes on beside the conversation.
ui-timeline-move-to-background = Pasar a segundo plano
# The tooltip of that button: what a press does.
ui-timeline-move-to-background-tip = El comando sigue en ejecución y el agente continúa.

# The task list's line: "Tasks · 3 of 7 done".
ui-timeline-tasks = Tareas · { $done } de { $all } completadas

# A test run's line when nothing failed: "612 passed".
ui-timeline-tests-passed = { $passed } correctas

# A test run's line when some failed: "612 passed · 2 failed".
ui-timeline-tests-passed-failed = { $passed } correctas · { $failed } con errores

# A rate limit's line while it counts down: "Resets in 1:42:10". $left is the countdown clock.
ui-timeline-resets-in = Se restablece en { $left }

# What an answer cut short by a stop ends with.
ui-timeline-stopped = Se detuvo antes de terminar.

# What a prompt on its way says under it.
ui-timeline-sending = Enviando…

# The label over a call's raw input in the plain preset. Keep it short.
ui-timeline-details = Detalles

# The label over an opened call's input. Keep it short.
ui-timeline-input = Entrada

# The label over an opened call's output. Keep it short.
ui-timeline-output = Salida

# What a call cut to its start says under it.
ui-timeline-shown-first = Se muestran los primeros 2 KB.

# A long prompt's way to the rest. Keep it short.
ui-timeline-show-more = Mostrar más

# A long prompt's way back to its start. Keep it short.
ui-timeline-show-less = Mostrar menos

# The final answer's copy button. Keep it short.
ui-timeline-copy = Copiar

# The final answer's copy button once pressed. Keep it short.
ui-timeline-copied = Copiado

# The final answer's menu row that copies it without Markdown.
ui-timeline-copy-plain = Copiar como texto sin formato

# The tooltip of the final answer's menu of other ways to copy.
ui-timeline-more-copy = Más formas de copiar

# A checkpoint's action, which restores the chat to it. Keep it short.
ui-timeline-restore = Restaurar

# The tooltip of Restore on a diff summary's head: what the press does to the files.
ui-timeline-restore-tip = Devolver los archivos al estado anterior a este turno

# A branchable prompt's action. Keep it short.
ui-timeline-branch = Crear una rama desde aquí

# The tooltip of a prompt's branch action: what the press makes.
ui-timeline-branch-tip = Crear una rama desde aquí: una rama de sesión nueva que conserva el chat hasta este mensaje

# The accessible description of a prompt's branch action.
ui-timeline-branch-description = Abre una rama de sesión en una pestaña nueva y conserva el chat hasta este mensaje

# Shown when a Session branch didn't open, before the reason.
ui-timeline-branch-failed = No se pudo crear una rama desde aquí

# Asks again for a Session branch that didn't open. Keep it short.
ui-timeline-try-again = Reintentar

# The tooltip and accessible name of a control that focuses the chat tab called $title.
ui-timeline-focus-tab = Ir a { $title }
ui-timeline-open-in-tab = Abrir en una pestaña
ui-timeline-open-file-in-tab = Abrir { $path } en una pestaña

# What a Question the user left unanswered says in an answered-questions panel.
ui-timeline-no-answer = Sin respuesta

# A picture placeholder's reason when the file is gone.
ui-timeline-picture-no-file = El archivo no existe.

# A picture placeholder's reason when the picture is past the size caps.
ui-timeline-picture-too-large = Es demasiado grande para mostrar una vista previa.

# A picture placeholder's reason when the file doesn't decode.
ui-timeline-picture-unreadable = No se pudo leer como imagen.

# A picture placeholder's reason when what came back was a link, not a picture.
ui-timeline-picture-not-a-picture = El archivo no es una imagen.

# A shell call's whole line while it runs: "Running git status". $target is the command's name.
ui-timeline-shell-running = Ejecutando { $target }

# A shell call's whole line once done: "Ran git status". $target is the command's name.
ui-timeline-shell-ran = Ejecutó { $target }

# A shell call's whole line while it runs, when its command can't be summed up.
ui-timeline-shell-running-a-command = Ejecutando un comando

# A shell call's whole line once done, when its command can't be summed up.
ui-timeline-shell-ran-a-command = Ejecutó un comando
## Timeline: how the Session's tool calls, file tiles and sub-agent cards draw.

# Hover tip on an opened image read's picture preview; says what a click does.
ui-timeline-draw-open-picture = Abrir en tu visor de imágenes

# Small label over a sub-agent card's result when the sub-agent's call was refused; also over a tool line's refused result. Keep it to one word.
ui-timeline-draw-refused = Rechazado

# Small label over a sub-agent card's result when the call succeeded. Keep it to one word.
ui-timeline-draw-result = Resultado

# Small label on a tool line whose call the user stopped. Keep it to one word.
ui-timeline-draw-stopped = Detenido

# Tooltip of the chevron button on a file card that folds the first lines of the file away.
ui-timeline-draw-hide-first-lines = Ocultar primeras líneas

# Tooltip of the chevron button on a file card that unfolds the first lines of the file.
ui-timeline-draw-show-first-lines = Mostrar primeras líneas

# Label of the quiet button on an opened Markdown file's card while the source shows; it switches to the formatted view. Keep it short.
ui-timeline-draw-formatted = Con formato

# Tooltip of the "Formatted" button.
ui-timeline-draw-show-formatted = Mostrar con formato

# Label of the quiet button on an opened Markdown file's card while the formatted view shows; it switches to the source. Keep it short.
ui-timeline-draw-source = Código fuente

# Tooltip of the "Source" button.
ui-timeline-draw-show-source = Mostrar el código fuente

# Muted note under a file card's first lines, saying the card shows only the start of the file.
ui-timeline-draw-showing-start = Aquí se muestra el inicio. Abre el archivo para leerlo completo.
## Dictation: the microphone button, its status line and the speech-model download. Model picker: the composer's model chooser.

# Composer status line, before the first speech-model download. { $size } is the model's size, such as "503 MB".
ui-dictation-download-question = ¿Descargar el modelo de voz de { $size }? Se guarda en este equipo.

# The speech model's name in Settings. A product name; keep it as it is.
# Same as English.
ui-dictation-model-cohere = Cohere Transcribe 2 Nano

# The line under that name: every language the model hears.
ui-dictation-model-cohere-about = Árabe, chino, neerlandés, inglés, francés, alemán, griego, italiano, japonés, coreano, polaco, portugués, español y vietnamita.

# The other speech model's name in Settings. "Whisper" is a product name.
# Same as English.
ui-dictation-model-whisper = Whisper base

# The line under that name.
ui-dictation-model-whisper-about = Solo inglés.

# Status line while a recording is transcribed.
ui-dictation-transcribing = Transcribiendo…

# Status line while the microphone starts.
ui-dictation-starting = Activando el micrófono…

# Tooltip of the microphone button when another composer is dictating.
ui-dictation-tip-in-use = El dictado está activo en otro editor de mensajes

# Tooltip of the microphone button while recording. Enter is a key name.
ui-dictation-tip-finish = Terminar dictado (Enter)

# Tooltip of the microphone button while the microphone starts. Esc is a key name.
ui-dictation-tip-stop = Desactivar el micrófono (Esc)

# Tooltip of the microphone button when idle.
ui-dictation-tip-dictate = Dictar

# Button in the status line that dismisses the download question; keep it short.
ui-dictation-not-now = Ahora no

# Button in the status line that starts the speech-model download; keep it short.
ui-dictation-download = Descargar

# Status line while this composer downloads the speech model.
ui-dictation-downloading = Descargando el modelo de voz…

# Same, with progress. $progress is like "12 of 78 MB".
ui-dictation-downloading-progress = Descargando el modelo de voz… { $progress }

# Status line while another composer downloads the speech model.
ui-dictation-downloading-elsewhere = Ya se está descargando el modelo de voz…

# Same, with progress. $progress is like "12 of 78 MB".
ui-dictation-downloading-elsewhere-progress = Ya se está descargando el modelo de voz… { $progress }

# Button that stops the speech-model download; keep it short.
ui-dictation-cancel = Cancelar

# Status line while recording; the elapsed time follows it.
ui-dictation-listening = Escuchando

# Hint beside the recording time. Enter and Esc are key names.
ui-dictation-listening-keys = Enter termina · Esc cancela

# Tooltip of the button that closes a dictation error.
ui-dictation-close = Cerrar

# Download progress in megabytes. $downloaded and $total are whole numbers.
ui-dictation-progress = { $downloaded } de { $total } MB

# A size in megabytes. $megabytes is a whole number.
# Same as English.
ui-dictation-size = { $megabytes } MB

# Model picker: placeholder of the search field.
ui-model-picker-search = Buscar modelos

# Model picker: tooltip of the Favorites tab in the rail.
ui-model-picker-favorites = Favoritos

# Model picker: heading of the thinking-levels column.
ui-model-picker-thinking = Razonamiento

# Model picker: tag on a model's default thinking level; keep it short.
ui-model-picker-default = Predeterminado

# Model picker: title of the empty Favorites tab.
ui-model-picker-no-favorites = Todavía no hay favoritos

# Model picker: the line under the empty Favorites title.
ui-model-picker-no-favorites-line = Marca un modelo como favorito para que aparezca aquí.

# Model picker: shown in the levels column for a model without thinking levels.
ui-model-picker-no-levels = Este modelo no tiene niveles de razonamiento.

# Model picker footer: the normal-speed segment; keep it short.
ui-model-picker-standard = Estándar

# Model picker footer: the fast-mode segment; keep it short.
ui-model-picker-fast = Rápido

# Model picker: tooltip of an unstarred model's star.
ui-model-picker-star = Agregar a favoritos

# Model picker: tooltip of a starred model's star.
ui-model-picker-unstar = Quitar de favoritos

# Model picker: a Harness tab with no models yet. $harness is the Harness name.
ui-model-picker-no-models = Los modelos de { $harness } aparecen cuando se inicia

# Model picker: the list when the search matches nothing. $query is what the user typed.
ui-model-picker-no-match = Ningún modelo coincide con «{ $query }»
## Shared parts: Markdown chrome (charts, pictures, tables, code), command boxes, dialogs, composer frame

# Under a chart block whose JSON could not be drawn.
ui-markdown-chart-undrawn = No se pudo dibujar este gráfico.

# Chart toolbar button that switches to the numbers as a table; keep it short.
ui-markdown-chart-view-data = Ver datos

# Tooltip of the "View data" button.
ui-markdown-chart-view-data-tip = Mostrar los datos en una tabla

# Chart toolbar button, shown while the table is open, that goes back to the chart; keep it short.
ui-markdown-chart-view-chart = Ver gráfico

# Tooltip of the "View chart" button.
ui-markdown-chart-view-chart-tip = Volver a mostrar el gráfico

# Tooltip of the chart's copy button: copies the chart's numbers.
ui-markdown-chart-copy-data = Copiar los datos

# Tooltip of the chart's copy button right after it copied.
ui-markdown-chart-copied = Copiado

# Button on a picture placeholder that loads a picture from the web; keep it short.
ui-markdown-picture-load-image = Cargar imagen

# Placeholder text while a picture is on its way.
ui-markdown-picture-loading = Cargando…

# Tooltip of the play button over a video preview: opens the video in the user's player.
ui-markdown-picture-play = Reproducir en tu reproductor de video

# Tooltip of a picture preview: opens the file in the user's image viewer.
ui-markdown-picture-open = Abrir en tu visor de imágenes

# Placeholder reason when the app draws no pictures from the web or files.
ui-markdown-media-not-shown = Las imágenes aún no se muestran aquí.

# Tooltip of a table's copy button right after it copied.
ui-markdown-table-copied = Copiado

# Tooltip of a table's copy button: copies the table as Markdown.
ui-markdown-table-copy = Copiar tabla

# Label and tooltip of a code block's copy button right after it copied; keep it short.
ui-markdown-code-copied = Copiado

# Tooltip of a code block's copy button.
ui-markdown-code-copy = Copiar código

# Tooltip of the copy icon inside a box that holds a terminal command.
ui-commands-copy-command = Copiar comando

# Tooltip of the copy icon inside a box that holds a short code, such as a one-time sign-in code.
ui-commands-copy-code = Copiar código

# Italic note under a warning when a question was left without an answer.
ui-parts-no-answer = Sin respuesta

# Tooltip of a dialog's close button.
ui-dialog-close = Cerrar

# Hint the composer frame shows while files are dragged over it.
ui-composer-drop = Soltar para adjuntar

# Text of a dialog's Cancel button. Keep it short.
ui-dialog-cancel = Cancelar

# A Connector's setting: the agent uses it. Keep it short.
ui-setting-allowed = Permitido

# A Connector's setting: every call asks first. Keep it short.
ui-setting-ask-first = Preguntar primero

# A Connector's setting: the agent doesn't get it. Keep it short.
ui-setting-off = Desactivado

# The Sandboxed Access level's name. Keep it short.
ui-access-sandboxed = Acceso aislado

# The Folder access Access level's name. Keep it short.
ui-access-folder-access = Acceso a carpetas

# The Home access Access level's name. Keep it short.
ui-access-home-access = Acceso a la carpeta personal

# The Full access Access level's name. Keep it short.
ui-access-full-access = Acceso completo

# The Browser control Grant's name. Keep it short.
ui-grant-browser-control = Control del navegador

# The Computer use Grant's name. Keep it short.
ui-grant-computer-use = Uso del equipo

# A thinking level's name: Low. Keep it short.
ui-thinking-low = Bajo

# A thinking level's name: Medium. Keep it short.
ui-thinking-medium = Medio

# A thinking level's name: High. Keep it short.
ui-thinking-high = Alto

# A thinking level's name: Extra high. Keep it short.
ui-thinking-extra-high = Muy alto

# A thinking level's name: Max. Keep it short.
ui-thinking-max = Máximo

## About's trade mark row.

# The row's label in About. Keep it short.
ui-trade-mark-label = Marca

# The row's value. $number is the mark's number in the EU register, $owner its owner's name. Name the EU, and never use the ® symbol.
ui-trade-mark-notice = Ensemblr es una marca de la Unión Europea (n.º { $number }) registrada a nombre de { $owner }.

# Why signing in to Claude Code failed. `claude auth login` is a command: keep it as it is.
# Its program, $program, is in none of the $directories directories searched.
ui-claude-sign-in-not-found = { $directories ->
    [one] No se encontró { $program } en { $directories } directorio.
   *[other] No se encontró { $program } en { $directories } directorios.
}
# Its program, the file $program, couldn't be started. $detail is the system's own message.
ui-claude-sign-in-not-launched = No se pudo ejecutar { $program }: { $detail }
# It ended with an exit code, having printed $said last.
ui-claude-sign-in-exited-saying = El inicio de sesión no se completó. Inténtalo de nuevo. (claude auth login, código de salida { $code }: { $said })
# It ended with an exit code and printed nothing.
ui-claude-sign-in-exited = El inicio de sesión no se completó. Inténtalo de nuevo. (claude auth login, código de salida { $code })
# It was stopped, having printed $said last.
ui-claude-sign-in-stopped-saying = El inicio de sesión no se completó. Inténtalo de nuevo. (claude auth login se detuvo: { $said })
# It was stopped and had printed nothing.
ui-claude-sign-in-stopped = El inicio de sesión no se completó. Inténtalo de nuevo. (claude auth login se detuvo)
# Nobody finished in the browser in time.
ui-claude-sign-in-timed-out = { $minutes ->
    [one] Nadie completó el inicio de sesión en { $minutes } minuto, así que se dejó de esperar.
   *[other] Nadie completó el inicio de sesión en { $minutes } minutos, así que se dejó de esperar.
}
# Ensemblr can't tell how it ended. $detail is the system's own message.
ui-claude-sign-in-lost-track = Se perdió el seguimiento del inicio de sesión: { $detail }
