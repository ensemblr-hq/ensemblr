## The Automation editor: its header, tabs, Trigger, Settings, Connectors and Run history, and the lines the sidebar shows for an Automation.

## Header and tabs

# The tag beside the Trigger line while the Trigger is armed. Keep it short.
automations-standing-listening = Listening
# The tag while the Trigger is turned on but can't fire. Keep it short.
automations-standing-not-listening = Not listening
# The tag, and the sidebar's second line, for an Automation that is turned off.
automations-disabled = Disabled
# The editor's name field, empty.
automations-name-placeholder = Name this Automation
# The Prompt tab's editor, empty.
automations-prompt-placeholder = What should the agent do each time this runs?
# The label of the switch that turns a saved Automation on and off.
automations-header-enabled = Enabled
# The switch's tooltip while the Automation is on.
automations-header-enabled-tip-on = Pause the Trigger. Run now still works.
# The switch's tooltip while the Automation is off.
automations-header-enabled-tip-off = Let the Trigger start Runs again
# The header's button that starts a Run at once. Keep it short.
automations-header-run-now = Run now
# The header's Save button. Keep it short.
automations-header-save = Save
# The tooltip of the header's Delete button.
automations-header-delete-tip = Delete this Automation
# Shown in the header's line while the saved Automation has edits not yet saved.
automations-header-unsaved = Unsaved changes
# The header's line after the Trigger, naming when the last Run was. $when is a span such as "2 h ago".
automations-header-last-run = Last Run { $when }
# A part of the header's line that follows the Trigger, set off by a dot. $text is the part, such as the last Run or where Runs happen.
automations-header-dotted = · { $text }

# Part of the header line when every Machine runs the Automation.
automations-header-runs-every = Runs on every Machine
# Part of the header line naming the Machines that run it. $machines is such as "desktop and laptop".
automations-header-runs-on = Runs on { $machines }
# Shown by the form after Run now asked other Machines. $machines is such as "desktop and laptop".
automations-run-now-asked = Asked { $machines } to run it.
# A tab's name. Keep it short.
automations-tab-prompt = Prompt
# A tab's name. Keep it short.
automations-tab-settings = Settings
# A tab's name. Keep it short.
automations-tab-connectors = Connectors
# A tab's name. Keep it short.
automations-tab-runs = Runs

## Run now tooltips

# The Run now tooltip when this Machine isn't one of the ones that run the Automation. $machines is a list of Machine names.
automations-run-now-elsewhere = Start a Run on { $machines }
# The Run now tooltip when the form has edits not yet saved.
automations-run-now-saved = Start a Run of the saved version
# The Run now tooltip.
automations-run-now-plain = Start a Run without waiting for the Trigger

## The header's line about the Trigger

# The header's line for a schedule: the schedule in words, then when it next runs. $words is such as "Every weekday at 09:00", $next such as "Next Run tomorrow at 09:00, in 14 h.".
automations-header-schedule = { $words }. { $next }
# The header's line for a schedule that is still empty.
automations-header-no-schedule = No schedule yet.
# The header's line for a schedule the daemon can't read.
automations-header-bad-schedule = Concierge can't read this schedule.
# The header's line for a Watched Folder Trigger with no Folder chosen.
automations-header-no-folder = No Folder to watch yet.
# The header's line for a Watched Folder Trigger. $name is the Folder's name.
automations-header-next-folder = Next Run: when something in { $name } changes
# The header's line for a Local webhook Trigger.
automations-header-next-webhook = Next Run: when its webhook is called
# The header's line for a Login or wake Trigger.
automations-header-next-login = Next Run: when you log in or wake the computer
# The header's line for a Terminal command Trigger. $command is the command to type.
automations-header-next-terminal = Next Run: when you run “{ $command }” in a terminal
# The header's line for a turned-off Automation. $kind is the Trigger's kind, $off the sentence saying nothing starts.
automations-header-off = { $kind }. { $off }

## Schedules in words

# What a turned-off Automation's schedule says instead of its next Run.
automations-turned-off = Turned off, so no Run starts until you turn it on.
# What a schedule that never matches again says.
automations-never-again = It doesn't match any time from now on.
# The next Run of a schedule. $when is such as "tomorrow at 09:00", $span such as "in 14 h".
automations-next-run-in = Next Run { $when }, { $span }.
# A time today. $time is such as "09:00".
automations-when-today = today at { $time }
# A time tomorrow. $time is such as "09:00".
automations-when-tomorrow = tomorrow at { $time }
# A time on a later day. $day is a weekday or a date, such as "Monday" or "1 January 2027". $time is such as "09:00".
automations-when-day = { $day } at { $time }
# How far a time is from now, ahead. $count is a number of minutes.
automations-in-minutes = in { $count } min
# How far a time is from now, behind. $count is a number of minutes.
automations-minutes-ago = { $count } min ago
# How far a time is from now, ahead. $count is a number of hours.
automations-in-hours = in { $count } h
# How far a time is from now, behind. $count is a number of hours.
automations-hours-ago = { $count } h ago
# How far a time is from now, ahead. $count is a number of days.
automations-in-days = in { $count } d
# How far a time is from now, behind. $count is a number of days.
automations-days-ago = { $count } d ago
# A time less than a minute ahead.
automations-in-under-a-minute = in under a minute
# A time less than a minute behind.
automations-just-now = just now

## Kinds of Trigger

# A kind of Trigger, on its button and in the Run history. Keep it short.
automations-trigger-schedule = Schedule
# A kind of Trigger. Keep it short.
automations-trigger-watched-folder = Watched Folder
# A kind of Trigger. Keep it short.
automations-trigger-local-webhook = Local webhook
# A kind of Trigger. Keep it short.
automations-trigger-login-or-wake = Login or wake
# A kind of Trigger. Keep it short.
automations-trigger-terminal-command = Terminal command
# What the Run history calls a Run the user started with Run now.
automations-cause-run-now = Run now

## Why a form can't be saved

# The error under an empty name.
automations-error-blank-name = Give the Automation a name.
# The error under an empty prompt.
automations-error-blank-prompt = Write what the agent should do on each Run.
# The error under an empty schedule.
automations-error-blank-schedule = Enter a schedule, such as 0 9 * * MON for Mondays at { $time }.
# The error under a schedule the app can't read. $why says what is wrong.
automations-error-bad-schedule = Concierge can't read this schedule: { $why }.

# Why a schedule with no text can't be read, as $why of the error above.
automations-schedule-fault-blank = it is blank
# Why a schedule with the wrong number of parts can't be read. $count is how many it has.
automations-schedule-fault-fields = it has { $count ->
        [one] one part
       *[other] { $count } parts
    }, not the five of minute, hour, day of the month, month and weekday
# The error under a Watched Folder Trigger with no Folder.
automations-error-no-watched-folder = Choose the Folder to watch.
# The error under a watched Folder that isn't a full path.
automations-error-relative-watched-folder = The watched Folder needs a full path, starting with /.
# The error under the Machines row when every Machine is switched off.
automations-error-no-machines = Pick at least one Machine to run it on.
# A field's name inside a sentence, with its article.
automations-field-name = the Name
# A field's name inside a sentence, with its article.
automations-field-prompt = the Prompt
# A field's name inside a sentence, with its article.
automations-field-schedule = the Schedule
# A field's name inside a sentence, with its article.
automations-field-watched-folder = the Watched Folder
# A field's name inside a sentence, with its article.
automations-field-machines = the Machines
# Joins a list of field names with the last one. $rest is the earlier names joined by commas, $last the last name.
automations-join-and = { $rest } and { $last }
# The separator between the earlier names in a list.
automations-join-comma = {", "}
# What the form says over its fields when Save is refused. $fields is such as "the Prompt and the Schedule".
automations-refusal = Can't save yet. Check { $fields }.

## The sidebar's lines and the Run history's rows

# The sidebar's line for an Automation whose Trigger can't fire. Keep it short.
automations-wont-start = Won't start on its own
# The sidebar's line for an Automation in a Project. $project is the Project's name, $state the line that would show without it.
automations-summary-with-project = { $project } · { $state }
# The sidebar's line for a schedule. $when is such as "in 2 h".
automations-next-run = Next Run { $when }
# The sidebar's line for a Watched Folder Trigger. $name is the Folder's name.
automations-watching = Watching { $name }
# What the Run history says for a Run with no title yet.
automations-untitled-run = Untitled
# What the Run history says for a Run whose Task was deleted.
automations-task-deleted = Task deleted
# What the question before deleting an Automation says goes with it.
automations-deletion-note = Its Trigger goes with it. Its Runs stay, as Tasks.
# The question before deleting an Automation. $name is its name.
automations-deletion-question = Delete the Automation “{ $name }”?
# What deleting a Task adds to its question when the Task is a Run. $automation is the Automation's name.
automations-run-deletion-note = This Task is a Run of { $automation }. Run history keeps the Run, without its conversation.
# The Run history's detail under a Run's title. $cause is what started it, $started when.
automations-history-cause-started = { $cause } · { $started }

## Prompt tab

# The count of lines under the prompt.
automations-line-count = { $count ->
    [one] { $count } line
   *[other] { $count } lines
}
# What the foot of the Prompt tab says while the prompt is open in the user's own editor.
automations-prompt-open-elsewhere = Open in your editor. Saving it there brings it back here.
# The button that opens the prompt in the user's Markdown app. Keep it short.
automations-prompt-open-in-editor = Open in editor
# The tooltip of that button.
automations-prompt-open-in-editor-tip = Edit in your Markdown app
# The button that turns the formatted prompt into its editor. Keep it short.
automations-prompt-edit = Edit
# The tooltip of that button.
automations-prompt-edit-tip = Edit its Markdown
# The button that turns the editor back into the formatted prompt. Keep it short.
automations-prompt-read = Read
# The tooltip of that button.
automations-prompt-read-tip = Read it formatted

## Settings tab: Trigger

# The Trigger section's title.
automations-trigger-title = Trigger
# The Trigger section's line.
automations-trigger-line = When this Automation runs on its own. Run now always works.
# The note under a Login or wake Trigger.
automations-trigger-login-note = A Run starts when you log in, and when this computer wakes from sleep.
# The hint above the cron field. The text in backticks is a cron line and stays as it is.
automations-trigger-cron-hint = Minute, hour, day of the month, month and weekday. `0 9 * * 1-5` is every weekday at { $time }.
# The label of the schedule field.
automations-field-schedule-label = Schedule
# The button that shows or hides the cron field.
automations-schedule-advanced = Advanced: cron
# A day of the week on the schedule's picker. Keep it to three letters or fewer.
automations-day-mon = Mon
# A day of the week on the schedule's picker. Keep it short.
automations-day-tue = Tue
# A day of the week on the schedule's picker. Keep it short.
automations-day-wed = Wed
# A day of the week on the schedule's picker. Keep it short.
automations-day-thu = Thu
# A day of the week on the schedule's picker. Keep it short.
automations-day-fri = Fri
# A day of the week on the schedule's picker. Keep it short.
automations-day-sat = Sat
# A day of the week on the schedule's picker. Keep it short.
automations-day-sun = Sun
# The word between the days and the time on the schedule's picker, as in "Mon Tue at 09:00". Keep it short.
automations-schedule-at = at
# The tooltip of the hour menu.
automations-schedule-hour = Hour
# The tooltip of the minute menu.
automations-schedule-minute = Minute
# Shown instead of the picker when the schedule needs more than days and a time.
automations-schedule-cron-only = Edit this schedule in cron below. It needs more than days and a time.
# The button that goes back to the days and time picker.
automations-schedule-simple = Pick days and a time instead
# The label of the watched Folder field.
automations-watched-label = Watched Folder
# The hint under that label.
automations-watched-hint = A Run starts when something in this Folder changes.
# What the field says before a Folder is chosen.
automations-watched-none = No Folder chosen
# The button that changes the watched Folder.
automations-watched-change = Change Folder
# The button that chooses the watched Folder.
automations-watched-choose = Choose Folder
# The note where the webhook's URL and secret will be, while the Automation is unsaved.
automations-webhook-unsaved = Save the Automation to get the webhook's URL and secret.
# The label of the webhook's URL field.
automations-webhook-url = URL
# The hint under that label.
automations-webhook-url-hint = Call it from this computer with POST.
# The label of the webhook's secret field.
automations-webhook-secret = Secret
# The hint under that label. The text in backticks is a header and stays as it is.
automations-webhook-secret-hint = Send it as `Authorization: Bearer <secret>`. A call without it is refused.
# The button that replaces the webhook's secret.
automations-webhook-rotate = Make a new secret
# The tooltip of that button.
automations-webhook-rotate-tip = The old secret stops working
# The label of the terminal command field.
automations-command-label = Command
# The hint under that label.
automations-command-hint = Run it in a terminal once the Automation is saved.
# The tooltip of the button that copies the webhook's URL.
automations-copy-url = Copy the URL
# The tooltip of the button that copies the webhook's secret.
automations-copy-secret = Copy the secret
# The tooltip of the button that copies the terminal command.
automations-copy-command = Copy the command

## Settings tab: Project, Folders, Access

# A Project's row label, and the menu's choice for no Project.
automations-where-project = Project
# The line under that label.
automations-where-project-line = Its Instructions, Memory and Folders come with every Run.
# The Project's picker when no Project is chosen.
automations-no-project = No Project
# The Folders row's label.
automations-where-folders = Folders
# The line under that label.
automations-where-folders-line = Each Run gets these, on top of its Project's.
# The button that adds a Folder.
automations-add-folder = Add Folder
# The section's title.
automations-where-title = Project and Folders
# The section's line.
automations-where-line = What each Run works on.
# A Folder chip's tooltip line for a Folder that comes from the Project. $name is the Project's name.
automations-folder-from-project = From the Project { $name }
# The tooltip of the button that takes a Folder off the Automation.
automations-remove-folder-tip = Take this Folder out
# The Access level row's label.
automations-access-level = Access level
# The Approval mode row's label.
automations-approval-mode = Approval mode
# The section's title.
automations-access-title = Access
# The section's line.
automations-access-line = How far each Run can reach, and whether it asks first.
# The section's title.
automations-grants-title = Grants
# The section's line.
automations-grants-line = What each Run can reach past its Access level.

## Settings tab: Account and Machines

# The Account row's label and its section's title.
automations-account-title = Account
# The line under the Account row.
automations-account-line = Where it syncs, with its Runs. Once saved, Move to Account in its menu changes it.
# The Machines section's title.
automations-machines-title = Machines
# The section's line.
automations-machines-line = Where the Trigger fires and each Run happens.
# The row of the switch that runs the Automation on every Machine.
automations-machines-every = Every Machine
# The line under the every-Machine switch while it is on. $machines is a list of Machine names.
automations-every-note-on = Runs on { $machines }, and on any Machine that signs in later. Each fires the Trigger on its own.
# The line under the every-Machine switch while it is off.
automations-every-note-off = Or only on the Machines switched on below. Each fires the Trigger on its own.
# The line under this Machine's name.
automations-machine-this = This Machine.
# The line under a Machine that was picked but isn't signed in to the Account any more.
automations-machine-signed-out = No longer signed in to the Account.

## Connectors tab

# The Connectors section's title.
automations-connectors-title = Connectors
# The note under a new Automation's Connectors.
automations-connectors-unsaved-note = These go with the Automation when you save it.

## Runs tab

# The Run history's title.
automations-history-title = Run history
# The line under that title.
automations-history-line = Choose a Run to open its Task. A Run stays here after its Task is deleted.
# What the history says before there is a Run.
automations-history-no-runs = No Runs yet. Choose Run now to try the Automation.
# What the history says when the daemon didn't give its Runs.
automations-history-runs-failed = Couldn't read the Runs.
# The button that reads the Runs again.
automations-history-try-again = Try again
# What the history says while the Automation isn't saved.
automations-history-not-saved = Runs show up here once the Automation is saved.
# A Run's state, in the tag beside its title in the Run history.
automations-run-state-running = Running
automations-run-state-awaiting-approval = Awaiting approval
automations-run-state-awaiting-answer = Awaiting answer
automations-run-state-completed = Completed
automations-run-state-failed = Failed
automations-run-state-interrupted = Interrupted

# A schedule that runs every few minutes, all day. $step is the number of minutes.
automations-words-minutes = { $step ->
    [1] Every minute
   *[other] Every { $step } minutes
}
# A schedule that runs every few hours. $step is the number of hours, $minute the minute past the hour, $past that minute with two digits, such as "05".
automations-words-hours = { $step ->
    [1] Every hour
   *[other] Every { $step } hours
} { $minute ->
    [0] on the hour
   *[other] at :{ $past }
}
# A schedule that runs every day. $times is the time or times as the system writes them, such as "09:00 and 17:00".
automations-words-daily = Every day at { $times }
# A schedule that runs Monday to Friday. $times is such as "09:00".
automations-words-working-days = Every weekday at { $times }
# A schedule that runs on some weekdays. $days is such as "Monday and Friday", $times such as "09:00".
automations-words-weekly = Every { $days } at { $times }
# A schedule that runs on one day of every month. $day is the day of the month, $times such as "09:00".
automations-words-monthly = Every month on day { $day } at { $times }
# A schedule that runs on one day of every year. $day is the day of the month, $month the month from 1 to 12, $times such as "09:00".
automations-words-yearly = Every year on { $day } { $month ->
    [1] January
    [2] February
    [3] March
    [4] April
    [5] May
    [6] June
    [7] July
    [8] August
    [9] September
    [10] October
    [11] November
   *[12] December
} at { $times }
# A schedule with no sentence of its own. $cron is its cron expression.
automations-words-custom = Custom schedule: { $cron }
# A weekday inside a sentence: "Every Monday", "Next Run Monday at 09:00". $day is the weekday, 0 for Sunday.
automations-weekday = { $day ->
    [1] Monday
    [2] Tuesday
    [3] Wednesday
    [4] Thursday
    [5] Friday
    [6] Saturday
   *[0] Sunday
}
