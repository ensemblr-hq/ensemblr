## The Automation editor: its header, tabs, Trigger, Settings, Connectors and Run history, and the lines the sidebar shows for an Automation.

## Header and tabs

# The tag beside the Trigger line while the Trigger is armed. Keep it short.
automations-standing-listening = En espera de eventos
# The tag while the Trigger is turned on but can't fire. Keep it short.
automations-standing-not-listening = Sin escuchar eventos
# The tag, and the sidebar's second line, for an Automation that is turned off.
automations-disabled = Desactivada
# The editor's name field, empty.
automations-name-placeholder = Ponle un nombre a esta automatización
# The Prompt tab's editor, empty.
automations-prompt-placeholder = ¿Qué debe hacer el agente en cada ejecución?
# The label of the switch that turns a saved Automation on and off.
automations-header-enabled = Activada
# The switch's tooltip while the Automation is on.
automations-header-enabled-tip-on = Pausar el activador. «Ejecutar ahora» sigue disponible.
# The switch's tooltip while the Automation is off.
automations-header-enabled-tip-off = Permitir que el activador vuelva a iniciar ejecuciones
# The header's button that starts a Run at once. Keep it short.
automations-header-run-now = Ejecutar ahora
# The header's Save button. Keep it short.
automations-header-save = Guardar
# The tooltip of the header's Delete button.
automations-header-delete-tip = Eliminar esta automatización
# Shown in the header's line while the saved Automation has edits not yet saved.
automations-header-unsaved = Cambios sin guardar
# The header's line after the Trigger, naming when the last Run was. $when is a span such as "2 h ago".
automations-header-last-run = Última ejecución: { $when }
# A part of the header's line that follows the Trigger, set off by a dot. $text is the part, such as the last Run or where Runs happen.
# Same as English.
automations-header-dotted = · { $text }

automations-header-runs-every = Se ejecuta en todos los equipos
automations-header-runs-on = Se ejecuta en { $machines }
automations-run-now-asked = Se pidió a { $machines } que la ejecute.
# A tab's name. Keep it short.
automations-tab-prompt = Instrucciones
# A tab's name. Keep it short.
automations-tab-settings = Configuración
# A tab's name. Keep it short.
automations-tab-connectors = Conectores
# A tab's name. Keep it short.
automations-tab-runs = Ejecuciones

## Run now tooltips

# The Run now tooltip when this Machine isn't one of the ones that run the Automation. $machines is a list of Machine names.
automations-run-now-elsewhere = Iniciar una ejecución en { $machines }
# The Run now tooltip when the form has edits not yet saved.
automations-run-now-saved = Iniciar una ejecución de la versión guardada
# The Run now tooltip.
automations-run-now-plain = Iniciar una ejecución sin esperar al activador

## The header's line about the Trigger

# The header's line for a schedule: the schedule in words, then when it next runs. $words is such as "Every weekday at 09:00", $next such as "Next Run tomorrow at 09:00, in 14 h.".
# Same as English.
automations-header-schedule = { $words }. { $next }
# The header's line for a schedule that is still empty.
automations-header-no-schedule = Todavía no hay una programación.
# The header's line for a schedule the daemon can't read.
automations-header-bad-schedule = Concierge no puede leer esta programación.
# The header's line for a Watched Folder Trigger with no Folder chosen.
automations-header-no-folder = Aún no hay ninguna carpeta para supervisar.
# The header's line for a Watched Folder Trigger. $name is the Folder's name.
automations-header-next-folder = Próxima ejecución: cuando cambie algo en { $name }
# The header's line for a Local webhook Trigger.
automations-header-next-webhook = Próxima ejecución: cuando se llame a su webhook
# The header's line for a Login or wake Trigger.
automations-header-next-login = Próxima ejecución: al iniciar sesión o reactivar el equipo
# The header's line for a Terminal command Trigger. $command is the command to type.
automations-header-next-terminal = Próxima ejecución: al ejecutar «{ $command }» en una terminal
# The header's line for a turned-off Automation. $kind is the Trigger's kind, $off the sentence saying nothing starts.
# Same as English.
automations-header-off = { $kind }. { $off }

## Schedules in words

# What a turned-off Automation's schedule says instead of its next Run.
automations-turned-off = Está desactivada: no se iniciará ninguna ejecución hasta que la actives.
# What a schedule that never matches again says.
automations-never-again = No hay fechas futuras que coincidan con esta programación.
# The next Run of a schedule. $when is such as "tomorrow at 09:00", $span such as "in 14 h".
automations-next-run-in = Próxima ejecución: { $when }, { $span }.
# A time today. $time is such as "09:00".
automations-when-today = hoy a las { $time }
# A time tomorrow. $time is such as "09:00".
automations-when-tomorrow = mañana a las { $time }
# A time on a later day. $day is a weekday or a date, such as "Monday" or "1 January 2027". $time is such as "09:00".
automations-when-day = { $day } a las { $time }
# How far a time is from now, ahead. $count is a number of minutes.
automations-in-minutes = dentro de { $count } min
# How far a time is from now, behind. $count is a number of minutes.
automations-minutes-ago = hace { $count } min
# How far a time is from now, ahead. $count is a number of hours.
automations-in-hours = dentro de { $count } h
# How far a time is from now, behind. $count is a number of hours.
automations-hours-ago = hace { $count } h
# How far a time is from now, ahead. $count is a number of days.
automations-in-days = dentro de { $count } d
# How far a time is from now, behind. $count is a number of days.
automations-days-ago = hace { $count } d
# A time less than a minute ahead.
automations-in-under-a-minute = en menos de un minuto
# A time less than a minute behind.
automations-just-now = ahora mismo

## Kinds of Trigger

# A kind of Trigger, on its button and in the Run history. Keep it short.
automations-trigger-schedule = Programación
# A kind of Trigger. Keep it short.
automations-trigger-watched-folder = Carpeta supervisada
# A kind of Trigger. Keep it short.
automations-trigger-local-webhook = Webhook local
# A kind of Trigger. Keep it short.
automations-trigger-login-or-wake = Inicio de sesión o reactivación
# A kind of Trigger. Keep it short.
automations-trigger-terminal-command = Comando de terminal
# What the Run history calls a Run the user started with Run now.
automations-cause-run-now = Ejecutar ahora

## Why a form can't be saved

# The error under an empty name.
automations-error-blank-name = Ponle un nombre a la automatización.
# The error under an empty prompt.
automations-error-blank-prompt = Indica qué debe hacer el agente en cada ejecución.
# The error under an empty schedule.
automations-error-blank-schedule = Escribe una programación, como 0 9 * * MON para los lunes a las { $time }.
# The error under a schedule the app can't read. $why says what is wrong.
automations-error-bad-schedule = Concierge no puede leer esta programación: { $why }.

automations-schedule-fault-blank = está en blanco
automations-schedule-fault-fields = tiene { $count ->
        [one] una parte
       *[other] { $count } partes
    }, no las cinco de minuto, hora, día del mes, mes y día de la semana
# The error under a Watched Folder Trigger with no Folder.
automations-error-no-watched-folder = Elige la carpeta que se supervisará.
# The error under a watched Folder that isn't a full path.
automations-error-relative-watched-folder = La ruta de la carpeta supervisada debe ser completa y empezar por /.
# The error under the Machines row when every Machine is switched off.
automations-error-no-machines = Elige al menos un equipo en el que se ejecutará.
# A field's name inside a sentence, with its article.
automations-field-name = el nombre
# A field's name inside a sentence, with its article.
automations-field-prompt = las instrucciones
# A field's name inside a sentence, with its article.
automations-field-schedule = la programación
# A field's name inside a sentence, with its article.
automations-field-watched-folder = la carpeta supervisada
# A field's name inside a sentence, with its article.
automations-field-machines = los equipos
# Joins a list of field names with the last one. $rest is the earlier names joined by commas, $last the last name.
automations-join-and = { $rest } y { $last }
# The separator between the earlier names in a list.
# Same as English.
automations-join-comma = {", "}
# What the form says over its fields when Save is refused. $fields is such as "the Prompt and the Schedule".
automations-refusal = Aún no se puede guardar. Revisa { $fields }.

## The sidebar's lines and the Run history's rows

# The sidebar's line for an Automation whose Trigger can't fire. Keep it short.
automations-wont-start = Sin inicio automático
# The sidebar's line for an Automation in a Project. $project is the Project's name, $state the line that would show without it.
# Same as English.
automations-summary-with-project = { $project } · { $state }
# The sidebar's line for a schedule. $when is such as "in 2 h".
automations-next-run = Próxima ejecución: { $when }
# The sidebar's line for a Watched Folder Trigger. $name is the Folder's name.
automations-watching = Supervisando { $name }
# What the Run history says for a Run with no title yet.
automations-untitled-run = Sin título
# What the Run history says for a Run whose Task was deleted.
automations-task-deleted = Tarea eliminada
# What the question before deleting an Automation says goes with it.
automations-deletion-note = También se eliminará su activador. Las ejecuciones se conservan como tareas.
# The question before deleting an Automation. $name is its name.
automations-deletion-question = ¿Eliminar la automatización «{ $name }»?
# What deleting a Task adds to its question when the Task is a Run. $automation is the Automation's name.
automations-run-deletion-note = Esta tarea es una ejecución de { $automation }. El historial conserva la ejecución sin su conversación.
# The Run history's detail under a Run's title. $cause is what started it, $started when.
# Same as English.
automations-history-cause-started = { $cause } · { $started }

## Prompt tab

# The count of lines under the prompt.
automations-line-count = { $count ->
    [one] { $count } línea
   *[other] { $count } líneas
}
# What the foot of the Prompt tab says while the prompt is open in the user's own editor.
automations-prompt-open-elsewhere = Ábrelo en tu editor. Cuando lo guardes allí, los cambios aparecerán aquí.
# The button that opens the prompt in the user's Markdown app. Keep it short.
automations-prompt-open-in-editor = Abrir en el editor
# The tooltip of that button.
automations-prompt-open-in-editor-tip = Editar en tu aplicación de Markdown
# The button that turns the formatted prompt into its editor. Keep it short.
automations-prompt-edit = Editar
# The tooltip of that button.
automations-prompt-edit-tip = Editar el Markdown
# The button that turns the editor back into the formatted prompt. Keep it short.
automations-prompt-read = Leer
# The tooltip of that button.
automations-prompt-read-tip = Leer con formato

## Settings tab: Trigger

# The Trigger section's title.
automations-trigger-title = Activador
# The Trigger section's line.
automations-trigger-line = Cuándo se ejecuta esta automatización por sí sola. «Ejecutar ahora» siempre está disponible.
# The note under a Login or wake Trigger.
automations-trigger-login-note = Se inicia una ejecución cuando inicias sesión o cuando el equipo sale de la suspensión.
# The hint above the cron field. The text in backticks is a cron line and stays as it is.
automations-trigger-cron-hint = Minuto, hora, día del mes, mes y día de la semana. `0 9 * * 1-5` indica los días laborables a las { $time }.
# The label of the schedule field.
automations-field-schedule-label = Programación
# The button that shows or hides the cron field.
automations-schedule-advanced = Avanzado: cron
# A day of the week on the schedule's picker. Keep it to three letters or fewer.
automations-day-mon = Lun
# A day of the week on the schedule's picker. Keep it short.
automations-day-tue = Mar
# A day of the week on the schedule's picker. Keep it short.
automations-day-wed = Mié
# A day of the week on the schedule's picker. Keep it short.
automations-day-thu = Jue
# A day of the week on the schedule's picker. Keep it short.
automations-day-fri = Vie
# A day of the week on the schedule's picker. Keep it short.
automations-day-sat = Sáb
# A day of the week on the schedule's picker. Keep it short.
automations-day-sun = Dom
# The word between the days and the time on the schedule's picker, as in "Mon Tue at 09:00". Keep it short.
automations-schedule-at = a las
# The tooltip of the hour menu.
automations-schedule-hour = Hora
# The tooltip of the minute menu.
automations-schedule-minute = Minuto
# Shown instead of the picker when the schedule needs more than days and a time.
automations-schedule-cron-only = Edita la programación en cron abajo. Requiere más que días y una hora.
# The button that goes back to the days and time picker.
automations-schedule-simple = Elegir días y hora
# The label of the watched Folder field.
automations-watched-label = Carpeta supervisada
# The hint under that label.
automations-watched-hint = Se inicia una ejecución cuando cambia algo en esta carpeta.
# What the field says before a Folder is chosen.
automations-watched-none = Sin carpeta seleccionada
# The button that changes the watched Folder.
automations-watched-change = Cambiar carpeta
# The button that chooses the watched Folder.
automations-watched-choose = Elegir carpeta
# The note where the webhook's URL and secret will be, while the Automation is unsaved.
automations-webhook-unsaved = Guarda la automatización para obtener la URL y el secreto del webhook.
# The label of the webhook's URL field.
# Same as English.
automations-webhook-url = URL
# The hint under that label.
automations-webhook-url-hint = Llámalo desde este equipo con POST.
# The label of the webhook's secret field.
automations-webhook-secret = Secreto
# The hint under that label. The text in backticks is a header and stays as it is.
automations-webhook-secret-hint = Inclúyelo como `Authorization: Bearer <secret>`. Las llamadas sin el secreto se rechazan.
# The button that replaces the webhook's secret.
automations-webhook-rotate = Crear un secreto
# The tooltip of that button.
automations-webhook-rotate-tip = El secreto anterior deja de funcionar
# The label of the terminal command field.
automations-command-label = Comando
# The hint under that label.
automations-command-hint = Ejecútalo en una terminal después de guardar la automatización.
# The tooltip of the button that copies the webhook's URL.
automations-copy-url = Copiar la URL
# The tooltip of the button that copies the webhook's secret.
automations-copy-secret = Copiar el secreto
# The tooltip of the button that copies the terminal command.
automations-copy-command = Copiar el comando

## Settings tab: Project, Folders, Access

# A Project's row label, and the menu's choice for no Project.
automations-where-project = Proyecto
# The line under that label.
automations-where-project-line = Cada ejecución incluye sus instrucciones, su memoria y sus carpetas.
# The Project's picker when no Project is chosen.
automations-no-project = Sin proyecto
# The Folders row's label.
automations-where-folders = Carpetas
# The line under that label.
automations-where-folders-line = Cada ejecución recibe estas carpetas además de las del proyecto.
# The button that adds a Folder.
automations-add-folder = Agregar carpeta
# The section's title.
automations-where-title = Proyecto y carpetas
# The section's line.
automations-where-line = Con qué trabaja cada ejecución.
# A Folder chip's tooltip line for a Folder that comes from the Project. $name is the Project's name.
automations-folder-from-project = Del proyecto { $name }
# The tooltip of the button that takes a Folder off the Automation.
automations-remove-folder-tip = Quitar esta carpeta
# The Access level row's label.
automations-access-level = Nivel de acceso
# The Approval mode row's label.
automations-approval-mode = Modo de aprobación
# The section's title.
automations-access-title = Acceso
# The section's line.
automations-access-line = Hasta dónde llega cada ejecución y si pide permiso antes de actuar.
# The section's title.
automations-grants-title = Autorizaciones
# The section's line.
automations-grants-line = A qué puede acceder cada ejecución más allá de su nivel de acceso.

## Settings tab: Account and Machines

# The Account row's label and its section's title.
automations-account-title = Cuenta
# The line under the Account row.
automations-account-line = Dónde se sincroniza la automatización junto con sus ejecuciones. Después de guardarla, puedes usar «Mover a otra cuenta» en su menú.
# The Machines section's title.
automations-machines-title = Equipos
# The section's line.
automations-machines-line = Dónde se dispara el activador y se realiza cada ejecución.
# The row of the switch that runs the Automation on every Machine.
automations-machines-every = Todos los equipos
# The line under the every-Machine switch while it is on. $machines is a list of Machine names.
automations-every-note-on = Se ejecuta en { $machines } y en cualquier equipo que inicie sesión más adelante. En cada equipo, el activador se dispara por separado.
# The line under the every-Machine switch while it is off.
automations-every-note-off = También puedes limitarla a los equipos activados abajo. En cada equipo, el activador se dispara por separado.
# The line under this Machine's name.
automations-machine-this = Este equipo.
# The line under a Machine that was picked but isn't signed in to the Account any more.
automations-machine-signed-out = Ya no tiene una sesión abierta en la cuenta.

## Connectors tab

# The Connectors section's title.
automations-connectors-title = Conectores
# The note under a new Automation's Connectors.
automations-connectors-unsaved-note = Se incluyen al guardar la automatización.

## Runs tab

# The Run history's title.
automations-history-title = Historial de ejecuciones
# The line under that title.
automations-history-line = Elige una ejecución para abrir su tarea. La ejecución permanece aquí aunque elimines la tarea.
# What the history says before there is a Run.
automations-history-no-runs = Todavía no hay ejecuciones. Selecciona «Ejecutar ahora» para probar la automatización.
# What the history says when the daemon didn't give its Runs.
automations-history-runs-failed = No se pudieron leer las ejecuciones.
# The button that reads the Runs again.
automations-history-try-again = Reintentar
# What the history says while the Automation isn't saved.
automations-history-not-saved = Las ejecuciones aparecen aquí después de guardar la automatización.
# A Run's state, in the tag beside its title in the Run history.
automations-run-state-running = En ejecución
automations-run-state-awaiting-approval = En espera de aprobación
automations-run-state-awaiting-answer = En espera de respuesta
automations-run-state-completed = Completada
automations-run-state-failed = Falló
automations-run-state-interrupted = Interrumpida

# A schedule that runs every few minutes, all day. $step is the number of minutes.
automations-words-minutes = { $step ->
    [1] Cada minuto
   *[other] Cada { $step } minutos
}
# A schedule that runs every few hours. $step is the number of hours, $minute the minute past the hour, $past that minute with two digits, such as "05".
automations-words-hours = { $step ->
    [1] Cada hora
   *[other] Cada { $step } horas
} { $minute ->
    [0] en punto
   *[other] en el minuto { $past }
}
# A schedule that runs every day. $times is the time or times as the system writes them, such as "09:00 and 17:00".
automations-words-daily = Todos los días a las { $times }
# A schedule that runs Monday to Friday. $times is such as "09:00".
automations-words-working-days = De lunes a viernes a las { $times }
# A schedule that runs on some weekdays. $days is such as "Monday and Friday", $times such as "09:00".
automations-words-weekly = Cada { $days } a las { $times }
# A schedule that runs on one day of every month. $day is the day of the month, $times such as "09:00".
automations-words-monthly = Cada mes, el día { $day } a las { $times }
# A schedule that runs on one day of every year. $day is the day of the month, $month the month from 1 to 12, $times such as "09:00".
automations-words-yearly = Cada año, el { $day } de { $month ->
    [1] enero
    [2] febrero
    [3] marzo
    [4] abril
    [5] mayo
    [6] junio
    [7] julio
    [8] agosto
    [9] septiembre
    [10] octubre
    [11] noviembre
   *[12] diciembre
} a las { $times }
# A schedule with no sentence of its own. $cron is its cron expression.
automations-words-custom = Programación personalizada: { $cron }
# A weekday inside a sentence: "Every Monday", "Next Run Monday at 09:00". $day is the weekday, 0 for Sunday.
automations-weekday = { $day ->
    [1] lunes
    [2] martes
    [3] miércoles
    [4] jueves
    [5] viernes
    [6] sábado
   *[0] domingo
}
