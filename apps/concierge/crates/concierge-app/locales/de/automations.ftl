## The Automation editor: its header, tabs, Trigger, Settings, Connectors and Run history, and the lines the sidebar shows for an Automation.

## Header and tabs

# The tag beside the Trigger line while the Trigger is armed. Keep it short.
automations-standing-listening = Aktiv
# The tag while the Trigger is turned on but can't fire. Keep it short.
automations-standing-not-listening = Inaktiv
# The tag, and the sidebar's second line, for an Automation that is turned off.
automations-disabled = Ausgeschaltet
# The editor's name field, empty.
automations-name-placeholder = Automation benennen
# The Prompt tab's editor, empty.
automations-prompt-placeholder = Was soll der Agent bei jedem Lauf tun?
# The label of the switch that turns a saved Automation on and off.
automations-header-enabled = Eingeschaltet
# The switch's tooltip while the Automation is on.
automations-header-enabled-tip-on = Auslöser pausieren. „Jetzt ausführen“ geht weiterhin.
# The switch's tooltip while the Automation is off.
automations-header-enabled-tip-off = Auslöser wieder aktivieren
# The header's button that starts a Run at once. Keep it short.
automations-header-run-now = Jetzt ausführen
# The header's Save button. Keep it short.
automations-header-save = Speichern
# The tooltip of the header's Delete button.
automations-header-delete-tip = Diese Automation löschen
# Shown in the header's line while the saved Automation has edits not yet saved.
automations-header-unsaved = Ungespeicherte Änderungen
# The header's line after the Trigger, naming when the last Run was. $when is a span such as "2 h ago".
automations-header-last-run = Letzter Lauf { $when }
# A part of the header's line that follows the Trigger, set off by a dot. $text is the part, such as the last Run or where Runs happen.
# Same as English.
automations-header-dotted = · { $text }

automations-header-runs-every = Läuft auf jedem Rechner
automations-header-runs-on = Läuft auf { $machines }
automations-run-now-asked = Ausführung bei { $machines } angefragt.
# A tab's name. Keep it short.
# Same as English.
automations-tab-prompt = Prompt
# A tab's name. Keep it short.
automations-tab-settings = Einstellungen
# A tab's name. Keep it short.
# Same as English.
automations-tab-connectors = Connectors
# A tab's name. Keep it short.
automations-tab-runs = Läufe

## Run now tooltips

# The Run now tooltip when this Machine isn't one of the ones that run the Automation. $machines is a list of Machine names.
automations-run-now-elsewhere = Lauf auf { $machines } starten
# The Run now tooltip when the form has edits not yet saved.
automations-run-now-saved = Lauf der gespeicherten Version starten
# The Run now tooltip.
automations-run-now-plain = Lauf starten, ohne auf den Auslöser zu warten

## The header's line about the Trigger

# The header's line for a schedule: the schedule in words, then when it next runs. $words is such as "Every weekday at 09:00", $next such as "Next Run tomorrow at 09:00, in 14 h.".
# Same as English.
automations-header-schedule = { $words }. { $next }
# The header's line for a schedule that is still empty.
automations-header-no-schedule = Noch kein Zeitplan.
# The header's line for a schedule the daemon can't read.
automations-header-bad-schedule = Concierge kann diesen Zeitplan nicht lesen.
# The header's line for a Watched Folder Trigger with no Folder chosen.
automations-header-no-folder = Noch kein Ordner zum Überwachen.
# The header's line for a Watched Folder Trigger. $name is the Folder's name.
automations-header-next-folder = Nächster Lauf: wenn sich etwas in { $name } ändert
# The header's line for a Local webhook Trigger.
automations-header-next-webhook = Nächster Lauf: wenn sein Webhook aufgerufen wird
# The header's line for a Login or wake Trigger.
automations-header-next-login = Nächster Lauf: bei Anmeldung oder wenn der Computer aufwacht
# The header's line for a Terminal command Trigger. $command is the command to type.
automations-header-next-terminal = Nächster Lauf: wenn Sie „{ $command }“ im Terminal ausführen
# The header's line for a turned-off Automation. $kind is the Trigger's kind, $off the sentence saying nothing starts.
# Same as English.
automations-header-off = { $kind }. { $off }

## Schedules in words

# What a turned-off Automation's schedule says instead of its next Run.
automations-turned-off = Ausgeschaltet, daher startet kein Lauf, bis Sie sie einschalten.
# What a schedule that never matches again says.
automations-never-again = Der Zeitplan trifft ab jetzt auf keinen Zeitpunkt mehr zu.
# The next Run of a schedule. $when is such as "tomorrow at 09:00", $span such as "in 14 h".
automations-next-run-in = Nächster Lauf { $when }, { $span }.
# A time today. $time is such as "09:00".
automations-when-today = heute um { $time }
# A time tomorrow. $time is such as "09:00".
automations-when-tomorrow = morgen um { $time }
# A time on a later day. $day is a weekday or a date, such as "Monday" or "1 January 2027". $time is such as "09:00".
automations-when-day = { $day } um { $time }
# How far a time is from now, ahead. $count is a number of minutes.
# Same as English.
automations-in-minutes = in { $count } min
# How far a time is from now, behind. $count is a number of minutes.
automations-minutes-ago = vor { $count } min
# How far a time is from now, ahead. $count is a number of hours.
automations-in-hours = in { $count } Std.
# How far a time is from now, behind. $count is a number of hours.
automations-hours-ago = vor { $count } Std.
# How far a time is from now, ahead. $count is a number of days.
automations-in-days = in { $count } T.
# How far a time is from now, behind. $count is a number of days.
automations-days-ago = vor { $count } T.
# A time less than a minute ahead.
automations-in-under-a-minute = in unter einer Minute
# A time less than a minute behind.
automations-just-now = gerade eben

## Kinds of Trigger

# A kind of Trigger, on its button and in the Run history. Keep it short.
automations-trigger-schedule = Zeitplan
# A kind of Trigger. Keep it short.
automations-trigger-watched-folder = Überwachter Ordner
# A kind of Trigger. Keep it short.
automations-trigger-local-webhook = Lokaler Webhook
# A kind of Trigger. Keep it short.
automations-trigger-login-or-wake = Anmeldung oder Aufwachen
# A kind of Trigger. Keep it short.
automations-trigger-terminal-command = Terminal-Befehl
# What the Run history calls a Run the user started with Run now.
automations-cause-run-now = Jetzt ausführen

## Why a form can't be saved

# The error under an empty name.
automations-error-blank-name = Geben Sie der Automation einen Namen.
# The error under an empty prompt.
automations-error-blank-prompt = Schreiben Sie, was der Agent bei jedem Lauf tun soll.
# The error under an empty schedule.
automations-error-blank-schedule = Geben Sie einen Zeitplan ein, etwa 0 9 * * MON für montags um { $time }.
# The error under a schedule the app can't read. $why says what is wrong.
automations-error-bad-schedule = Concierge kann diesen Zeitplan nicht lesen: { $why }.

automations-schedule-fault-blank = er ist leer
automations-schedule-fault-fields = er hat { $count ->
        [one] einen Teil
       *[other] { $count } Teile
    } statt der fünf für Minute, Stunde, Tag des Monats, Monat und Wochentag
# The error under a Watched Folder Trigger with no Folder.
automations-error-no-watched-folder = Wählen Sie den Ordner zum Überwachen.
# The error under a watched Folder that isn't a full path.
automations-error-relative-watched-folder = Der überwachte Ordner braucht einen vollständigen Pfad, der mit / beginnt.
# The error under the Machines row when every Machine is switched off.
automations-error-no-machines = Wählen Sie mindestens einen Rechner zum Ausführen.
# A field's name inside a sentence, with its article.
automations-field-name = den Namen
# A field's name inside a sentence, with its article.
automations-field-prompt = den Prompt
# A field's name inside a sentence, with its article.
automations-field-schedule = den Zeitplan
# A field's name inside a sentence, with its article.
automations-field-watched-folder = den überwachten Ordner
# A field's name inside a sentence, with its article.
automations-field-machines = die Rechner
# Joins a list of field names with the last one. $rest is the earlier names joined by commas, $last the last name.
automations-join-and = { $rest } und { $last }
# The separator between the earlier names in a list.
# Same as English.
automations-join-comma = {", "}
# What the form says over its fields when Save is refused. $fields is such as "the Prompt and the Schedule".
automations-refusal = Speichern noch nicht möglich. Prüfen Sie { $fields }.

## The sidebar's lines and the Run history's rows

# The sidebar's line for an Automation whose Trigger can't fire. Keep it short.
automations-wont-start = Startet nicht von selbst
# The sidebar's line for an Automation in a Project. $project is the Project's name, $state the line that would show without it.
# Same as English.
automations-summary-with-project = { $project } · { $state }
# The sidebar's line for a schedule. $when is such as "in 2 h".
automations-next-run = Nächster Lauf { $when }
# The sidebar's line for a Watched Folder Trigger. $name is the Folder's name.
automations-watching = Überwacht { $name }
# What the Run history says for a Run with no title yet.
automations-untitled-run = Ohne Titel
# What the Run history says for a Run whose Task was deleted.
automations-task-deleted = Aufgabe gelöscht
# What the question before deleting an Automation says goes with it.
automations-deletion-note = Ihr Auslöser verschwindet mit ihr. Ihre Läufe bleiben als Aufgaben bestehen.
# The question before deleting an Automation. $name is its name.
automations-deletion-question = Automation „{ $name }“ löschen?
# What deleting a Task adds to its question when the Task is a Run. $automation is the Automation's name.
automations-run-deletion-note = Diese Aufgabe ist ein Lauf von { $automation }. Der Lauf bleibt im Verlauf. Seine Unterhaltung wird gelöscht.
# The Run history's detail under a Run's title. $cause is what started it, $started when.
# Same as English.
automations-history-cause-started = { $cause } · { $started }

## Prompt tab

# The count of lines under the prompt.
automations-line-count = { $count ->
    [one] { $count } Zeile
   *[other] { $count } Zeilen
}
# What the foot of the Prompt tab says while the prompt is open in the user's own editor.
automations-prompt-open-elsewhere = Im Editor geöffnet. Speichern Sie dort, um die Änderungen zu übernehmen.
# The button that opens the prompt in the user's Markdown app. Keep it short.
automations-prompt-open-in-editor = Im Editor öffnen
# The tooltip of that button.
automations-prompt-open-in-editor-tip = In Ihrer Markdown-App bearbeiten
# The button that turns the formatted prompt into its editor. Keep it short.
automations-prompt-edit = Bearbeiten
# The tooltip of that button.
automations-prompt-edit-tip = Sein Markdown bearbeiten
# The button that turns the editor back into the formatted prompt. Keep it short.
automations-prompt-read = Lesen
# The tooltip of that button.
automations-prompt-read-tip = Formatiert lesen

## Settings tab: Trigger

# The Trigger section's title.
automations-trigger-title = Auslöser
# The Trigger section's line.
automations-trigger-line = Wann diese Automation von selbst läuft. „Jetzt ausführen“ geht immer.
# The note under a Login or wake Trigger.
automations-trigger-login-note = Ein Lauf startet bei Ihrer Anmeldung und wenn dieser Computer aus dem Ruhezustand aufwacht.
# The hint above the cron field. The text in backticks is a cron line and stays as it is.
automations-trigger-cron-hint = Minute, Stunde, Tag des Monats, Monat und Wochentag. `0 9 * * 1-5` steht für Montag bis Freitag um { $time }.
# The label of the schedule field.
automations-field-schedule-label = Zeitplan
# The button that shows or hides the cron field.
automations-schedule-advanced = Erweitert: Cron
# A day of the week on the schedule's picker. Keep it to three letters or fewer.
automations-day-mon = Mo
# A day of the week on the schedule's picker. Keep it short.
automations-day-tue = Di
# A day of the week on the schedule's picker. Keep it short.
automations-day-wed = Mi
# A day of the week on the schedule's picker. Keep it short.
automations-day-thu = Do
# A day of the week on the schedule's picker. Keep it short.
automations-day-fri = Fr
# A day of the week on the schedule's picker. Keep it short.
automations-day-sat = Sa
# A day of the week on the schedule's picker. Keep it short.
automations-day-sun = So
# The word between the days and the time on the schedule's picker, as in "Mon Tue at 09:00". Keep it short.
automations-schedule-at = um
# The tooltip of the hour menu.
automations-schedule-hour = Stunde
# The tooltip of the minute menu.
# Same as English.
automations-schedule-minute = Minute
# Shown instead of the picker when the schedule needs more than days and a time.
automations-schedule-cron-only = Bearbeiten Sie diesen Zeitplan unten als Cron. Er braucht mehr als Tage und eine Uhrzeit.
# The button that goes back to the days and time picker.
automations-schedule-simple = Stattdessen Tage und Uhrzeit wählen
# The label of the watched Folder field.
automations-watched-label = Überwachter Ordner
# The hint under that label.
automations-watched-hint = Ein Lauf startet, wenn sich etwas in diesem Ordner ändert.
# What the field says before a Folder is chosen.
automations-watched-none = Kein Ordner gewählt
# The button that changes the watched Folder.
automations-watched-change = Ordner ändern
# The button that chooses the watched Folder.
automations-watched-choose = Ordner wählen
# The note where the webhook's URL and secret will be, while the Automation is unsaved.
automations-webhook-unsaved = Speichern Sie die Automation, um URL und Secret des Webhooks zu erhalten.
# The label of the webhook's URL field.
# Same as English.
automations-webhook-url = URL
# The hint under that label.
automations-webhook-url-hint = Rufen Sie ihn von diesem Computer aus per POST auf.
# The label of the webhook's secret field.
# Same as English.
automations-webhook-secret = Secret
# The hint under that label. The text in backticks is a header and stays as it is.
automations-webhook-secret-hint = Senden Sie es als `Authorization: Bearer <secret>`. Ein Aufruf ohne wird abgelehnt.
# The button that replaces the webhook's secret.
automations-webhook-rotate = Neues Secret erstellen
# The tooltip of that button.
automations-webhook-rotate-tip = Das alte Secret funktioniert nicht mehr
# The label of the terminal command field.
automations-command-label = Befehl
# The hint under that label.
automations-command-hint = Führen Sie ihn im Terminal aus, sobald die Automation gespeichert ist.
# The tooltip of the button that copies the webhook's URL.
automations-copy-url = URL kopieren
# The tooltip of the button that copies the webhook's secret.
automations-copy-secret = Secret kopieren
# The tooltip of the button that copies the terminal command.
automations-copy-command = Befehl kopieren

## Settings tab: Project, Folders, Access

# A Project's row label, and the menu's choice for no Project.
automations-where-project = Projekt
# The line under that label.
automations-where-project-line = Seine Anweisungen, sein Gedächtnis und seine Ordner kommen in jedem Lauf mit.
# The Project's picker when no Project is chosen.
automations-no-project = Kein Projekt
# The Folders row's label.
automations-where-folders = Ordner
# The line under that label.
automations-where-folders-line = Jeder Lauf hat Zugriff auf diese Ordner und die Ordner seines Projekts.
# The button that adds a Folder.
automations-add-folder = Ordner hinzufügen
# The section's title.
automations-where-title = Projekt und Ordner
# The section's line.
automations-where-line = Woran jeder Lauf arbeitet.
# A Folder chip's tooltip line for a Folder that comes from the Project. $name is the Project's name.
automations-folder-from-project = Aus dem Projekt { $name }
# The tooltip of the button that takes a Folder off the Automation.
automations-remove-folder-tip = Diesen Ordner entfernen
# The Access level row's label.
automations-access-level = Zugriffsstufe
# The Approval mode row's label.
automations-approval-mode = Freigabemodus
# The section's title.
automations-access-title = Zugriff
# The section's line.
automations-access-line = Wie weit jeder Lauf reicht und ob er vorher fragt.
# The section's title.
automations-grants-title = Freigaben
# The section's line.
automations-grants-line = Was jeder Lauf über seine Zugriffsstufe hinaus erreicht.

## Settings tab: Account and Machines

# The Account row's label and its section's title.
automations-account-title = Konto
# The line under the Account row.
automations-account-line = Mit diesem Konto werden die Automation und ihre Läufe abgeglichen. Nach dem Speichern können Sie das Konto über „Zu Konto verschieben“ im Menü wechseln.
# The Machines section's title.
automations-machines-title = Rechner
# The section's line.
automations-machines-line = Auf diesen Rechnern startet der Auslöser die Läufe.
# The row of the switch that runs the Automation on every Machine.
automations-machines-every = Jeder Rechner
# The line under the every-Machine switch while it is on. $machines is a list of Machine names.
automations-every-note-on = Läuft auf { $machines } und auf jedem Rechner, der sich später anmeldet. Der Auslöser startet die Automation auf jedem Rechner unabhängig.
# The line under the every-Machine switch while it is off.
automations-every-note-off = Oder nur auf den unten eingeschalteten Rechnern. Der Auslöser startet die Automation auf jedem Rechner unabhängig.
# The line under this Machine's name.
automations-machine-this = Dieser Rechner.
# The line under a Machine that was picked but isn't signed in to the Account any more.
automations-machine-signed-out = Nicht mehr im Konto angemeldet.

## Connectors tab

# The Connectors section's title.
# Same as English.
automations-connectors-title = Connectors
# The note under a new Automation's Connectors.
automations-connectors-unsaved-note = Diese gehören zur Automation, sobald Sie sie speichern.

## Runs tab

# The Run history's title.
automations-history-title = Laufverlauf
# The line under that title.
automations-history-line = Wählen Sie einen Lauf, um seine Aufgabe zu öffnen. Ein Lauf bleibt hier, auch wenn seine Aufgabe gelöscht wird.
# What the history says before there is a Run.
automations-history-no-runs = Noch keine Läufe. Wählen Sie „Jetzt ausführen“, um die Automation zu testen.
# What the history says when the daemon didn't give its Runs.
automations-history-runs-failed = Die Läufe konnten nicht gelesen werden.
# The button that reads the Runs again.
automations-history-try-again = Erneut versuchen
# What the history says while the Automation isn't saved.
automations-history-not-saved = Läufe erscheinen hier, sobald die Automation gespeichert ist.
# A Run's state, in the tag beside its title in the Run history.
automations-run-state-running = Läuft
automations-run-state-awaiting-approval = Wartet auf Freigabe
automations-run-state-awaiting-answer = Wartet auf Antwort
automations-run-state-completed = Abgeschlossen
automations-run-state-failed = Fehlgeschlagen
automations-run-state-interrupted = Unterbrochen

# A schedule that runs every few minutes, all day. $step is the number of minutes.
automations-words-minutes = { $step ->
    [1] Jede Minute
   *[other] Alle { $step } Minuten
}
# A schedule that runs every few hours. $step is the number of hours, $minute the minute past the hour, $past that minute with two digits, such as "05".
automations-words-hours = { $step ->
    [1] Jede Stunde
   *[other] Alle { $step } Stunden
} { $minute ->
    [0] zur vollen Stunde
   *[other] um :{ $past }
}
# A schedule that runs every day. $times is the time or times as the system writes them, such as "09:00 and 17:00".
automations-words-daily = Jeden Tag um { $times }
# A schedule that runs Monday to Friday. $times is such as "09:00".
automations-words-working-days = Montag bis Freitag um { $times }
# A schedule that runs on some weekdays. $days is such as "Monday and Friday", $times such as "09:00".
automations-words-weekly = Jeden { $days } um { $times }
# A schedule that runs on one day of every month. $day is the day of the month, $times such as "09:00".
automations-words-monthly = Jeden Monat am { $day }. um { $times }
# A schedule that runs on one day of every year. $day is the day of the month, $month the month from 1 to 12, $times such as "09:00".
automations-words-yearly = Jedes Jahr am { $day }. { $month ->
    [1] Januar
    [2] Februar
    [3] März
    [4] April
    [5] Mai
    [6] Juni
    [7] Juli
    [8] August
    [9] September
    [10] Oktober
    [11] November
   *[12] Dezember
} um { $times }
# A schedule with no sentence of its own. $cron is its cron expression.
automations-words-custom = Benutzerdefinierter Zeitplan: { $cron }
# A weekday inside a sentence: "Every Monday", "Next Run Monday at 09:00". $day is the weekday, 0 for Sunday.
automations-weekday = { $day ->
    [1] Montag
    [2] Dienstag
    [3] Mittwoch
    [4] Donnerstag
    [5] Freitag
    [6] Samstag
   *[0] Sonntag
}
