## The Automation editor: its header, tabs, Trigger, Settings, Connectors and Run history, and the lines the sidebar shows for an Automation.

## Header and tabs

# The tag beside the Trigger line while the Trigger is armed. Keep it short.
automations-standing-listening = Ακρόαση
# The tag while the Trigger is turned on but can't fire. Keep it short.
automations-standing-not-listening = Χωρίς ακρόαση
# The tag, and the sidebar's second line, for an Automation that is turned off.
automations-disabled = Ανενεργός
# The editor's name field, empty.
automations-name-placeholder = Ονομάστε αυτόν τον αυτοματισμό
# The Prompt tab's editor, empty.
automations-prompt-placeholder = Τι πρέπει να κάνει ο πράκτορας κάθε φορά που εκτελείται;
# The label of the switch that turns a saved Automation on and off.
automations-header-enabled = Ενεργός
# The switch's tooltip while the Automation is on.
automations-header-enabled-tip-on = Παύση του ενεργοποιητή. Η Άμεση εκτέλεση λειτουργεί ακόμα.
# The switch's tooltip while the Automation is off.
automations-header-enabled-tip-off = Να ξεκινά ξανά εκτελέσεις ο ενεργοποιητής
# The header's button that starts a Run at once. Keep it short.
automations-header-run-now = Άμεση εκτέλεση
# The header's Save button. Keep it short.
automations-header-save = Αποθήκευση
# The tooltip of the header's Delete button.
automations-header-delete-tip = Διαγραφή αυτού του αυτοματισμού
# Shown in the header's line while the saved Automation has edits not yet saved.
automations-header-unsaved = Μη αποθηκευμένες αλλαγές
# The header's line after the Trigger, naming when the last Run was. $when is a span such as "2 h ago".
automations-header-last-run = Τελευταία εκτέλεση { $when }
# A part of the header's line that follows the Trigger, set off by a dot. $text is the part, such as the last Run or where Runs happen.
automations-header-dotted = · { $text }

automations-header-runs-every = Εκτελείται σε κάθε μηχάνημα
automations-header-runs-on = Εκτελείται σε { $machines }
automations-run-now-asked = Ζητήθηκε η εκτέλεση από: { $machines }.
# A tab's name. Keep it short.
# Same as English.
automations-tab-prompt = Prompt
# A tab's name. Keep it short.
automations-tab-settings = Ρυθμίσεις
# A tab's name. Keep it short.
# Same as English.
automations-tab-connectors = Connectors
# A tab's name. Keep it short.
automations-tab-runs = Εκτελέσεις

## Run now tooltips

# The Run now tooltip when this Machine isn't one of the ones that run the Automation. $machines is a list of Machine names.
automations-run-now-elsewhere = Έναρξη εκτέλεσης στο { $machines }
# The Run now tooltip when the form has edits not yet saved.
automations-run-now-saved = Έναρξη εκτέλεσης της αποθηκευμένης έκδοσης
# The Run now tooltip.
automations-run-now-plain = Έναρξη εκτέλεσης χωρίς αναμονή για τον ενεργοποιητή

## The header's line about the Trigger

# The header's line for a schedule: the schedule in words, then when it next runs. $words is such as "Every weekday at 09:00", $next such as "Next Run tomorrow at 09:00, in 14 h.".
automations-header-schedule = { $words }. { $next }
# The header's line for a schedule that is still empty.
automations-header-no-schedule = Δεν υπάρχει ακόμα πρόγραμμα.
# The header's line for a schedule the daemon can't read.
automations-header-bad-schedule = Το Concierge δεν μπορεί να διαβάσει αυτό το πρόγραμμα.
# The header's line for a Watched Folder Trigger with no Folder chosen.
automations-header-no-folder = Δεν υπάρχει ακόμα φάκελος προς παρακολούθηση.
# The header's line for a Watched Folder Trigger. $name is the Folder's name.
automations-header-next-folder = Επόμενη εκτέλεση: όταν αλλάξει κάτι στο { $name }
# The header's line for a Local webhook Trigger.
automations-header-next-webhook = Επόμενη εκτέλεση: όταν κληθεί το webhook του
# The header's line for a Login or wake Trigger.
automations-header-next-login = Επόμενη εκτέλεση: όταν συνδεθείτε ή ξυπνήσει ο υπολογιστής
# The header's line for a Terminal command Trigger. $command is the command to type.
automations-header-next-terminal = Επόμενη εκτέλεση: όταν εκτελέσετε «{ $command }» σε τερματικό
# The header's line for a turned-off Automation. $kind is the Trigger's kind, $off the sentence saying nothing starts.
automations-header-off = { $kind }. { $off }

## Schedules in words

# What a turned-off Automation's schedule says instead of its next Run.
automations-turned-off = Ανενεργός, οπότε καμία εκτέλεση δεν ξεκινά μέχρι να τον ενεργοποιήσετε.
# What a schedule that never matches again says.
automations-never-again = Δεν ταιριάζει σε καμία ώρα από εδώ και πέρα.
# The next Run of a schedule. $when is such as "tomorrow at 09:00", $span such as "in 14 h".
automations-next-run-in = Επόμενη εκτέλεση { $when }, { $span }.
# A time today. $time is such as "09:00".
automations-when-today = σήμερα στις { $time }
# A time tomorrow. $time is such as "09:00".
automations-when-tomorrow = αύριο στις { $time }
# A time on a later day. $day is a weekday or a date, such as "Monday" or "1 January 2027". $time is such as "09:00".
automations-when-day = { $day } στις { $time }
# How far a time is from now, ahead. $count is a number of minutes.
automations-in-minutes = σε { $count } λεπτά
# How far a time is from now, behind. $count is a number of minutes.
automations-minutes-ago = πριν από { $count } λεπτά
# How far a time is from now, ahead. $count is a number of hours.
automations-in-hours = σε { $count } ώρ.
# How far a time is from now, behind. $count is a number of hours.
automations-hours-ago = πριν από { $count } ώρ.
# How far a time is from now, ahead. $count is a number of days.
automations-in-days = σε { $count } ημ.
# How far a time is from now, behind. $count is a number of days.
automations-days-ago = πριν από { $count } ημ.
# A time less than a minute ahead.
automations-in-under-a-minute = σε λιγότερο από ένα λεπτό
# A time less than a minute behind.
automations-just-now = μόλις τώρα

## Kinds of Trigger

# A kind of Trigger, on its button and in the Run history. Keep it short.
automations-trigger-schedule = Πρόγραμμα
# A kind of Trigger. Keep it short.
automations-trigger-watched-folder = Φάκελος υπό παρακολούθηση
# A kind of Trigger. Keep it short.
automations-trigger-local-webhook = Τοπικό webhook
# A kind of Trigger. Keep it short.
automations-trigger-login-or-wake = Σύνδεση ή αφύπνιση
# A kind of Trigger. Keep it short.
automations-trigger-terminal-command = Εντολή τερματικού
# What the Run history calls a Run the user started with Run now.
automations-cause-run-now = Άμεση εκτέλεση

## Why a form can't be saved

# The error under an empty name.
automations-error-blank-name = Δώστε ένα όνομα στον αυτοματισμό.
# The error under an empty prompt.
automations-error-blank-prompt = Γράψτε τι πρέπει να κάνει ο πράκτορας σε κάθε εκτέλεση.
# The error under an empty schedule.
automations-error-blank-schedule = Εισαγάγετε ένα πρόγραμμα, όπως 0 9 * * MON για Δευτέρες στις { $time }.
# The error under a schedule the app can't read. $why says what is wrong.
automations-error-bad-schedule = Το Concierge δεν μπορεί να διαβάσει αυτό το πρόγραμμα: { $why }.

automations-schedule-fault-blank = είναι κενό
automations-schedule-fault-fields = έχει { $count ->
        [one] ένα μέρος
       *[other] { $count } μέρη
    } αντί για τα πέντε: λεπτό, ώρα, ημέρα του μήνα, μήνας και ημέρα της εβδομάδας
# The error under a Watched Folder Trigger with no Folder.
automations-error-no-watched-folder = Επιλέξτε τον φάκελο προς παρακολούθηση.
# The error under a watched Folder that isn't a full path.
automations-error-relative-watched-folder = Ο φάκελος προς παρακολούθηση χρειάζεται πλήρη διαδρομή, που ξεκινά με /.
# The error under the Machines row when every Machine is switched off.
automations-error-no-machines = Επιλέξτε τουλάχιστον ένα μηχάνημα για την εκτέλεση.
# A field's name inside a sentence, with its article.
automations-field-name = το Όνομα
# A field's name inside a sentence, with its article.
automations-field-prompt = το prompt
# A field's name inside a sentence, with its article.
automations-field-schedule = το Πρόγραμμα
# A field's name inside a sentence, with its article.
automations-field-watched-folder = τον Φάκελο υπό παρακολούθηση
# A field's name inside a sentence, with its article.
automations-field-machines = τα Μηχανήματα
# Joins a list of field names with the last one. $rest is the earlier names joined by commas, $last the last name.
automations-join-and = { $rest } και { $last }
# The separator between the earlier names in a list.
# Same as English.
automations-join-comma = {", "}
# What the form says over its fields when Save is refused. $fields is such as "the Prompt and the Schedule".
automations-refusal = Δεν είναι δυνατή η αποθήκευση ακόμα. Ελέγξτε { $fields }.

## The sidebar's lines and the Run history's rows

# The sidebar's line for an Automation whose Trigger can't fire. Keep it short.
automations-wont-start = Δεν ξεκινά μόνος του
# The sidebar's line for an Automation in a Project. $project is the Project's name, $state the line that would show without it.
automations-summary-with-project = { $project } · { $state }
# The sidebar's line for a schedule. $when is such as "in 2 h".
automations-next-run = Επόμενη εκτέλεση { $when }
# The sidebar's line for a Watched Folder Trigger. $name is the Folder's name.
automations-watching = Παρακολούθηση του { $name }
# What the Run history says for a Run with no title yet.
automations-untitled-run = Χωρίς τίτλο
# What the Run history says for a Run whose Task was deleted.
automations-task-deleted = Η εργασία διαγράφηκε
# What the question before deleting an Automation says goes with it.
automations-deletion-note = Ο ενεργοποιητής του φεύγει μαζί του. Οι εκτελέσεις του μένουν, ως εργασίες.
# The question before deleting an Automation. $name is its name.
automations-deletion-question = Διαγραφή του αυτοματισμού «{ $name }»;
# What deleting a Task adds to its question when the Task is a Run. $automation is the Automation's name.
automations-run-deletion-note = Αυτή η εργασία είναι εκτέλεση του { $automation }. Το ιστορικό εκτελέσεων κρατά την εκτέλεση, χωρίς τη συνομιλία της.
# The Run history's detail under a Run's title. $cause is what started it, $started when.
automations-history-cause-started = { $cause } · { $started }

## Prompt tab

# The count of lines under the prompt.
automations-line-count = { $count ->
    [one] { $count } γραμμή
   *[other] { $count } γραμμές
}
# What the foot of the Prompt tab says while the prompt is open in the user's own editor.
automations-prompt-open-elsewhere = Το prompt είναι ανοιχτό στον επεξεργαστή σας. Αποθηκεύστε το εκεί για να εμφανιστούν εδώ οι αλλαγές.
# The button that opens the prompt in the user's Markdown app. Keep it short.
automations-prompt-open-in-editor = Άνοιγμα σε επεξεργαστή
# The tooltip of that button.
automations-prompt-open-in-editor-tip = Επεξεργασία στην εφαρμογή Markdown σας
# The button that turns the formatted prompt into its editor. Keep it short.
automations-prompt-edit = Επεξεργασία
# The tooltip of that button.
automations-prompt-edit-tip = Επεξεργασία του prompt σε Markdown
# The button that turns the editor back into the formatted prompt. Keep it short.
automations-prompt-read = Ανάγνωση
# The tooltip of that button.
automations-prompt-read-tip = Ανάγνωση με μορφοποίηση

## Settings tab: Trigger

# The Trigger section's title.
automations-trigger-title = Ενεργοποιητής
# The Trigger section's line.
automations-trigger-line = Πότε εκτελείται αυτός ο αυτοματισμός από μόνος του. Η Άμεση εκτέλεση λειτουργεί πάντα.
# The note under a Login or wake Trigger.
automations-trigger-login-note = Μια εκτέλεση ξεκινά όταν συνδέεστε και όταν αυτός ο υπολογιστής ξυπνά από την αναστολή λειτουργίας.
# The hint above the cron field. The text in backticks is a cron line and stays as it is.
automations-trigger-cron-hint = Λεπτό, ώρα, ημέρα του μήνα, μήνας και ημέρα της εβδομάδας. Το `0 9 * * 1-5` είναι κάθε εργάσιμη στις { $time }.
# The label of the schedule field.
automations-field-schedule-label = Πρόγραμμα
# The button that shows or hides the cron field.
automations-schedule-advanced = Σύνθετα: cron
# A day of the week on the schedule's picker. Keep it to three letters or fewer.
automations-day-mon = Δευ
# A day of the week on the schedule's picker. Keep it short.
automations-day-tue = Τρί
# A day of the week on the schedule's picker. Keep it short.
automations-day-wed = Τετ
# A day of the week on the schedule's picker. Keep it short.
automations-day-thu = Πέμ
# A day of the week on the schedule's picker. Keep it short.
automations-day-fri = Παρ
# A day of the week on the schedule's picker. Keep it short.
automations-day-sat = Σάβ
# A day of the week on the schedule's picker. Keep it short.
automations-day-sun = Κυρ
# The word between the days and the time on the schedule's picker, as in "Mon Tue at 09:00". Keep it short.
automations-schedule-at = στις
# The tooltip of the hour menu.
automations-schedule-hour = Ώρα
# The tooltip of the minute menu.
automations-schedule-minute = Λεπτό
# Shown instead of the picker when the schedule needs more than days and a time.
automations-schedule-cron-only = Επεξεργαστείτε αυτό το πρόγραμμα σε cron παρακάτω. Χρειάζεται περισσότερα από ημέρες και ώρα.
# The button that goes back to the days and time picker.
automations-schedule-simple = Επιλογή ημερών και ώρας
# The label of the watched Folder field.
automations-watched-label = Φάκελος υπό παρακολούθηση
# The hint under that label.
automations-watched-hint = Μια εκτέλεση ξεκινά όταν αλλάξει κάτι σε αυτόν τον φάκελο.
# What the field says before a Folder is chosen.
automations-watched-none = Δεν έχει επιλεγεί φάκελος
# The button that changes the watched Folder.
automations-watched-change = Αλλαγή φακέλου
# The button that chooses the watched Folder.
automations-watched-choose = Επιλογή φακέλου
# The note where the webhook's URL and secret will be, while the Automation is unsaved.
automations-webhook-unsaved = Αποθηκεύστε τον αυτοματισμό για να πάρετε το URL και το μυστικό του webhook.
# The label of the webhook's URL field.
# Same as English.
automations-webhook-url = URL
# The hint under that label.
automations-webhook-url-hint = Καλέστε το από αυτόν τον υπολογιστή με POST.
# The label of the webhook's secret field.
automations-webhook-secret = Μυστικό
# The hint under that label. The text in backticks is a header and stays as it is.
automations-webhook-secret-hint = Στείλτε το ως `Authorization: Bearer <secret>`. Μια κλήση χωρίς αυτό απορρίπτεται.
# The button that replaces the webhook's secret.
automations-webhook-rotate = Δημιουργία νέου μυστικού
# The tooltip of that button.
automations-webhook-rotate-tip = Το παλιό μυστικό παύει να λειτουργεί
# The label of the terminal command field.
automations-command-label = Εντολή
# The hint under that label.
automations-command-hint = Εκτελέστε την σε τερματικό αφού αποθηκευτεί ο αυτοματισμός.
# The tooltip of the button that copies the webhook's URL.
automations-copy-url = Αντιγραφή του URL
# The tooltip of the button that copies the webhook's secret.
automations-copy-secret = Αντιγραφή του μυστικού
# The tooltip of the button that copies the terminal command.
automations-copy-command = Αντιγραφή της εντολής

## Settings tab: Project, Folders, Access

# A Project's row label, and the menu's choice for no Project.
automations-where-project = Έργο
# The line under that label.
automations-where-project-line = Οι οδηγίες, η μνήμη και οι φάκελοί του συνοδεύουν κάθε εκτέλεση.
# The Project's picker when no Project is chosen.
automations-no-project = Χωρίς έργο
# The Folders row's label.
automations-where-folders = Φάκελοι
# The line under that label.
automations-where-folders-line = Κάθε εκτέλεση τους παίρνει, επιπλέον όσων έχει το έργο της.
# The button that adds a Folder.
automations-add-folder = Προσθήκη φακέλου
# The section's title.
automations-where-title = Έργο και φάκελοι
# The section's line.
automations-where-line = Πάνω σε τι εργάζεται κάθε εκτέλεση.
# A Folder chip's tooltip line for a Folder that comes from the Project. $name is the Project's name.
automations-folder-from-project = Από το έργο { $name }
# The tooltip of the button that takes a Folder off the Automation.
automations-remove-folder-tip = Αφαίρεση αυτού του φακέλου
# The Access level row's label.
automations-access-level = Επίπεδο πρόσβασης
# The Approval mode row's label.
automations-approval-mode = Λειτουργία έγκρισης
# The section's title.
automations-access-title = Πρόσβαση
# The section's line.
automations-access-line = Πόσο μακριά φτάνει κάθε εκτέλεση και αν ρωτά πρώτα.
# The section's title.
automations-grants-title = Άδειες
# The section's line.
automations-grants-line = Σε τι μπορεί να φτάσει κάθε εκτέλεση πέρα από το επίπεδο πρόσβασής της.

## Settings tab: Account and Machines

# The Account row's label and its section's title.
automations-account-title = Λογαριασμός
# The line under the Account row.
automations-account-line = Πού συγχρονίζεται, μαζί με τις εκτελέσεις του. Μετά την αποθήκευση, η Μετακίνηση σε λογαριασμό στο μενού του το αλλάζει.
# The Machines section's title.
automations-machines-title = Μηχανήματα
# The section's line.
automations-machines-line = Πού ενεργοποιείται ο ενεργοποιητής και πού γίνεται κάθε εκτέλεση.
# The row of the switch that runs the Automation on every Machine.
automations-machines-every = Κάθε μηχάνημα
# The line under the every-Machine switch while it is on. $machines is a list of Machine names.
automations-every-note-on = Εκτελείται στο { $machines } και σε κάθε μηχάνημα που θα συνδεθεί αργότερα. Το καθένα ενεργοποιεί τον ενεργοποιητή μόνο του.
# The line under the every-Machine switch while it is off.
automations-every-note-off = Ή μόνο στα μηχανήματα που είναι ενεργά παρακάτω. Το καθένα ενεργοποιεί τον ενεργοποιητή μόνο του.
# The line under this Machine's name.
automations-machine-this = Αυτό το μηχάνημα.
# The line under a Machine that was picked but isn't signed in to the Account any more.
automations-machine-signed-out = Δεν είναι πλέον συνδεδεμένο στον λογαριασμό.

## Connectors tab

# The Connectors section's title.
# Same as English.
automations-connectors-title = Connectors
# The note under a new Automation's Connectors.
automations-connectors-unsaved-note = Αυτά συνοδεύουν τον αυτοματισμό όταν τον αποθηκεύσετε.

## Runs tab

# The Run history's title.
automations-history-title = Ιστορικό εκτελέσεων
# The line under that title.
automations-history-line = Επιλέξτε μια εκτέλεση για να ανοίξετε την εργασία της. Μια εκτέλεση παραμένει εδώ και αφού διαγραφεί η εργασία της.
# What the history says before there is a Run.
automations-history-no-runs = Δεν υπάρχουν ακόμα εκτελέσεις. Επιλέξτε Άμεση εκτέλεση για να δοκιμάσετε τον αυτοματισμό.
# What the history says when the daemon didn't give its Runs.
automations-history-runs-failed = Δεν ήταν δυνατή η ανάγνωση των εκτελέσεων.
# The button that reads the Runs again.
automations-history-try-again = Επανάληψη
# What the history says while the Automation isn't saved.
automations-history-not-saved = Οι εκτελέσεις εμφανίζονται εδώ μόλις αποθηκευτεί ο αυτοματισμός.
# A Run's state, in the tag beside its title in the Run history.
automations-run-state-running = Εκτελείται
automations-run-state-awaiting-approval = Αναμονή έγκρισης
automations-run-state-awaiting-answer = Αναμονή απάντησης
automations-run-state-completed = Ολοκληρώθηκε
automations-run-state-failed = Απέτυχε
automations-run-state-interrupted = Διακόπηκε

# A schedule that runs every few minutes, all day. $step is the number of minutes.
automations-words-minutes = { $step ->
    [1] Κάθε λεπτό
   *[other] Κάθε { $step } λεπτά
}
# A schedule that runs every few hours. $step is the number of hours, $minute the minute past the hour, $past that minute with two digits, such as "05".
automations-words-hours = { $step ->
    [1] Κάθε ώρα
   *[other] Κάθε { $step } ώρες
} { $minute ->
    [0] ακριβώς
   *[other] στο λεπτό { $past }
}
# A schedule that runs every day. $times is the time or times as the system writes them, such as "09:00 and 17:00".
automations-words-daily = Κάθε μέρα στις { $times }
# A schedule that runs Monday to Friday. $times is such as "09:00".
automations-words-working-days = Κάθε εργάσιμη ημέρα στις { $times }
# A schedule that runs on some weekdays. $days is such as "Monday and Friday", $times such as "09:00".
automations-words-weekly = Κάθε { $days } στις { $times }
# A schedule that runs on one day of every month. $day is the day of the month, $times such as "09:00".
automations-words-monthly = Κάθε μήνα, ημέρα { $day }, στις { $times }
# A schedule that runs on one day of every year. $day is the day of the month, $month the month from 1 to 12, $times such as "09:00".
automations-words-yearly = Κάθε χρόνο, { $day } { $month ->
    [1] Ιανουαρίου
    [2] Φεβρουαρίου
    [3] Μαρτίου
    [4] Απριλίου
    [5] Μαΐου
    [6] Ιουνίου
    [7] Ιουλίου
    [8] Αυγούστου
    [9] Σεπτεμβρίου
    [10] Οκτωβρίου
    [11] Νοεμβρίου
   *[12] Δεκεμβρίου
}, στις { $times }
# A schedule with no sentence of its own. $cron is its cron expression.
automations-words-custom = Προσαρμοσμένο πρόγραμμα: { $cron }
# A weekday inside a sentence: "Every Monday", "Next Run Monday at 09:00". $day is the weekday, 0 for Sunday.
automations-weekday = { $day ->
    [1] Δευτέρα
    [2] Τρίτη
    [3] Τετάρτη
    [4] Πέμπτη
    [5] Παρασκευή
    [6] Σάββατο
   *[0] Κυριακή
}
