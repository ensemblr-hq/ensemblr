## The Automation editor: its header, tabs, Trigger, Settings, Connectors and Run history, and the lines the sidebar shows for an Automation.

## Header and tabs

# The tag beside the Trigger line while the Trigger is armed. Keep it short.
automations-standing-listening = In ascolto
# The tag while the Trigger is turned on but can't fire. Keep it short.
automations-standing-not-listening = Non in ascolto
# The tag, and the sidebar's second line, for an Automation that is turned off.
automations-disabled = Disattivata
# The editor's name field, empty.
automations-name-placeholder = Dai un nome all’automazione
# The Prompt tab's editor, empty.
automations-prompt-placeholder = Cosa deve fare l’agente a ogni esecuzione?
# The label of the switch that turns a saved Automation on and off.
automations-header-enabled = Attivata
# The switch's tooltip while the Automation is on.
automations-header-enabled-tip-on = Sospendi l’evento di avvio. «Esegui ora» resta disponibile.
# The switch's tooltip while the Automation is off.
automations-header-enabled-tip-off = Riattiva le esecuzioni all’evento di avvio
# The header's button that starts a Run at once. Keep it short.
automations-header-run-now = Esegui ora
# The header's Save button. Keep it short.
automations-header-save = Salva
# The tooltip of the header's Delete button.
automations-header-delete-tip = Elimina questa automazione
# Shown in the header's line while the saved Automation has edits not yet saved.
automations-header-unsaved = Modifiche non salvate
# The header's line after the Trigger, naming when the last Run was. $when is a span such as "2 h ago".
automations-header-last-run = Ultima esecuzione { $when }
# A part of the header's line that follows the Trigger, set off by a dot. $text is the part, such as the last Run or where Runs happen.
# Same as English.
automations-header-dotted = · { $text }

automations-header-runs-every = Viene eseguita su tutte le macchine
automations-header-runs-on = Viene eseguita su { $machines }
automations-run-now-asked = Richiesta di esecuzione inviata a { $machines }.
# A tab's name. Keep it short.
# Same as English.
automations-tab-prompt = Prompt
# A tab's name. Keep it short.
automations-tab-settings = Impostazioni
# A tab's name. Keep it short.
automations-tab-connectors = Connettori
# A tab's name. Keep it short.
automations-tab-runs = Esecuzioni

## Run now tooltips

# The Run now tooltip when this Machine isn't one of the ones that run the Automation. $machines is a list of Machine names.
automations-run-now-elsewhere = Avvia un’esecuzione su { $machines }
# The Run now tooltip when the form has edits not yet saved.
automations-run-now-saved = Avvia un’esecuzione della versione salvata
# The Run now tooltip.
automations-run-now-plain = Avvia un’esecuzione senza attendere l’evento di avvio

## The header's line about the Trigger

# The header's line for a schedule: the schedule in words, then when it next runs. $words is such as "Every weekday at 09:00", $next such as "Next Run tomorrow at 09:00, in 14 h.".
# Same as English.
automations-header-schedule = { $words }. { $next }
# The header's line for a schedule that is still empty.
automations-header-no-schedule = Nessuna pianificazione.
# The header's line for a schedule the daemon can't read.
automations-header-bad-schedule = Concierge non riesce a leggere la pianificazione.
# The header's line for a Watched Folder Trigger with no Folder chosen.
automations-header-no-folder = Nessuna cartella monitorata.
# The header's line for a Watched Folder Trigger. $name is the Folder's name.
automations-header-next-folder = Prossima esecuzione: quando cambia qualcosa in { $name }
# The header's line for a Local webhook Trigger.
automations-header-next-webhook = Prossima esecuzione: alla chiamata del webhook
# The header's line for a Login or wake Trigger.
automations-header-next-login = Prossima esecuzione: all’accesso o al risveglio del computer
# The header's line for a Terminal command Trigger. $command is the command to type.
automations-header-next-terminal = Prossima esecuzione: quando esegui «{ $command }» in un terminale
# The header's line for a turned-off Automation. $kind is the Trigger's kind, $off the sentence saying nothing starts.
# Same as English.
automations-header-off = { $kind }. { $off }

## Schedules in words

# What a turned-off Automation's schedule says instead of its next Run.
automations-turned-off = L’automazione è disattivata. Le esecuzioni riprenderanno quando la riattivi.
# What a schedule that never matches again says.
automations-never-again = Nessuna data futura corrisponde alla pianificazione.
# The next Run of a schedule. $when is such as "tomorrow at 09:00", $span such as "in 14 h".
automations-next-run-in = Prossima esecuzione { $when }, { $span }.
# A time today. $time is such as "09:00".
automations-when-today = oggi alle { $time }
# A time tomorrow. $time is such as "09:00".
automations-when-tomorrow = domani alle { $time }
# A time on a later day. $day is a weekday or a date, such as "Monday" or "1 January 2027". $time is such as "09:00".
automations-when-day = { $day } alle { $time }
# How far a time is from now, ahead. $count is a number of minutes.
automations-in-minutes = tra { $count } min
# How far a time is from now, behind. $count is a number of minutes.
automations-minutes-ago = { $count } min fa
# How far a time is from now, ahead. $count is a number of hours.
automations-in-hours = tra { $count } h
# How far a time is from now, behind. $count is a number of hours.
automations-hours-ago = { $count } h fa
# How far a time is from now, ahead. $count is a number of days.
automations-in-days = tra { $count } g
# How far a time is from now, behind. $count is a number of days.
automations-days-ago = { $count } g fa
# A time less than a minute ahead.
automations-in-under-a-minute = tra meno di un minuto
# A time less than a minute behind.
automations-just-now = proprio ora

## Kinds of Trigger

# A kind of Trigger, on its button and in the Run history. Keep it short.
automations-trigger-schedule = Pianificazione
# A kind of Trigger. Keep it short.
automations-trigger-watched-folder = Cartella monitorata
# A kind of Trigger. Keep it short.
automations-trigger-local-webhook = Webhook locale
# A kind of Trigger. Keep it short.
automations-trigger-login-or-wake = Accesso o risveglio
# A kind of Trigger. Keep it short.
automations-trigger-terminal-command = Comando da terminale
# What the Run history calls a Run the user started with Run now.
automations-cause-run-now = Esegui ora

## Why a form can't be saved

# The error under an empty name.
automations-error-blank-name = Dai un nome all’automazione.
# The error under an empty prompt.
automations-error-blank-prompt = Scrivi cosa deve fare l’agente a ogni esecuzione.
# The error under an empty schedule.
automations-error-blank-schedule = Inserisci una pianificazione. Ad esempio 0 9 * * MON per il lunedì alle { $time }.
# The error under a schedule the app can't read. $why says what is wrong.
automations-error-bad-schedule = Concierge non riesce a leggere la pianificazione: { $why }.

automations-schedule-fault-blank = è vuota
automations-schedule-fault-fields = ha { $count ->
        [one] una parte
       *[other] { $count } parti
    }, non le cinque di minuto, ora, giorno del mese, mese e giorno della settimana
# The error under a Watched Folder Trigger with no Folder.
automations-error-no-watched-folder = Scegli la cartella da monitorare.
# The error under a watched Folder that isn't a full path.
automations-error-relative-watched-folder = Il percorso della cartella monitorata deve essere completo e iniziare con /.
# The error under the Machines row when every Machine is switched off.
automations-error-no-machines = Scegli almeno una macchina su cui eseguire l’automazione.
# A field's name inside a sentence, with its article.
automations-field-name = il nome
# A field's name inside a sentence, with its article.
automations-field-prompt = il prompt
# A field's name inside a sentence, with its article.
automations-field-schedule = la pianificazione
# A field's name inside a sentence, with its article.
automations-field-watched-folder = la cartella monitorata
# A field's name inside a sentence, with its article.
automations-field-machines = le macchine
# Joins a list of field names with the last one. $rest is the earlier names joined by commas, $last the last name.
automations-join-and = { $rest } e { $last }
# The separator between the earlier names in a list.
# Same as English.
automations-join-comma = {", "}
# What the form says over its fields when Save is refused. $fields is such as "the Prompt and the Schedule".
automations-refusal = Impossibile salvare. Controlla { $fields }.

## The sidebar's lines and the Run history's rows

# The sidebar's line for an Automation whose Trigger can't fire. Keep it short.
automations-wont-start = Avvio solo manuale
# The sidebar's line for an Automation in a Project. $project is the Project's name, $state the line that would show without it.
# Same as English.
automations-summary-with-project = { $project } · { $state }
# The sidebar's line for a schedule. $when is such as "in 2 h".
automations-next-run = Prossima esecuzione { $when }
# The sidebar's line for a Watched Folder Trigger. $name is the Folder's name.
automations-watching = Monitoraggio di { $name }
# What the Run history says for a Run with no title yet.
automations-untitled-run = Senza titolo
# What the Run history says for a Run whose Task was deleted.
automations-task-deleted = Attività eliminata
# What the question before deleting an Automation says goes with it.
automations-deletion-note = L’evento di avvio verrà eliminato. Le esecuzioni resteranno disponibili come attività.
# The question before deleting an Automation. $name is its name.
automations-deletion-question = Eliminare l’automazione «{ $name }»?
# What deleting a Task adds to its question when the Task is a Run. $automation is the Automation's name.
automations-run-deletion-note = Questa attività è un’esecuzione di { $automation }. La cronologia conserva l’esecuzione senza la conversazione.
# The Run history's detail under a Run's title. $cause is what started it, $started when.
# Same as English.
automations-history-cause-started = { $cause } · { $started }

## Prompt tab

# The count of lines under the prompt.
automations-line-count = { $count ->
    [one] { $count } riga
   *[other] { $count } righe
}
# What the foot of the Prompt tab says while the prompt is open in the user's own editor.
automations-prompt-open-elsewhere = Apri nell’editor. Al salvataggio, le modifiche compaiono qui.
# The button that opens the prompt in the user's Markdown app. Keep it short.
automations-prompt-open-in-editor = Apri nell’editor
# The tooltip of that button.
automations-prompt-open-in-editor-tip = Modifica nell’app Markdown
# The button that turns the formatted prompt into its editor. Keep it short.
automations-prompt-edit = Modifica
# The tooltip of that button.
automations-prompt-edit-tip = Modifica il testo Markdown
# The button that turns the editor back into the formatted prompt. Keep it short.
automations-prompt-read = Leggi
# The tooltip of that button.
automations-prompt-read-tip = Leggi il testo formattato

## Settings tab: Trigger

# The Trigger section's title.
automations-trigger-title = Evento di avvio
# The Trigger section's line.
automations-trigger-line = Quando l’automazione parte da sola. «Esegui ora» funziona sempre.
# The note under a Login or wake Trigger.
automations-trigger-login-note = Un’esecuzione parte quando accedi o quando il computer si riattiva.
# The hint above the cron field. The text in backticks is a cron line and stays as it is.
automations-trigger-cron-hint = Minuto, ora, giorno del mese, mese e giorno della settimana. `0 9 * * 1-5` indica tutti i giorni feriali alle { $time }.
# The label of the schedule field.
automations-field-schedule-label = Pianificazione
# The button that shows or hides the cron field.
automations-schedule-advanced = Avanzate: cron
# A day of the week on the schedule's picker. Keep it to three letters or fewer.
automations-day-mon = Lun
# A day of the week on the schedule's picker. Keep it short.
automations-day-tue = Mar
# A day of the week on the schedule's picker. Keep it short.
automations-day-wed = Mer
# A day of the week on the schedule's picker. Keep it short.
automations-day-thu = Gio
# A day of the week on the schedule's picker. Keep it short.
automations-day-fri = Ven
# A day of the week on the schedule's picker. Keep it short.
automations-day-sat = Sab
# A day of the week on the schedule's picker. Keep it short.
automations-day-sun = Dom
# The word between the days and the time on the schedule's picker, as in "Mon Tue at 09:00". Keep it short.
automations-schedule-at = alle
# The tooltip of the hour menu.
automations-schedule-hour = Ora
# The tooltip of the minute menu.
automations-schedule-minute = Minuto
# Shown instead of the picker when the schedule needs more than days and a time.
automations-schedule-cron-only = Modifica la pianificazione nel campo cron qui sotto. Richiede parametri oltre a giorni e orario.
# The button that goes back to the days and time picker.
automations-schedule-simple = Scegli giorni e orario
# The label of the watched Folder field.
automations-watched-label = Cartella monitorata
# The hint under that label.
automations-watched-hint = Un’esecuzione parte quando cambia qualcosa nella cartella.
# What the field says before a Folder is chosen.
automations-watched-none = Nessuna cartella scelta
# The button that changes the watched Folder.
automations-watched-change = Cambia cartella
# The button that chooses the watched Folder.
automations-watched-choose = Scegli cartella
# The note where the webhook's URL and secret will be, while the Automation is unsaved.
automations-webhook-unsaved = Salva l’automazione per ottenere l’URL e il segreto del webhook.
# The label of the webhook's URL field.
# Same as English.
automations-webhook-url = URL
# The hint under that label.
automations-webhook-url-hint = Chiamalo da questo computer con POST.
# The label of the webhook's secret field.
automations-webhook-secret = Segreto
# The hint under that label. The text in backticks is a header and stays as it is.
automations-webhook-secret-hint = Invialo come `Authorization: Bearer <secret>`. Le chiamate senza segreto vengono rifiutate.
# The button that replaces the webhook's secret.
automations-webhook-rotate = Crea un nuovo segreto
# The tooltip of that button.
automations-webhook-rotate-tip = Il segreto precedente smetterà di funzionare
# The label of the terminal command field.
automations-command-label = Comando
# The hint under that label.
automations-command-hint = Eseguilo in un terminale dopo aver salvato l’automazione.
# The tooltip of the button that copies the webhook's URL.
automations-copy-url = Copia URL
# The tooltip of the button that copies the webhook's secret.
automations-copy-secret = Copia segreto
# The tooltip of the button that copies the terminal command.
automations-copy-command = Copia comando

## Settings tab: Project, Folders, Access

# A Project's row label, and the menu's choice for no Project.
automations-where-project = Progetto
# The line under that label.
automations-where-project-line = Ogni esecuzione riceve le istruzioni, la memoria e le cartelle del progetto.
# The Project's picker when no Project is chosen.
automations-no-project = Nessun progetto
# The Folders row's label.
automations-where-folders = Cartelle
# The line under that label.
automations-where-folders-line = Ogni esecuzione riceve queste cartelle oltre a quelle del progetto.
# The button that adds a Folder.
automations-add-folder = Aggiungi cartella
# The section's title.
automations-where-title = Progetto e cartelle
# The section's line.
automations-where-line = Su cosa lavora ogni esecuzione.
# A Folder chip's tooltip line for a Folder that comes from the Project. $name is the Project's name.
automations-folder-from-project = Dal progetto { $name }
# The tooltip of the button that takes a Folder off the Automation.
automations-remove-folder-tip = Rimuovi la cartella
# The Access level row's label.
automations-access-level = Livello di accesso
# The Approval mode row's label.
automations-approval-mode = Modalità di approvazione
# The section's title.
automations-access-title = Accesso
# The section's line.
automations-access-line = A cosa accede ogni esecuzione e quando chiede conferma.
# The section's title.
automations-grants-title = Autorizzazioni
# The section's line.
automations-grants-line = Cosa può raggiungere ogni esecuzione oltre al suo livello di accesso.

## Settings tab: Account and Machines

# The Account row's label and its section's title.
# Same as English.
automations-account-title = Account
# The line under the Account row.
automations-account-line = Dove si sincronizzano l’automazione e le sue esecuzioni. Dopo il salvataggio, si cambia con «Sposta in un altro account» nel suo menu.
# The Machines section's title.
automations-machines-title = Macchine
# The section's line.
automations-machines-line = Dove scatta l’evento di avvio e avviene ogni esecuzione.
# The row of the switch that runs the Automation on every Machine.
automations-machines-every = Tutte le macchine
# The line under the every-Machine switch while it is on. $machines is a list of Machine names.
automations-every-note-on = Si esegue su { $machines } e sulle macchine che accedono in seguito. L’evento di avvio scatta su ogni macchina in modo indipendente.
# The line under the every-Machine switch while it is off.
automations-every-note-off = Oppure scegli le macchine da attivare qui sotto. L’evento di avvio scatta su ogni macchina in modo indipendente.
# The line under this Machine's name.
automations-machine-this = Questa macchina.
# The line under a Machine that was picked but isn't signed in to the Account any more.
automations-machine-signed-out = Non più connessa all’account.

## Connectors tab

# The Connectors section's title.
automations-connectors-title = Connettori
# The note under a new Automation's Connectors.
automations-connectors-unsaved-note = Vengono salvati insieme all’automazione.

## Runs tab

# The Run history's title.
automations-history-title = Cronologia delle esecuzioni
# The line under that title.
automations-history-line = Scegli un’esecuzione per aprire la relativa attività. L’esecuzione rimane qui anche se elimini l’attività.
# What the history says before there is a Run.
automations-history-no-runs = Nessuna esecuzione. Scegli «Esegui ora» per provare l’automazione.
# What the history says when the daemon didn't give its Runs.
automations-history-runs-failed = Impossibile leggere le esecuzioni.
# The button that reads the Runs again.
automations-history-try-again = Riprova
# What the history says while the Automation isn't saved.
automations-history-not-saved = Le esecuzioni compaiono qui dopo aver salvato l’automazione.
# A Run's state, in the tag beside its title in the Run history.
automations-run-state-running = In esecuzione
automations-run-state-awaiting-approval = In attesa di approvazione
automations-run-state-awaiting-answer = In attesa di risposta
automations-run-state-completed = Completata
automations-run-state-failed = Non riuscita
automations-run-state-interrupted = Interrotta

# A schedule that runs every few minutes, all day. $step is the number of minutes.
automations-words-minutes = { $step ->
    [1] Ogni minuto
   *[other] Ogni { $step } minuti
}
# A schedule that runs every few hours. $step is the number of hours, $minute the minute past the hour, $past that minute with two digits, such as "05".
automations-words-hours = { $step ->
    [1] Ogni ora
   *[other] Ogni { $step } ore
} { $minute ->
    [0] in punto
   *[other] al minuto { $past }
}
# A schedule that runs every day. $times is the time or times as the system writes them, such as "09:00 and 17:00".
automations-words-daily = Ogni giorno alle { $times }
# A schedule that runs Monday to Friday. $times is such as "09:00".
automations-words-working-days = Dal lunedì al venerdì alle { $times }
# A schedule that runs on some weekdays. $days is such as "Monday and Friday", $times such as "09:00".
automations-words-weekly = Ogni { $days } alle { $times }
# A schedule that runs on one day of every month. $day is the day of the month, $times such as "09:00".
automations-words-monthly = Ogni mese, il giorno { $day } alle { $times }
# A schedule that runs on one day of every year. $day is the day of the month, $month the month from 1 to 12, $times such as "09:00".
automations-words-yearly = Ogni anno, il { $day } { $month ->
    [1] gennaio
    [2] febbraio
    [3] marzo
    [4] aprile
    [5] maggio
    [6] giugno
    [7] luglio
    [8] agosto
    [9] settembre
    [10] ottobre
    [11] novembre
   *[12] dicembre
} alle { $times }
# A schedule with no sentence of its own. $cron is its cron expression.
automations-words-custom = Pianificazione personalizzata: { $cron }
# A weekday inside a sentence: "Every Monday", "Next Run Monday at 09:00". $day is the weekday, 0 for Sunday.
automations-weekday = { $day ->
    [1] lunedì
    [2] martedì
    [3] mercoledì
    [4] giovedì
    [5] venerdì
    [6] sabato
   *[0] domenica
}
